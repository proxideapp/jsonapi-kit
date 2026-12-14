//! Diagnostics for a lossless document.
//!
//! The typed [`crate::Document`] refuses a document whose members have the
//! wrong shape, so its validator only has the semantic rules left to check.
//! Here nothing was refused, so this validator reports the shape problems too:
//! every one becomes a [`JsonApiError`] with a pointer, and none stops the walk.

use std::collections::{HashSet, VecDeque};

use crate::atomic::{OPERATIONS_MEMBER, RESULTS_MEMBER, operations_problems, results_problems};
use crate::error::{IdentifierError, JsonApiError, ReservedNameError};
use crate::identifier::{IdKind, ResourceKey};
use crate::pointer::Pointer;
use crate::validate::member_name::{is_at_member, is_extension_member};
use crate::validate::{ValidationOptions, ValidationReport, check_member_name};

use super::document::{Document, ResourceRef};
use super::value::{Object, Value};

const TOP_LEVEL: [&str; 6] = ["data", "errors", "meta", "jsonapi", "links", "included"];

impl Document {
    /// Check the document against the specification, collecting every problem.
    pub fn validate(&self) -> Result<(), ValidationReport> {
        self.validate_with(ValidationOptions::default())
    }

    /// Check the document with tuned strictness.
    ///
    /// Problems of shape (a member of the wrong JSON type, a missing `type`)
    /// and member names that occur twice are reported whatever the options
    /// say.
    pub fn validate_with(&self, options: ValidationOptions) -> Result<(), ValidationReport> {
        let errors = self.diagnostics_with(options);
        if errors.is_empty() {
            Ok(())
        } else {
            Err(ValidationReport::new(errors))
        }
    }

    /// Every problem in the document, with default options.
    pub fn diagnostics(&self) -> Vec<JsonApiError> {
        self.diagnostics_with(ValidationOptions::default())
    }

    /// Every problem in the document.
    pub fn diagnostics_with(&self, options: ValidationOptions) -> Vec<JsonApiError> {
        let mut validator = Validator {
            options,
            errors: Vec::new(),
        };
        validator.document(self);
        validator.errors
    }
}

type OwnedKey = (String, IdKind, String);

fn owned(key: ResourceKey<'_>) -> OwnedKey {
    (key.resource_type.to_owned(), key.kind, key.id.to_owned())
}

struct Validator {
    options: ValidationOptions,
    errors: Vec<JsonApiError>,
}

impl Validator {
    fn push(&mut self, error: JsonApiError) {
        self.errors.push(error);
    }

    fn unexpected(&mut self, at: &Pointer, expected: &'static str, found: &Value) {
        self.push(JsonApiError::UnexpectedType {
            pointer: at.clone(),
            expected,
            found: found.kind(),
        });
    }

