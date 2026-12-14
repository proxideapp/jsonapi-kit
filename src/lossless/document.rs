use std::collections::HashMap;

use crate::error::JsonApiError;
use crate::identifier::{IdKind, ResourceKey};
use crate::pointer::Pointer;

use super::json;
use super::value::{Object, Value};

/// A JSON:API document that is kept exactly as it was received.
///
/// Parsing fails only when the input is not JSON, or nests more than 128
/// levels deep.
/// Everything the specification forbids is left in place and reported by
/// [`Document::validate`], so a document from a broken server can still be
/// shown, edited and written back.
///
/// # Example
///
/// ```
/// use jsonapi_kit::lossless::Document;
///
/// let json = r#"{"data":{"type":"articles","id":"1","x-extra":true,"attributes":{"title":"Hi"}}}"#;
/// let document = Document::parse(json).unwrap();
///
/// let article = &document.primary()[0];
/// assert_eq!(article.resource_type(), Some("articles"));
/// assert_eq!(article.attribute("title").and_then(|v| v.as_str()), Some("Hi"));
///
/// // Unknown members and member order survive.
/// assert_eq!(document.to_json(), json);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    pub(super) root: Value,
}

impl Document {
    /// Parse any JSON text.
    pub fn parse(json: &str) -> Result<Self, JsonApiError> {
        Ok(Self {
            root: json::parse(json)?,
        })
    }

    /// Parse any JSON text from raw bytes.
    pub fn parse_slice(json: &[u8]) -> Result<Self, JsonApiError> {
        Ok(Self {
            root: json::parse_slice(json)?,
        })
    }

    /// Wrap a value that is already in memory.
    pub fn from_value(root: Value) -> Self {
        Self { root }
    }

    /// Convert a typed document.
    pub fn from_typed(document: &crate::Document) -> Result<Self, JsonApiError> {
        Self::parse(&document.to_json()?)
    }

    /// Convert to a typed document.
    ///
    /// This fails where the typed model cannot hold the document, and drops
    /// the members the typed model does not know.
    pub fn to_typed(&self) -> Result<crate::Document, JsonApiError> {
        crate::Document::parse(&self.to_json())
    }

    /// The top-level value. It is an object in every valid document.
    pub fn root(&self) -> &Value {
        &self.root
    }

    /// The top-level value.
    pub fn root_mut(&mut self) -> &mut Value {
        &mut self.root
    }

    /// Take the top-level value.
    pub fn into_root(self) -> Value {
        self.root
    }

    /// Write as compact JSON.
    pub fn to_json(&self) -> String {
        json::write(&self.root, false)
    }

    /// Write as JSON indented by two spaces.
    pub fn to_json_pretty(&self) -> String {
        json::write(&self.root, true)
    }

    /// The value at a pointer.
    pub fn get(&self, pointer: &Pointer) -> Option<&Value> {
        self.root.pointer(pointer)
    }

    /// The value at a pointer.
    pub fn get_mut(&mut self, pointer: &Pointer) -> Option<&mut Value> {
        self.root.pointer_mut(pointer)
    }

    fn member(&self, name: &str) -> Option<&Value> {
        self.root.as_object()?.get(name)
    }

