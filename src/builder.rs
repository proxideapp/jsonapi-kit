//! Document, resource, and error builders.
//!
//! `build()` is fallible; constructors are not. `attr()` poison surfaces at
//! `build()`. Linkage states are separate methods (`to_one` / `to_one_empty` / `to_many`).

use serde::Serialize;
use serde_json::Value;

use crate::document::{Document, PrimaryData};
use crate::error::JsonApiError;
use crate::error_object::{ErrorObject, ErrorSource};
use crate::identifier::ResourceIdentifier;
use crate::jsonapi::JsonApiObject;
use crate::link::{Link, Links};
use crate::meta::Meta;
use crate::pointer::Pointer;
use crate::relationship::Relationship;
use crate::resource::Resource;
use crate::validate::{ValidationOptions, ValidationReport};

/// Fluent builder for a [`Document`].
#[derive(Debug, Default)]
pub struct DocumentBuilder {
    document: Document,
    options: ValidationOptions,
    poison: Option<JsonApiError>,
}

impl DocumentBuilder {
    /// A builder for an empty document.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the primary data.
    pub fn data(mut self, data: impl Into<PrimaryData>) -> Self {
        self.document.data = Some(data.into());
        self
    }

    /// Set the primary data to a single resource.
    pub fn resource(self, resource: Resource) -> Self {
        self.data(PrimaryData::one(resource))
    }

    /// Set the primary data to a list of resources.
    pub fn resources(self, resources: impl IntoIterator<Item = Resource>) -> Self {
        self.data(PrimaryData::Many(resources.into_iter().collect()))
    }

    /// Set the primary data to a single resource identifier — the shape a
    /// relationship endpoint returns.
    pub fn identifier(self, identifier: ResourceIdentifier) -> Self {
        self.data(PrimaryData::identifier(identifier))
    }

    /// Set the primary data to a list of resource identifiers.
    pub fn identifiers(self, identifiers: impl IntoIterator<Item = ResourceIdentifier>) -> Self {
        self.data(PrimaryData::identifiers_of(identifiers))
    }

    /// Set the primary data to `null`.
    pub fn no_data(self) -> Self {
        self.data(PrimaryData::Null)
    }

    /// Append an error object.
    pub fn error(mut self, error: ErrorObject) -> Self {
        self.document.errors.get_or_insert_default().push(error);
        self
    }

    /// Append several error objects.
    pub fn errors(mut self, errors: impl IntoIterator<Item = ErrorObject>) -> Self {
        self.document.errors.get_or_insert_default().extend(errors);
        self
    }

    /// Append a resource to `included`.
    pub fn include(mut self, resource: Resource) -> Self {
        self.document.include(resource);
        self
    }

    /// Append several resources to `included`.
    pub fn includes(mut self, resources: impl IntoIterator<Item = Resource>) -> Self {
        for resource in resources {
            self.document.include(resource);
        }
        self
    }

    /// Set a top-level meta member.
    pub fn meta(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.document
            .meta
            .get_or_insert_default()
            .insert(key.into(), value.into());
        self
    }

    /// Set a top-level link.
    pub fn link(mut self, rel: impl Into<String>, link: impl Into<Link>) -> Self {
        self.document.set_link(rel, link);
        self
    }

    /// Set the `jsonapi` member.
    pub fn jsonapi(mut self, jsonapi: JsonApiObject) -> Self {
        self.document.jsonapi = Some(jsonapi);
        self
    }

    /// Set a top-level member the base specification does not define, such as
    /// an extension's `atomic:operations`.
    pub fn extension(mut self, name: impl Into<String>, value: impl Into<Value>) -> Self {
        self.document.unknown.insert(name.into(), value.into());
        self
    }

    /// Override the validation strictness used by [`DocumentBuilder::build`].
    pub fn validation(mut self, options: ValidationOptions) -> Self {
        self.options = options;
        self
    }

    /// Validate and finish.
    pub fn build(self) -> Result<Document, ValidationReport> {
        if let Some(error) = self.poison {
            return Err(ValidationReport::from(error));
        }
        self.document.validate_with(self.options)?;
        Ok(self.document)
    }

    /// Finish without validating.
    pub fn build_unchecked(self) -> Document {
        self.document
    }
}

/// Fluent builder for a [`Resource`].
#[derive(Debug)]
pub struct ResourceBuilder {
    resource: Resource,
    options: ValidationOptions,
    poison: Option<JsonApiError>,
}

impl ResourceBuilder {
    /// A resource with a server-assigned id.
    pub fn new(resource_type: impl Into<String>, id: impl Into<String>) -> Self {
        Self {
            resource: Resource::new(resource_type, id),
            options: ValidationOptions::default(),
            poison: None,
        }
    }

    /// A resource with a client-generated local id.
    pub fn local(resource_type: impl Into<String>, lid: impl Into<String>) -> Self {
        Self {
            resource: Resource::local(resource_type, lid),
            options: ValidationOptions::default(),
            poison: None,
        }
    }

    /// Set an attribute, serializing `value`.
    ///
    /// A value that cannot be serialized poisons the builder; the failure
    /// surfaces at [`ResourceBuilder::build`] rather than here, so the chain
    /// stays unbroken.
    pub fn attr<T: Serialize>(mut self, name: impl Into<String>, value: T) -> Self {
        let name = name.into();
        match serde_json::to_value(value) {
            Ok(value) => {
                self.resource.attributes.insert(name, value);
            }
            Err(e) => {
                self.poison.get_or_insert(JsonApiError::Serialize {
                    pointer: Pointer::root().child("attributes").child(&name),
                    message: e.to_string(),
                });
            }
        }
        self
    }