    /// The member as an object, with a diagnostic if it is anything else.
    fn object_member<'a>(
        &mut self,
        parent: &'a Object,
        name: &str,
        at: &Pointer,
    ) -> Option<&'a Object> {
        match parent.get(name)? {
            Value::Object(object) => Some(object),
            other => {
                self.unexpected(&at.child(name), "object", other);
                None
            }
        }
    }

    /// A diagnostic if the member is present and not a string.
    fn string_member(&mut self, parent: &Object, name: &str, at: &Pointer) {
        if let Some(value) = parent.get(name)
            && value.as_str().is_none()
        {
            self.unexpected(&at.child(name), "string", value);
        }
    }

    fn document(&mut self, document: &Document) {
        let root = Pointer::root();
        self.names(document.root(), &root);

        let Value::Object(top) = document.root() else {
            self.unexpected(&root, "object", document.root());
            return;
        };

        let has = |name: &str| top.contains_key(name);
        if has("data") && has("errors") {
            self.push(JsonApiError::MutuallyExclusive {
                pointer: root.clone(),
                first: "data",
                second: "errors",
            });
        }
        let atomic = has(OPERATIONS_MEMBER) || has(RESULTS_MEMBER);
        if !has("data") && !has("errors") && !has("meta") && !atomic {
            self.push(JsonApiError::MissingOneOf {
                pointer: root.clone(),
                members: &["data", "errors", "meta"],
            });
        }
        if has("included") && !has("data") {
            self.push(JsonApiError::MissingMember {
                pointer: root.child("included"),
                member: "data",
            });
        }
        if has("errors") && has("included") {
            self.push(JsonApiError::MutuallyExclusive {
                pointer: root.clone(),
                first: "errors",
                second: "included",
            });
        }

        if self.options.unknown_members {
            let mut reported = HashSet::new();
            for name in top.keys() {
                let known =
                    TOP_LEVEL.contains(&name) || is_at_member(name) || is_extension_member(name);
                if !known && reported.insert(name) {
                    self.push(JsonApiError::UnknownMember {
                        pointer: root.child(name),
                        name: name.to_owned(),
                    });
                }
            }
        }

        if let Some(data) = top.get("data") {
            let at = root.child("data");
            match data {
                Value::Null => {}
                Value::Object(resource) => self.resource(resource, &at, true),
                Value::Array(items) => self.resources(items, &at, true),
                other => self.unexpected(
                    &at,
                    "null, a resource object or an array of resource objects",
                    other,
                ),
            }
        }

        if let Some(included) = top.get("included") {
            let at = root.child("included");
            match included {
                Value::Array(items) => self.resources(items, &at, false),
                other => self.unexpected(&at, "array", other),
            }
        }

        if let Some(errors) = top.get("errors") {
            let at = root.child("errors");
            match errors {
                Value::Array(items) => {
                    for (i, item) in items.iter().enumerate() {
                        match item {
                            Value::Object(error) => self.error_object(error, &at.index(i)),
                            other => self.unexpected(&at.index(i), "object", other),
                        }
                    }
                }
                other => self.unexpected(&at, "array", other),
            }
        }

        self.object_member(top, "meta", &root);
        self.links(top, &root);
        if let Some(jsonapi) = self.object_member(top, "jsonapi", &root) {
            self.jsonapi(jsonapi, &root.child("jsonapi"));
        }

        if let Some(operations) = top.get(OPERATIONS_MEMBER) {
            let operations = serde_json::Value::from(operations.clone());
            self.errors.extend(operations_problems(&operations));
        }
        if let Some(results) = top.get(RESULTS_MEMBER) {
            let results = serde_json::Value::from(results.clone());
            self.errors.extend(results_problems(&results));
        }

        self.duplicates(document);
        if self.options.full_linkage {
            self.full_linkage(document);
        }
        if self.options.require_resolvable_linkage {
            self.resolvable_linkage(document);
        }
    }

    fn resources(&mut self, items: &[Value], at: &Pointer, primary: bool) {
        for (i, item) in items.iter().enumerate() {
            match item {
                Value::Object(resource) => self.resource(resource, &at.index(i), primary),
                other => self.unexpected(&at.index(i), "resource object", other),
            }
        }
    }

    fn resource(&mut self, resource: &Object, at: &Pointer, primary: bool) {
        let id_optional = primary && self.options.allow_missing_id;
        self.identity(resource, at, id_optional);

        let attributes = self.object_member(resource, "attributes", at);
        let relationships = self.object_member(resource, "relationships", at);

        if self.options.reserved_names {
            for (member, fields) in [("attributes", attributes), ("relationships", relationships)] {
                let Some(fields) = fields else { continue };
                for reserved in ["type", "id"] {
                    if fields.contains_key(reserved) {
                        self.push(JsonApiError::ReservedMemberName {
                            pointer: at.child(member).child(reserved),
                            name: reserved.to_owned(),
                            reason: ReservedNameError::ReservedByResource,
                        });
                    }
                }
            }
            if let (Some(attributes), Some(relationships)) = (attributes, relationships) {
                for name in relationships.keys() {
                    if attributes.contains_key(name) {
                        self.push(JsonApiError::ReservedMemberName {
                            pointer: at.child("relationships").child(name),
                            name: name.to_owned(),
                            reason: ReservedNameError::SharedNamespaceCollision,
                        });
                    }
                }
            }
        }

        if let Some(relationships) = relationships {
            let relationships_at = at.child("relationships");
            for (name, value) in relationships.iter() {
                if is_at_member(name) {
                    continue;
                }
                let relationship_at = relationships_at.child(name);
                match value {
                    Value::Object(relationship) => {
                        self.relationship(relationship, &relationship_at);
                    }
                    other => self.unexpected(&relationship_at, "object", other),
                }
            }
        }

        self.links(resource, at);
        self.object_member(resource, "meta", at);
    }

    fn relationship(&mut self, relationship: &Object, at: &Pointer) {
        let has = |name: &str| relationship.contains_key(name);
        let has_extension = relationship.keys().any(is_extension_member);
        if !has("links") && !has("data") && !has("meta") && !has_extension {
            self.push(JsonApiError::MissingOneOf {
                pointer: at.clone(),
                members: &["links", "data", "meta"],
            });
        }

        self.links(relationship, at);
        self.object_member(relationship, "meta", at);

        let Some(data) = relationship.get("data") else {
            return;
        };
        let at = at.child("data");
        match data {
            Value::Null => {}
            Value::Object(identifier) => self.identifier(identifier, &at),
            Value::Array(items) => {
                for (i, item) in items.iter().enumerate() {
                    match item {
                        Value::Object(identifier) => self.identifier(identifier, &at.index(i)),
                        other => self.unexpected(&at.index(i), "resource identifier object", other),
                    }
                }
            }
            other => self.unexpected(
                &at,
                "null, a resource identifier object or an array of them",
                other,
            ),
        }
    }

    fn identifier(&mut self, identifier: &Object, at: &Pointer) {
        self.identity(identifier, at, false);
        self.object_member(identifier, "meta", at);
    }

    /// `type`, and exactly one of `id` and `lid`, each a string.
    fn identity(&mut self, object: &Object, at: &Pointer, id_optional: bool) {
        match object.get("type") {
            None => self.push(JsonApiError::MissingMember {
                pointer: at.clone(),
                member: "type",
            }),
            Some(Value::String(resource_type)) if resource_type.is_empty() => {
                self.push(JsonApiError::MissingMember {
                    pointer: at.clone(),
                    member: "type",
                });
            }
            Some(Value::String(resource_type)) => {
                if self.options.member_names
                    && let Err(reason) = check_member_name(resource_type)
                {
                    self.push(JsonApiError::InvalidMemberName {
                        pointer: at.child("type"),
                        name: resource_type.clone(),
                        reason,
                    });
                }
            }
            Some(other) => self.unexpected(&at.child("type"), "string", other),
        }

        self.string_member(object, "id", at);
        self.string_member(object, "lid", at);

        match (object.contains_key("id"), object.contains_key("lid")) {
            (true, false) | (false, true) => {}
            (false, false) if id_optional => {}
            (false, false) => self.push(JsonApiError::InvalidIdentifier {
                pointer: at.clone(),
                reason: IdentifierError::NoId,
            }),
            (true, true) => self.push(JsonApiError::InvalidIdentifier {
                pointer: at.clone(),
                reason: IdentifierError::BothIds,
            }),
        }
    }

    /// The `links` member of `parent`: an object of links.
    fn links(&mut self, parent: &Object, at: &Pointer) {
        let Some(links) = self.object_member(parent, "links", at) else {
            return;
        };
        let at = at.child("links");
        for (name, link) in links.iter() {
            if !is_at_member(name) {
                self.link(link, &at.child(name));
            }
        }
    }

    /// A link: a string, `null`, or an object with a string `href`.
    fn link(&mut self, link: &Value, at: &Pointer) {
        match link {
            Value::String(_) | Value::Null => {}
            Value::Object(object) => {
                match object.get("href") {
                    None => self.push(JsonApiError::MissingMember {
                        pointer: at.clone(),
                        member: "href",
                    }),
                    Some(Value::String(_)) => {}
                    Some(other) => self.unexpected(&at.child("href"), "string", other),
                }
                for name in ["rel", "title", "type"] {
                    self.string_member(object, name, at);
                }
                if let Some(describedby) = object.get("describedby") {
                    self.link(describedby, &at.child("describedby"));
                }
                if let Some(hreflang) = object.get("hreflang") {
                    let at = at.child("hreflang");
                    match hreflang {
                        Value::String(_) => {}
                        Value::Array(tags) => {
                            for (i, tag) in tags.iter().enumerate() {
                                if tag.as_str().is_none() {
                                    self.unexpected(&at.index(i), "string", tag);
                                }
                            }
                        }
                        other => self.unexpected(&at, "string or array of strings", other),
                    }
                }
                self.object_member(object, "meta", at);
            }
            other => self.unexpected(at, "string, link object or null", other),
        }
    }

    fn error_object(&mut self, error: &Object, at: &Pointer) {
        for name in ["id", "status", "code", "title", "detail"] {
            self.string_member(error, name, at);
        }
        self.links(error, at);
        self.object_member(error, "meta", at);
        if let Some(source) = self.object_member(error, "source", at) {
            let at = at.child("source");
            for name in ["pointer", "parameter", "header"] {
                self.string_member(source, name, &at);
            }
        }
    }

    fn jsonapi(&mut self, jsonapi: &Object, at: &Pointer) {
        self.string_member(jsonapi, "version", at);
        self.object_member(jsonapi, "meta", at);
        for name in ["ext", "profile"] {
            let Some(value) = jsonapi.get(name) else {
                continue;
            };
            let at = at.child(name);
            match value {
                Value::Array(items) => {
                    for (i, item) in items.iter().enumerate() {
                        if item.as_str().is_none() {
                            self.unexpected(&at.index(i), "string", item);
                        }
                    }
                }
                other => self.unexpected(&at, "array", other),
            }
        }
    }

    /// Walk every object of the document for member names that occur twice
    /// and, when asked, names the specification does not allow.
    ///
    /// An @-member is skipped with everything inside it: the specification
    /// says that a JSON:API processor must ignore it.
    fn names(&mut self, value: &Value, at: &Pointer) {
        match value {
            Value::Object(object) => {
                for name in object.duplicate_keys() {
                    self.push(JsonApiError::DuplicateMember {
                        pointer: at.child(name),
                        name: name.to_owned(),
                    });
                }
                for (name, value) in object.iter() {
                    if is_at_member(name) {
                        continue;
                    }
                    let child = at.child(name);
                    if self.options.member_names
                        && !is_extension_member(name)
                        && let Err(reason) = check_member_name(name)
                    {
                        self.push(JsonApiError::InvalidMemberName {
                            pointer: child.clone(),
                            name: name.to_owned(),
                            reason,
                        });
                    }
                    self.names(value, &child);
                }
            }
            Value::Array(items) => {
                for (i, item) in items.iter().enumerate() {
                    self.names(item, &at.index(i));
                }
            }
            _ => {}
        }
    }

    fn duplicates(&mut self, document: &Document) {
        let mut seen: HashSet<ResourceKey<'_>> = HashSet::new();
        for resource in document.resources() {
            let Some(key) = resource.key() else { continue };
            if !seen.insert(key) {
                self.push(JsonApiError::DuplicateResource {
                    pointer: resource.pointer().clone(),
                    resource_type: key.resource_type.to_owned(),
                    id: key.id.to_owned(),
                });
            }
        }
    }

    /// Report the `included` resources that cannot be reached from the
    /// primary data, by the same breadth-first walk the typed validator uses.
    fn full_linkage(&mut self, document: &Document) {
        let included = document.included();
        if included.is_empty() {
            return;
        }

        let mut frontier: VecDeque<OwnedKey> = VecDeque::new();
        let mut queued: HashSet<OwnedKey> = HashSet::new();
        let enqueue_linked = |resource: &ResourceRef<'_>,
                              frontier: &mut VecDeque<OwnedKey>,
                              queued: &mut HashSet<OwnedKey>| {
            for relationship in resource.relationships() {
                for identifier in relationship.identifiers() {
                    if let Some(key) = identifier.key()
                        && queued.insert(owned(key))
                    {
                        frontier.push_back(owned(key));
                    }
                }
            }
        };

        for resource in document.primary() {
            if let Some(key) = resource.key() {
                queued.insert(owned(key));
            }
            enqueue_linked(&resource, &mut frontier, &mut queued);
        }

        let index = document.index();
        let included_at: HashSet<&Pointer> = included.iter().map(ResourceRef::pointer).collect();
        let mut reachable: HashSet<OwnedKey> = HashSet::new();
        while let Some(key) = frontier.pop_front() {
            let found = index.get_key(ResourceKey {
                resource_type: &key.0,
                kind: key.1,
                id: &key.2,
            });
            let Some(resource) = found else { continue };
            if !included_at.contains(resource.pointer()) {
                continue;
            }
            if !reachable.insert(key) {
                continue;
            }
            enqueue_linked(resource, &mut frontier, &mut queued);
        }

        for resource in &included {
            let Some(key) = resource.key() else { continue };
            if !reachable.contains(&owned(key)) {
                self.push(JsonApiError::UnreferencedInclude {
                    pointer: resource.pointer().clone(),
                    resource_type: key.resource_type.to_owned(),
                    id: key.id.to_owned(),
                });
            }
        }
    }

    fn resolvable_linkage(&mut self, document: &Document) {
        let index = document.index();
        for resource in index.resources() {
            for relationship in resource.relationships() {
                for identifier in relationship.identifiers() {
                    let Some(key) = identifier.key() else {
                        continue;
                    };
                    if index.get_key(key).is_none() {
                        self.push(JsonApiError::DanglingLinkage {
                            pointer: identifier.pointer().clone(),
                            resource_type: key.resource_type.to_owned(),
                            id: key.id.to_owned(),
                        });
                    }
                }
            }
        }
    }
}
