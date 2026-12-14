//! Changes to a lossless document that keep it consistent.
//!
//! [`Document::set`] and [`Document::remove`] change any value by pointer.
//! The others know the shape of a JSON:API document: they create the
//! `attributes`, `relationships` or `included` member when it is missing, and
//! they keep resource linkage in step with the resources.
//! Members these operations do not touch keep their place and their value.

use std::collections::{HashSet, VecDeque};

use crate::error::JsonApiError;
use crate::identifier::IdKind;
use crate::pointer::Pointer;

use super::document::Document;
use super::value::{Object, Value, array_index};

/// What [`Document::remove_resource`] did.
#[derive(Debug, Clone, PartialEq)]
pub struct Removed {
    /// The resource objects that were taken out of `data` and `included`.
    pub resources: Vec<Value>,
    /// How many resource identifiers that named the resource were taken out
    /// of relationships.
    pub unlinked: usize,
}

fn identifier(resource_type: &str, id: &str) -> Value {
    let object: Object = [("type", resource_type), ("id", id)].into_iter().collect();
    Value::Object(object)
}

fn names(value: &Value, resource_type: &str, id: &str) -> bool {
    value.as_object().is_some_and(|object| {
        object.get("type").and_then(Value::as_str) == Some(resource_type)
            && object.get("id").and_then(Value::as_str) == Some(id)
    })
}

fn not_found(at: &Pointer) -> JsonApiError {
    JsonApiError::NotFound {
        pointer: at.clone(),
    }
}

fn unexpected(at: &Pointer, expected: &'static str, found: &Value) -> JsonApiError {
    JsonApiError::UnexpectedType {
        pointer: at.clone(),
        expected,
        found: found.kind(),
    }
}

/// Split a pointer into the pointer of its parent and its last token.
fn split_last(pointer: &Pointer) -> Option<(Pointer, String)> {
    let tokens: Vec<String> = pointer.tokens().collect();
    let (last, parents) = tokens.split_last()?;
    let parent = parents
        .iter()
        .fold(Pointer::root(), |at, token| at.child(token));
    Some((parent, last.clone()))
}

impl Document {
    /// Set the value at a pointer, and return the value that was there.
    ///
    /// The parent must exist.
    /// In an object, a member that is absent is added at the end.
    /// In an array, the index may be the length of the array or `-`, which
    /// both add an element at the end.
    pub fn set(
        &mut self,
        at: &Pointer,
        value: impl Into<Value>,
    ) -> Result<Option<Value>, JsonApiError> {
        let value = value.into();
        let Some((parent_at, token)) = split_last(at) else {
            return Ok(Some(std::mem::replace(&mut self.root, value)));
        };
        let parent = self
            .root
            .pointer_mut(&parent_at)
            .ok_or_else(|| not_found(&parent_at))?;
        match parent {
            Value::Object(object) => Ok(object.insert(token, value)),
            Value::Array(items) => {
                let index = if token == "-" {
                    items.len()
                } else {
                    array_index(&token).ok_or_else(|| not_found(at))?
                };
                if index < items.len() {
                    Ok(Some(std::mem::replace(&mut items[index], value)))
                } else if index == items.len() {
                    items.push(value);
                    Ok(None)
                } else {
                    Err(not_found(at))
                }
            }
            other => Err(unexpected(&parent_at, "object or array", other)),
        }
    }

    /// Remove the value at a pointer, and return it.
    ///
    /// Removing from an array moves the later elements down by one.
    /// The root cannot be removed.
    pub fn remove(&mut self, at: &Pointer) -> Option<Value> {
        let (parent_at, token) = split_last(at)?;
        match self.root.pointer_mut(&parent_at)? {
            Value::Object(object) => object.remove(&token),
            Value::Array(items) => {
                let index = array_index(&token)?;
                (index < items.len()).then(|| items.remove(index))
            }
            _ => None,
        }
    }

