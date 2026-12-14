//! Semantic validation of a parsed document.
//!
//! Parsing accepts anything JSON-shaped; this module holds every rule the
//! specification states with MUST. Violations are **collected**, not raised one
//! at a time — JSON:API's own error model is an array, and a client posting a
//! malformed document wants every problem in one response.

mod linkage;
pub(crate) mod member_name;

use serde_json::Value;

use crate::document::{Document, PrimaryData};
use crate::error::{IdentifierError, JsonApiError, ReservedNameError};
use crate::error_object::ErrorObject;
use crate::identifier::ResourceIdentifier;
use crate::pointer::Pointer;
use crate::relationship::Relationship;
use crate::resource::Resource;

pub use member_name::check_member_name;

/// Every problem found while validating a document, in document order.
///
/// Doubles as an error type: it implements [`std::error::Error`], so `?` works
/// on a `Result<_, ValidationReport>`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ValidationReport {
    errors: Vec<JsonApiError>,
}

impl ValidationReport {
    /// A report holding the given problems.
    pub fn new(errors: Vec<JsonApiError>) -> Self {
        Self { errors }
    }

    /// True when no problems were found.
    pub fn is_empty(&self) -> bool {
        self.errors.is_empty()
    }

    /// How many problems were found.
    pub fn len(&self) -> usize {
        self.errors.len()
    }

    /// The problems found.
    pub fn errors(&self) -> &[JsonApiError] {
        &self.errors
    }

    /// Take ownership of the problems.
    pub fn into_errors(self) -> Vec<JsonApiError> {
        self.errors
    }

    /// The first problem found, if any.
    pub fn first(&self) -> Option<&JsonApiError> {
        self.errors.first()
    }

    /// A JSON:API errors document describing every problem.
    ///
    /// This is why the errors carry pointers: the report converts directly into
    /// a spec-conformant response body.
    pub fn into_document(self) -> Document {
        Document::from_errors(self.errors.iter().map(ErrorObject::from))
    }
}