    /// The resource objects of `data`.
    ///
    /// Empty when `data` is absent or `null`; elements that are not objects
    /// are left out.
    pub fn primary(&self) -> Vec<ResourceRef<'_>> {
        let at = Pointer::root().child("data");
        match self.member("data") {
            Some(Value::Object(object)) => vec![ResourceRef {
                pointer: at,
                object,
            }],
            Some(Value::Array(items)) => resources_in(items, &at),
            _ => Vec::new(),
        }
    }

    /// The resource objects of `included`.
    pub fn included(&self) -> Vec<ResourceRef<'_>> {
        match self.member("included") {
            Some(Value::Array(items)) => resources_in(items, &Pointer::root().child("included")),
            _ => Vec::new(),
        }
    }

    /// Every resource object: primary data first, then `included`.
    pub fn resources(&self) -> Vec<ResourceRef<'_>> {
        let mut resources = self.primary();
        resources.extend(self.included());
        resources
    }

    /// The resource object at a pointer, if there is an object there.
    pub fn resource_at(&self, pointer: &Pointer) -> Option<ResourceRef<'_>> {
        let object = self.get(pointer)?.as_object()?;
        Some(ResourceRef {
            pointer: pointer.clone(),
            object,
        })
    }

    /// The objects of `errors`.
    pub fn errors(&self) -> Vec<&Object> {
        match self.member("errors") {
            Some(Value::Array(items)) => items.iter().filter_map(Value::as_object).collect(),
            _ => Vec::new(),
        }
    }

    /// An index for looking resources up by type and id.
    pub fn index(&self) -> Index<'_> {
        Index::new(self)
    }
}

fn resources_in<'a>(items: &'a [Value], at: &Pointer) -> Vec<ResourceRef<'a>> {
    items
        .iter()
        .enumerate()
        .filter_map(|(i, item)| {
            Some(ResourceRef {
                pointer: at.index(i),
                object: item.as_object()?,
            })
        })
        .collect()
}

/// The identity of an object that has `type` and exactly one of `id` and `lid`.
fn key_of(object: &Object) -> Option<ResourceKey<'_>> {
    let resource_type = object.get("type")?.as_str()?;
    let id = object.get("id").and_then(Value::as_str);
    let lid = object.get("lid").and_then(Value::as_str);
    let (kind, id) = match (id, lid) {
        (Some(id), None) => (IdKind::Id, id),
        (None, Some(lid)) => (IdKind::Lid, lid),
        _ => return None,
    };
    Some(ResourceKey {
        resource_type,
        kind,
        id,
    })
}

/// A resource object inside a [`Document`], with the pointer that reaches it.
#[derive(Debug, Clone, PartialEq)]
pub struct ResourceRef<'a> {
    pointer: Pointer,
    object: &'a Object,
}

impl<'a> ResourceRef<'a> {
    /// Where the resource is in the document.
    pub fn pointer(&self) -> &Pointer {
        &self.pointer
    }

    /// The whole object, with every member it has.
    pub fn object(&self) -> &'a Object {
        self.object
    }

    /// `type`, when it is a string.
    pub fn resource_type(&self) -> Option<&'a str> {
        self.object.get("type")?.as_str()
    }

    /// `id`, when it is a string.
    pub fn id(&self) -> Option<&'a str> {
        self.object.get("id")?.as_str()
    }

    /// `lid`, when it is a string.
    pub fn lid(&self) -> Option<&'a str> {
        self.object.get("lid")?.as_str()
    }

    /// The identity, when `type` and exactly one of `id` and `lid` are strings.
    pub fn key(&self) -> Option<ResourceKey<'a>> {
        key_of(self.object)
    }

    /// `attributes`, when it is an object.
    pub fn attributes(&self) -> Option<&'a Object> {
        self.object.get("attributes")?.as_object()
    }

    /// One attribute.
    pub fn attribute(&self, name: &str) -> Option<&'a Value> {
        self.attributes()?.get(name)
    }

    /// The relationships that are objects, in document order.
    pub fn relationships(&self) -> Vec<RelationshipRef<'a>> {
        let Some(Value::Object(relationships)) = self.object.get("relationships") else {
            return Vec::new();
        };
        let at = self.pointer.child("relationships");
        relationships
            .iter()
            .filter_map(|(name, value)| {
                Some(RelationshipRef {
                    name,
                    pointer: at.child(name),
                    object: value.as_object()?,
                })
            })
            .collect()
    }

    /// One relationship.
    pub fn relationship(&self, name: &str) -> Option<RelationshipRef<'a>> {
        let relationships = self.object.get("relationships")?.as_object()?;
        let (name, value) = relationships
            .iter()
            .filter(|(key, _)| *key == name)
            .last()?;
        Some(RelationshipRef {
            name,
            pointer: self.pointer.child("relationships").child(name),
            object: value.as_object()?,
        })
    }

    /// `links`, when it is an object.
    pub fn links(&self) -> Option<&'a Object> {
        self.object.get("links")?.as_object()
    }

    /// `meta`, when it is an object.
    pub fn meta(&self) -> Option<&'a Object> {
        self.object.get("meta")?.as_object()
    }
}