    /// Set a relationship.
    pub fn relationship(mut self, name: impl Into<String>, relationship: Relationship) -> Self {
        self.resource.set_relationship(name, relationship);
        self
    }

    /// Set a to-one relationship pointing at `target`.
    pub fn to_one(self, name: impl Into<String>, target: ResourceIdentifier) -> Self {
        self.relationship(name, Relationship::to_one(target))
    }

    /// Set a to-one relationship pointing at nothing — `"data": null`.
    pub fn to_one_empty(self, name: impl Into<String>) -> Self {
        self.relationship(name, Relationship::to_one_empty())
    }

    /// Set a to-many relationship. An empty iterator yields `"data": []`,
    /// which is *not* the same as [`ResourceBuilder::to_one_empty`].
    pub fn to_many(
        self,
        name: impl Into<String>,
        targets: impl IntoIterator<Item = ResourceIdentifier>,
    ) -> Self {
        self.relationship(name, Relationship::to_many(targets))
    }

    /// Set a link.
    pub fn link(mut self, rel: impl Into<String>, link: impl Into<Link>) -> Self {
        self.resource.links.insert(rel, link.into());
        self
    }

    /// Set a meta member.
    pub fn meta(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.resource
            .meta
            .get_or_insert_default()
            .insert(key.into(), value.into());
        self
    }

    /// Override the validation strictness used by [`ResourceBuilder::build`].
    pub fn validation(mut self, options: ValidationOptions) -> Self {
        self.options = options;
        self
    }

    /// Validate and finish.
    pub fn build(self) -> Result<Resource, ValidationReport> {
        if let Some(error) = self.poison {
            return Err(ValidationReport::from(error));
        }
        self.resource.validate_with(self.options)?;
        Ok(self.resource)
    }

    /// Finish without validating.
    pub fn build_unchecked(self) -> Resource {
        self.resource
    }
}

/// Fluent builder for an [`ErrorObject`].
///
/// Unlike the other two, this one cannot fail: every member is optional and
/// nothing is serialized, so `build` is infallible.
#[derive(Debug, Default)]
pub struct ErrorObjectBuilder {
    error: ErrorObject,
}

impl ErrorObjectBuilder {
    /// A builder for an empty error object.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the unique identifier for this occurrence.
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.error.id = Some(id.into());
        self
    }

    /// Set the applicable HTTP status code.
    pub fn status(mut self, status: impl Into<String>) -> Self {
        self.error.status = Some(status.into());
        self
    }

    /// Set the application-specific error code.
    pub fn code(mut self, code: impl Into<String>) -> Self {
        self.error.code = Some(code.into());
        self
    }

    /// Set the invariant summary of the problem.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.error.title = Some(title.into());
        self
    }

    /// Set the explanation specific to this occurrence.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.error.detail = Some(detail.into());
        self
    }

    /// Point at the offending value in the request document.
    pub fn pointer(mut self, pointer: impl Into<Pointer>) -> Self {
        self.source_mut().pointer = Some(pointer.into());
        self
    }

    /// Point at the offending query parameter.
    pub fn parameter(mut self, parameter: impl Into<String>) -> Self {
        self.source_mut().parameter = Some(parameter.into());
        self
    }

    /// Point at the offending request header.
    pub fn header(mut self, header: impl Into<String>) -> Self {
        self.source_mut().header = Some(header.into());
        self
    }

    /// Set a link, such as `about`.
    pub fn link(mut self, rel: impl Into<String>, link: impl Into<Link>) -> Self {
        self.error.links.insert(rel, link.into());
        self
    }

    /// Set a meta member.
    pub fn meta(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.error
            .meta
            .get_or_insert_default()
            .insert(key.into(), value.into());
        self
    }

    /// Finish.
    pub fn build(self) -> ErrorObject {
        self.error
    }

    fn source_mut(&mut self) -> &mut ErrorSource {
        self.error.source.get_or_insert_default()
    }
}

impl Document {
    /// Start building a document fluently.
    pub fn builder() -> DocumentBuilder {
        DocumentBuilder::new()
    }
}

impl Resource {
    /// Start building a resource with a server-assigned id.
    pub fn builder(resource_type: impl Into<String>, id: impl Into<String>) -> ResourceBuilder {
        ResourceBuilder::new(resource_type, id)
    }

    /// Start building a resource with a client-generated local id.
    pub fn local_builder(
        resource_type: impl Into<String>,
        lid: impl Into<String>,
    ) -> ResourceBuilder {
        ResourceBuilder::local(resource_type, lid)
    }
}

impl ErrorObject {
    /// Start building an error object fluently.
    pub fn builder() -> ErrorObjectBuilder {
        ErrorObjectBuilder::new()
    }
}

impl Relationship {
    /// Start a relationship carrying only the given links.
    pub fn with_links(links: Links) -> Self {
        Self::links_only(links)
    }
}

impl Meta {
    /// A meta object holding a single member.
    pub fn of(key: impl Into<String>, value: impl Into<Value>) -> Self {
        let mut meta = Self::new();
        meta.insert(key.into(), value.into());
        meta
    }
}