impl std::fmt::Display for ValidationReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.errors.len() {
            0 => write!(f, "no validation errors"),
            1 => write!(f, "1 validation error: {}", self.errors[0]),
            n => {
                write!(f, "{n} validation errors: ")?;
                for (i, error) in self.errors.iter().enumerate() {
                    if i > 0 {
                        write!(f, "; ")?;
                    }
                    write!(f, "{error}")?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for ValidationReport {}

impl From<JsonApiError> for ValidationReport {
    fn from(error: JsonApiError) -> Self {
        Self::new(vec![error])
    }
}

/// How strictly to validate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValidationOptions {
    /// Require every `included` resource to be reachable from the primary data.
    ///
    /// On by default — the specification states it with MUST.
    pub full_linkage: bool,
    /// Require every linkage target to be present in the document.
    ///
    /// Off by default: referencing a resource without including it is a sparse
    /// compound document, which is legal.
    pub require_resolvable_linkage: bool,
    /// Enforce the member-name character rules.
    pub member_names: bool,
    /// Enforce the `type`/`id` and shared-namespace rules for `attributes` and
    /// `relationships`.
    pub reserved_names: bool,
    /// Report top-level members the base specification does not define.
    ///
    /// Extension members (`atomic:operations`) are always permitted.
    pub unknown_members: bool,
    /// Let a primary resource have neither `id` nor `lid`.
    ///
    /// Off by default.
    /// Turn it on for the document of a request that creates a resource: the
    /// specification lets the client leave the `id` for the server to assign.
    pub allow_missing_id: bool,
}

impl Default for ValidationOptions {
    fn default() -> Self {
        Self {
            full_linkage: true,
            require_resolvable_linkage: false,
            member_names: true,
            reserved_names: true,
            unknown_members: true,
            allow_missing_id: false,
        }
    }
}

impl ValidationOptions {
    /// Options with every check disabled, to switch individual ones back on.
    pub fn permissive() -> Self {
        Self {
            full_linkage: false,
            require_resolvable_linkage: false,
            member_names: false,
            reserved_names: false,
            unknown_members: false,
            allow_missing_id: true,
        }
    }

    /// Options with every check enabled, including the non-default ones.
    pub fn strict() -> Self {
        Self {
            full_linkage: true,
            require_resolvable_linkage: true,
            member_names: true,
            reserved_names: true,
            unknown_members: true,
            allow_missing_id: false,
        }
    }
}

impl Document {
    /// Check every specification rule, collecting all violations.
    pub fn validate(&self) -> Result<(), ValidationReport> {
        self.validate_with(ValidationOptions::default())
    }

    /// Check every specification rule with tuned strictness.
    pub fn validate_with(&self, options: ValidationOptions) -> Result<(), ValidationReport> {
        let mut validator = Validator {
            options,
            errors: Vec::new(),
        };
        validator.document(self);

        if validator.errors.is_empty() {
            Ok(())
        } else {
            Err(ValidationReport::new(validator.errors))
        }
    }

    /// Parse and validate in one step, with default validation options.
    pub fn parse_validated(json: &str) -> Result<Self, ValidationReport> {
        let document = Self::parse(json).map_err(ValidationReport::from)?;
        document.validate()?;
        Ok(document)
    }
}

impl Resource {
    /// Check this resource's own rules, collecting all violations.
    ///
    /// Document-level rules — full linkage, `data` xor `errors` — need a whole
    /// document and are not checked here. Pointers are relative to the
    /// resource, so they read `/type` rather than `/data/type`.
    pub fn validate(&self) -> Result<(), ValidationReport> {
        self.validate_with(ValidationOptions::default())
    }

    /// Check this resource's own rules with tuned strictness.
    pub fn validate_with(&self, options: ValidationOptions) -> Result<(), ValidationReport> {
        let mut validator = Validator {
            options,
            errors: Vec::new(),
        };
        validator.resource(self, &Pointer::root(), true);

        if validator.errors.is_empty() {
            Ok(())
        } else {
            Err(ValidationReport::new(validator.errors))
        }
    }
}

/// Walks a document, accumulating violations with the pointer that reached them.
struct Validator {
    options: ValidationOptions,
    errors: Vec<JsonApiError>,
}

impl Validator {
    fn push(&mut self, error: JsonApiError) {
        self.errors.push(error);
    }

    fn document(&mut self, document: &Document) {
        let root = Pointer::root();

        if document.data.is_some() && document.errors.is_some() {
            self.push(JsonApiError::MutuallyExclusive {
                pointer: root.clone(),
                first: "data",
                second: "errors",
            });
        }
        // A document of the Atomic Operations extension carries its
        // operations or its results instead.
        let atomic = document
            .unknown
            .contains_key(crate::atomic::OPERATIONS_MEMBER)
            || document.unknown.contains_key(crate::atomic::RESULTS_MEMBER);
        if document.data.is_none()
            && document.errors.is_none()
            && document.meta.is_none()
            && !atomic
        {
            self.push(JsonApiError::MissingOneOf {
                pointer: root.clone(),
                members: &["data", "errors", "meta"],
            });
        }
        if document.included.is_some() && document.data.is_none() {
            self.push(JsonApiError::MissingMember {
                pointer: root.child("included"),
                member: "data",
            });
        }
        if document.errors.is_some() && document.included.is_some() {
            self.push(JsonApiError::MutuallyExclusive {
                pointer: root.clone(),
                first: "errors",
                second: "included",
            });
        }

        if self.options.unknown_members {
            for name in document.unknown.keys() {
                if !member_name::is_extension_member(name) && !member_name::is_at_member(name) {
                    self.push(JsonApiError::UnknownMember {
                        pointer: root.child(name),
                        name: name.clone(),
                    });
                }
            }
        }

        if let Some(data) = &document.data {
            let at = root.child("data");
            match data {
                PrimaryData::Null => {}
                PrimaryData::One(resource) => self.resource(resource, &at, true),
                PrimaryData::Many(resources) => {
                    for (i, resource) in resources.iter().enumerate() {
                        self.resource(resource, &at.index(i), true);
                    }
                }
            }
        }

        for (i, resource) in document.included_resources().iter().enumerate() {
            self.resource(resource, &root.child("included").index(i), false);
        }

        for (name, link) in document.links.iter() {
            self.member_name(name, &root.child("links").child(name));
            if let Some(meta) = link.meta() {
                self.value_names(
                    meta.as_map(),
                    &root.child("links").child(name).child("meta"),
                );
            }
        }

        if let Some(meta) = &document.meta {
            self.value_names(meta.as_map(), &root.child("meta"));
        }

        if let Some(operations) = document.unknown.get(crate::atomic::OPERATIONS_MEMBER) {
            self.errors
                .extend(crate::atomic::operations_problems(operations));
        }
        if let Some(results) = document.unknown.get(crate::atomic::RESULTS_MEMBER) {
            self.errors.extend(crate::atomic::results_problems(results));
        }

        linkage::check_duplicates(document, &mut self.errors);
        if self.options.full_linkage {
            linkage::check_full_linkage(document, &mut self.errors);
        }
        if self.options.require_resolvable_linkage {
            linkage::check_resolvable_linkage(document, &mut self.errors);
        }
    }

    fn resource(&mut self, resource: &Resource, at: &Pointer, primary: bool) {
        self.identity(
            resource.id.is_some(),
            resource.lid.is_some(),
            &resource.resource_type,
            at,
            primary && self.options.allow_missing_id,
        );

        if self.options.reserved_names {
            for reserved in ["type", "id"] {
                if resource.attributes.contains_key(reserved) {
                    self.push(JsonApiError::ReservedMemberName {
                        pointer: at.child("attributes").child(reserved),
                        name: reserved.to_owned(),
                        reason: ReservedNameError::ReservedByResource,
                    });
                }
                if resource.relationships.contains_key(reserved) {
                    self.push(JsonApiError::ReservedMemberName {
                        pointer: at.child("relationships").child(reserved),
                        name: reserved.to_owned(),
                        reason: ReservedNameError::ReservedByResource,
                    });
                }
            }

            // Attributes and relationships share one namespace.
            for name in resource.relationships.keys() {
                if resource.attributes.contains_key(name) {
                    self.push(JsonApiError::ReservedMemberName {
                        pointer: at.child("relationships").child(name),
                        name: name.to_owned(),
                        reason: ReservedNameError::SharedNamespaceCollision,
                    });
                }
            }
        }

        self.value_names(resource.attributes.as_map(), &at.child("attributes"));

        for (name, relationship) in resource.relationships.iter() {
            let relationship_at = at.child("relationships").child(name);
            self.member_name(name, &relationship_at);
            self.relationship(relationship, &relationship_at);
        }

        for name in resource.links.keys() {
            self.member_name(name, &at.child("links").child(name));
        }

        if let Some(meta) = &resource.meta {
            self.value_names(meta.as_map(), &at.child("meta"));
        }
    }

    fn relationship(&mut self, relationship: &Relationship, at: &Pointer) {
        if relationship.is_empty() {
            self.push(JsonApiError::MissingOneOf {
                pointer: at.clone(),
                members: &["links", "data", "meta"],
            });
        }

        for name in relationship.links.keys() {
            self.member_name(name, &at.child("links").child(name));
        }

        let Some(linkage) = &relationship.data else {
            return;
        };
        let at = at.child("data");
        match linkage {
            crate::linkage::Linkage::ToOneEmpty => {}
            crate::linkage::Linkage::ToOne(identifier) => self.identifier(identifier, &at),
            crate::linkage::Linkage::ToMany(identifiers) => {
                for (i, identifier) in identifiers.iter().enumerate() {
                    self.identifier(identifier, &at.index(i));
                }
            }
        }
    }

    fn identifier(&mut self, identifier: &ResourceIdentifier, at: &Pointer) {
        self.identity(
            identifier.id.is_some(),
            identifier.lid.is_some(),
            &identifier.resource_type,
            at,
            false,
        );

        if let Some(meta) = &identifier.meta {
            self.value_names(meta.as_map(), &at.child("meta"));
        }
    }

    /// The `type` plus exactly-one-of-`id`/`lid` rule, shared by resources and
    /// resource identifiers.
    fn identity(
        &mut self,
        has_id: bool,
        has_lid: bool,
        resource_type: &str,
        at: &Pointer,
        id_optional: bool,
    ) {
        match (has_id, has_lid) {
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

        if resource_type.is_empty() {
            self.push(JsonApiError::MissingMember {
                pointer: at.clone(),
                member: "type",
            });
        } else if self.options.member_names
            && let Err(reason) = check_member_name(resource_type)
        {
            self.push(JsonApiError::InvalidMemberName {
                pointer: at.child("type"),
                name: resource_type.to_owned(),
                reason,
            });
        }
    }

    fn member_name(&mut self, name: &str, at: &Pointer) {
        // An @-member may have any name: a JSON:API processor ignores it.
        if !self.options.member_names || member_name::is_at_member(name) {
            return;
        }
        if let Err(reason) = check_member_name(name) {
            self.push(JsonApiError::InvalidMemberName {
                pointer: at.clone(),
                name: name.to_owned(),
                reason,
            });
        }
    }

    /// Recurse through a free-form JSON object, checking every key.
    ///
    /// The member-name rules apply to *all* member names in a document, not
    /// only the ones the specification names, so nested attribute and meta
    /// objects are walked too. The pointer is extended as the walk descends, so
    /// `/data/attributes/config/bad+name` reports precisely.
    fn value_names(&mut self, map: &serde_json::Map<String, Value>, at: &Pointer) {
        if !self.options.member_names {
            return;
        }
        for (name, value) in map {
            if member_name::is_at_member(name) {
                continue;
            }
            let child = at.child(name);
            self.member_name(name, &child);
            self.value_names_in(value, &child);
        }
    }

    fn value_names_in(&mut self, value: &Value, at: &Pointer) {
        match value {
            Value::Object(map) => self.value_names(map, at),
            Value::Array(items) => {
                for (i, item) in items.iter().enumerate() {
                    self.value_names_in(item, &at.index(i));
                }
            }
            _ => {}
        }
    }
}