/// A relationship object inside a resource.
#[derive(Debug, Clone, PartialEq)]
pub struct RelationshipRef<'a> {
    name: &'a str,
    pointer: Pointer,
    object: &'a Object,
}

impl<'a> RelationshipRef<'a> {
    /// The relationship's name.
    pub fn name(&self) -> &'a str {
        self.name
    }

    /// Where the relationship is in the document.
    pub fn pointer(&self) -> &Pointer {
        &self.pointer
    }

    /// The whole object.
    pub fn object(&self) -> &'a Object {
        self.object
    }

    /// The state of `data`.
    pub fn linkage(&self) -> LinkageRef<'a> {
        let at = self.pointer.child("data");
        match self.object.get("data") {
            None => LinkageRef::Absent,
            Some(Value::Null) => LinkageRef::Null,
            Some(Value::Object(object)) => LinkageRef::ToOne(IdentifierRef {
                pointer: at,
                object,
            }),
            Some(Value::Array(items)) => LinkageRef::ToMany(
                items
                    .iter()
                    .enumerate()
                    .filter_map(|(i, item)| {
                        Some(IdentifierRef {
                            pointer: at.index(i),
                            object: item.as_object()?,
                        })
                    })
                    .collect(),
            ),
            Some(other) => LinkageRef::Malformed(other),
        }
    }

    /// The resource identifiers of `data`: none, one or many.
    pub fn identifiers(&self) -> Vec<IdentifierRef<'a>> {
        match self.linkage() {
            LinkageRef::ToOne(identifier) => vec![identifier],
            LinkageRef::ToMany(identifiers) => identifiers,
            _ => Vec::new(),
        }
    }

    /// `links`, when it is an object.
    pub fn links(&self) -> Option<&'a Object> {
        self.object.get("links")?.as_object()
    }

    /// `meta`, when it is an object.
    pub fn meta(&self) -> Option<&'a Object> {
        self.object.get("meta")?.as_object()
    }
}

/// What a relationship's `data` member holds.
#[derive(Debug, Clone, PartialEq)]
pub enum LinkageRef<'a> {
    /// There is no `data` member.
    Absent,
    /// `"data": null`: an empty to-one relationship.
    Null,
    /// `"data": { … }`.
    ToOne(IdentifierRef<'a>),
    /// `"data": [ … ]`, without the elements that are not objects.
    ToMany(Vec<IdentifierRef<'a>>),
    /// `data` is a string, a number or a boolean.
    Malformed(&'a Value),
}

/// A resource identifier object inside a relationship.
#[derive(Debug, Clone, PartialEq)]
pub struct IdentifierRef<'a> {
    pointer: Pointer,
    object: &'a Object,
}

impl<'a> IdentifierRef<'a> {
    /// Where the identifier is in the document.
    pub fn pointer(&self) -> &Pointer {
        &self.pointer
    }

    /// The whole object.
    pub fn object(&self) -> &'a Object {
        self.object
    }

    /// `type`, when it is a string.
    pub fn resource_type(&self) -> Option<&'a str> {
        self.object.get("type")?.as_str()
    }

    /// `id`, when it is a string.
    pub fn id(&self) -> Option<&'a str> {
        self.object.get("id")?.as_str()
    }

    /// `lid`, when it is a string.
    pub fn lid(&self) -> Option<&'a str> {
        self.object.get("lid")?.as_str()
    }

    /// The identity, when `type` and exactly one of `id` and `lid` are strings.
    pub fn key(&self) -> Option<ResourceKey<'a>> {
        key_of(self.object)
    }

    /// `meta`, when it is an object.
    pub fn meta(&self) -> Option<&'a Object> {
        self.object.get("meta")?.as_object()
    }
}