    /// The object at `at`, or the reason there is none.
    fn object_at(&mut self, at: &Pointer) -> Result<&mut Object, JsonApiError> {
        match self.root.pointer_mut(at) {
            None => Err(not_found(at)),
            Some(Value::Object(object)) => Ok(object),
            Some(other) => Err(unexpected(at, "object", other)),
        }
    }

    /// The member `name` of the object at `at` as an object, created if absent.
    fn child_object(&mut self, at: &Pointer, name: &str) -> Result<&mut Object, JsonApiError> {
        let child_at = at.child(name);
        let parent = self.object_at(at)?;
        match parent.get_or_insert_with(name, || Value::Object(Object::new())) {
            Value::Object(object) => Ok(object),
            other => Err(unexpected(&child_at, "object", other)),
        }
    }

    /// Set an attribute of the resource at `resource`.
    ///
    /// `attributes` is created if the resource has none.
    pub fn set_attribute(
        &mut self,
        resource: &Pointer,
        name: &str,
        value: impl Into<Value>,
    ) -> Result<Option<Value>, JsonApiError> {
        Ok(self
            .child_object(resource, "attributes")?
            .insert(name, value))
    }

    /// Remove an attribute of the resource at `resource`.
    pub fn remove_attribute(&mut self, resource: &Pointer, name: &str) -> Option<Value> {
        self.root
            .pointer_mut(&resource.child("attributes"))?
            .as_object_mut()?
            .remove(name)
    }

    /// The relationship object `name` of the resource, created if absent.
    fn relationship_object(
        &mut self,
        resource: &Pointer,
        name: &str,
    ) -> Result<&mut Object, JsonApiError> {
        self.child_object(resource, "relationships")?;
        self.child_object(&resource.child("relationships"), name)
    }

    /// Point a to-one relationship at a resource, or empty it with `None`.
    ///
    /// The relationship is created if absent; its `links` and `meta` are kept.
    pub fn set_to_one(
        &mut self,
        resource: &Pointer,
        name: &str,
        target: Option<(&str, &str)>,
    ) -> Result<(), JsonApiError> {
        let data = target.map_or(Value::Null, |(resource_type, id)| {
            identifier(resource_type, id)
        });
        self.relationship_object(resource, name)?
            .insert("data", data);
        Ok(())
    }

    /// Replace the resources a to-many relationship names.
    ///
    /// The relationship is created if absent; its `links` and `meta` are kept.
    pub fn set_to_many<'t>(
        &mut self,
        resource: &Pointer,
        name: &str,
        targets: impl IntoIterator<Item = (&'t str, &'t str)>,
    ) -> Result<(), JsonApiError> {
        let data: Vec<Value> = targets
            .into_iter()
            .map(|(resource_type, id)| identifier(resource_type, id))
            .collect();
        self.relationship_object(resource, name)?
            .insert("data", data);
        Ok(())
    }

    /// Add a resource to a to-many relationship, unless it is there already.
    ///
    /// Returns whether it was added.
    /// A relationship with no `data`, or with `null`, becomes a to-many one;
    /// a to-one relationship that names a resource is an error.
    pub fn add_to_many(
        &mut self,
        resource: &Pointer,
        name: &str,
        target: (&str, &str),
    ) -> Result<bool, JsonApiError> {
        let data_at = resource.child("relationships").child(name).child("data");
        let relationship = self.relationship_object(resource, name)?;
        let data = relationship.get_or_insert_with("data", || Value::Array(Vec::new()));
        if data.is_null() {
            *data = Value::Array(Vec::new());
        }
        let Value::Array(items) = data else {
            return Err(unexpected(&data_at, "array", data));
        };
        if items.iter().any(|item| names(item, target.0, target.1)) {
            return Ok(false);
        }
        items.push(identifier(target.0, target.1));
        Ok(true)
    }

    /// Take a resource out of a to-many relationship.
    ///
    /// Returns whether it was there.
    pub fn remove_from_to_many(
        &mut self,
        resource: &Pointer,
        name: &str,
        target: (&str, &str),
    ) -> bool {
        let data_at = resource.child("relationships").child(name).child("data");
        let Some(Value::Array(items)) = self.root.pointer_mut(&data_at) else {
            return false;
        };
        let before = items.len();
        items.retain(|item| !names(item, target.0, target.1));
        items.len() != before
    }

    /// Add a resource object to `included`, and return the pointer to it.
    ///
    /// `included` is created if the document has none.
    pub fn add_included(&mut self, resource: impl Into<Value>) -> Result<Pointer, JsonApiError> {
        let resource = resource.into();
        let root = Pointer::root();
        if !matches!(resource, Value::Object(_)) {
            return Err(unexpected(&root.child("included"), "object", &resource));
        }
        let at = root.child("included");
        let top = self.object_at(&root)?;
        match top.get_or_insert_with("included", || Value::Array(Vec::new())) {
            Value::Array(items) => {
                items.push(resource);
                Ok(at.index(items.len() - 1))
            }
            other => Err(unexpected(&at, "array", other)),
        }
    }

    /// Add a resource object to the primary data, and return the pointer to it.
    ///
    /// It is appended when `data` is an array, and becomes `data` when `data`
    /// is absent or `null`.
    /// It is an error when `data` already is a single resource.
    pub fn add_primary(&mut self, resource: impl Into<Value>) -> Result<Pointer, JsonApiError> {
        let resource = resource.into();
        let root = Pointer::root();
        let at = root.child("data");
        if !matches!(resource, Value::Object(_)) {
            return Err(unexpected(&at, "object", &resource));
        }
        let top = self.object_at(&root)?;
        match top.get_or_insert_with("data", || Value::Null) {
            Value::Array(items) => {
                items.push(resource);
                Ok(at.index(items.len() - 1))
            }
            data @ Value::Null => {
                *data = resource;
                Ok(at)
            }
            other => Err(unexpected(&at, "array or null", other)),
        }
    }

    /// Call `visit` with the `data` of every relationship of every resource.
    fn for_each_linkage(&mut self, mut visit: impl FnMut(&mut Value)) {
        let Some(top) = self.root.as_object_mut() else {
            return;
        };
        for member in ["data", "included"] {
            let resources: Vec<&mut Value> = match top.get_mut(member) {
                Some(Value::Array(items)) => items.iter_mut().collect(),
                Some(single @ Value::Object(_)) => vec![single],
                _ => continue,
            };
            for resource in resources {
                let Some(Value::Object(relationships)) = resource
                    .as_object_mut()
                    .and_then(|object| object.get_mut("relationships"))
                else {
                    continue;
                };
                for (_, relationship) in relationships.iter_mut() {
                    if let Some(data) = relationship
                        .as_object_mut()
                        .and_then(|object| object.get_mut("data"))
                    {
                        visit(data);
                    }
                }
            }
        }
    }

    /// Remove a resource, and every resource identifier that names it.
    ///
    /// The resource is taken out of `data` and of `included`; a single
    /// primary resource leaves `"data": null`.
    /// A to-one relationship that named it becomes `null`, and a to-many one
    /// loses that element.
    pub fn remove_resource(&mut self, resource_type: &str, id: &str) -> Removed {
        let mut resources = Vec::new();
        if let Some(top) = self.root.as_object_mut() {
            for member in ["data", "included"] {
                match top.get_mut(member) {
                    Some(Value::Array(items)) => {
                        let mut index = 0;
                        while index < items.len() {
                            if names(&items[index], resource_type, id) {
                                resources.push(items.remove(index));
                            } else {
                                index += 1;
                            }
                        }
                    }
                    Some(single) if names(single, resource_type, id) => {
                        resources.push(std::mem::take(single));
                    }
                    _ => {}
                }
            }
        }

        let mut unlinked = 0;
        self.for_each_linkage(|data| match data {
            Value::Array(items) => {
                let before = items.len();
                items.retain(|item| !names(item, resource_type, id));
                unlinked += before - items.len();
            }
            single if names(single, resource_type, id) => {
                *single = Value::Null;
                unlinked += 1;
            }
            _ => {}
        });

        Removed {
            resources,
            unlinked,
        }
    }

    /// Give a resource a new `id`, in the resource itself and in every
    /// resource identifier that names it.
    ///
    /// Returns how many objects were changed.
    pub fn rename_resource(&mut self, resource_type: &str, id: &str, new_id: &str) -> usize {
        let mut changed = 0;
        let mut rename = |value: &mut Value| {
            if names(value, resource_type, id)
                && let Some(object) = value.as_object_mut()
            {
                object.insert("id", new_id);
                changed += 1;
            }
        };

        if let Some(top) = self.root.as_object_mut() {
            for member in ["data", "included"] {
                match top.get_mut(member) {
                    Some(Value::Array(items)) => items.iter_mut().for_each(&mut rename),
                    Some(single) => rename(single),
                    None => {}
                }
            }
        }
        self.for_each_linkage(|data| match data {
            Value::Array(items) => items.iter_mut().for_each(&mut rename),
            single => rename(single),
        });
        changed
    }

    /// Remove the `included` resources that the primary data does not reach,
    /// so that the document is fully linked again.
    ///
    /// Returns how many were removed.
    /// Resources with no identity are kept: nothing could name them.
    pub fn prune_included(&mut self) -> usize {
        type Key = (String, IdKind, String);
        let owned = |key: crate::ResourceKey<'_>| -> Key {
            (key.resource_type.to_owned(), key.kind, key.id.to_owned())
        };

        let keep: Vec<bool> = {
            let included = self.included();
            let mut frontier: VecDeque<Key> = VecDeque::new();
            let mut queued: HashSet<Key> = HashSet::new();
            let linked = |resource: &super::ResourceRef<'_>| -> Vec<Key> {
                resource
                    .relationships()
                    .iter()
                    .flat_map(|relationship| relationship.identifiers())
                    .filter_map(|identifier| identifier.key().map(owned))
                    .collect()
            };
            for resource in self.primary() {
                for key in linked(&resource) {
                    if queued.insert(key.clone()) {
                        frontier.push_back(key);
                    }
                }
            }
            let mut reachable: HashSet<Key> = HashSet::new();
            while let Some(key) = frontier.pop_front() {
                for resource in &included {
                    if resource.key().map(owned).as_ref() != Some(&key) {
                        continue;
                    }
                    reachable.insert(key.clone());
                    for next in linked(resource) {
                        if queued.insert(next.clone()) {
                            frontier.push_back(next);
                        }
                    }
                }
            }
            // `included()` skips elements that are not objects, so decide for
            // every element of the array, not for every resource.
            match self.root.as_object().and_then(|top| top.get("included")) {
                Some(Value::Array(items)) => items
                    .iter()
                    .map(|item| {
                        let key = item.as_object().and_then(|object| {
                            let resource_type = object.get("type")?.as_str()?;
                            let id = object.get("id").and_then(Value::as_str);
                            let lid = object.get("lid").and_then(Value::as_str);
                            match (id, lid) {
                                (Some(id), None) => {
                                    Some((resource_type.to_owned(), IdKind::Id, id.to_owned()))
                                }
                                (None, Some(lid)) => {
                                    Some((resource_type.to_owned(), IdKind::Lid, lid.to_owned()))
                                }
                                _ => None,
                            }
                        });
                        key.is_none_or(|key| reachable.contains(&key))
                    })
                    .collect(),
                _ => return 0,
            }
        };

        let Some(Value::Array(items)) = self
            .root
            .as_object_mut()
            .and_then(|top| top.get_mut("included"))
        else {
            return 0;
        };
        let before = items.len();
        let mut keep = keep.into_iter();
        items.retain(|_| keep.next().unwrap_or(true));
        before - items.len()
    }
}