/// A resource identifier with the resource it names, if the document has it.
#[derive(Debug, Clone, PartialEq)]
pub struct Related<'a> {
    /// The identifier as it stands in the relationship.
    pub identifier: IdentifierRef<'a>,
    /// The resource it names, or `None` when the document does not contain it.
    pub resource: Option<ResourceRef<'a>>,
}

/// Looks resources up by identity, and follows relationships.
///
/// Where several resources share an identity, the first one is found.
#[derive(Debug, Clone)]
pub struct Index<'a> {
    resources: Vec<ResourceRef<'a>>,
    by_key: HashMap<ResourceKey<'a>, usize>,
}

impl<'a> Index<'a> {
    /// Index the primary data and `included` of a document.
    pub fn new(document: &'a Document) -> Self {
        let resources = document.resources();
        let mut by_key = HashMap::with_capacity(resources.len());
        for (i, resource) in resources.iter().enumerate() {
            if let Some(key) = resource.key() {
                by_key.entry(key).or_insert(i);
            }
        }
        Self { resources, by_key }
    }

    /// Every resource of the document, in document order.
    pub fn resources(&self) -> &[ResourceRef<'a>] {
        &self.resources
    }

    /// The resource with this identity.
    pub fn get_key(&self, key: ResourceKey<'_>) -> Option<&ResourceRef<'a>> {
        self.by_key.get(&key).map(|&i| &self.resources[i])
    }

    /// The resource with this type and `id`.
    pub fn get(&self, resource_type: &str, id: &str) -> Option<&ResourceRef<'a>> {
        self.get_key(ResourceKey {
            resource_type,
            kind: IdKind::Id,
            id,
        })
    }

    /// The resource with this type and `lid`.
    pub fn get_local(&self, resource_type: &str, lid: &str) -> Option<&ResourceRef<'a>> {
        self.get_key(ResourceKey {
            resource_type,
            kind: IdKind::Lid,
            id: lid,
        })
    }

    /// The resource an identifier names.
    pub fn resolve(&self, identifier: &IdentifierRef<'a>) -> Option<&ResourceRef<'a>> {
        self.get_key(identifier.key()?)
    }

    /// Each identifier of a relationship with the resource it names.
    ///
    /// An identifier that names a resource the document does not contain is
    /// kept, with `resource` set to `None`.
    pub fn related(&self, relationship: &RelationshipRef<'a>) -> Vec<Related<'a>> {
        relationship
            .identifiers()
            .into_iter()
            .map(|identifier| Related {
                resource: self.resolve(&identifier).cloned(),
                identifier,
            })
            .collect()
    }

    /// [`related`](Self::related) for a relationship given by name.
    ///
    /// `None` when the resource has no relationship of that name.
    pub fn related_by_name(
        &self,
        resource: &ResourceRef<'a>,
        name: &str,
    ) -> Option<Vec<Related<'a>>> {
        Some(self.related(&resource.relationship(name)?))
    }

    /// Every relationship in the document that names this resource.
    pub fn referrers(&self, key: ResourceKey<'_>) -> Vec<RelationshipRef<'a>> {
        let mut referrers = Vec::new();
        for resource in &self.resources {
            for relationship in resource.relationships() {
                let names_it = relationship
                    .identifiers()
                    .iter()
                    .any(|identifier| identifier.key() == Some(key));
                if names_it {
                    referrers.push(relationship);
                }
            }
        }
        referrers
    }

    /// How many resources have an identity.
    pub fn len(&self) -> usize {
        self.by_key.len()
    }

    /// True when no resource has an identity.
    pub fn is_empty(&self) -> bool {
        self.by_key.is_empty()
    }
}
