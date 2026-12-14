use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::error::JsonApiError;
use crate::error_object::ErrorObject;
use crate::identifier::ResourceIdentifier;
use crate::jsonapi::JsonApiObject;
use crate::link::{Link, Links};
use crate::meta::Meta;
use crate::ordered_map::OrderedMap;
use crate::resource::Resource;

/// Top-level `data`: full resources or identifier-shaped objects.
///
/// Use [`PrimaryData::as_identifiers`] on relationship endpoints.
#[derive(Debug, Clone, PartialEq)]
pub enum PrimaryData {
    /// `"data": null` — an empty to-one primary resource.
    Null,
    /// `"data": { … }`.
    One(Box<Resource>),
    /// `"data": [ … ]`; may be empty.
    Many(Vec<Resource>),
}

impl PrimaryData {
    /// A single-resource primary data.
    pub fn one(resource: Resource) -> Self {
        Self::One(Box::new(resource))
    }

    /// Primary data holding a single resource identifier.
    pub fn identifier(identifier: ResourceIdentifier) -> Self {
        Self::One(Box::new(identifier_resource(identifier)))
    }

    /// Primary data holding a list of resource identifiers.
    pub fn identifiers_of(identifiers: impl IntoIterator<Item = ResourceIdentifier>) -> Self {
        Self::Many(identifiers.into_iter().map(identifier_resource).collect())
    }

    /// The primary resources as a slice.
    ///
    /// Empty for [`PrimaryData::Null`], one element for [`PrimaryData::One`].
    /// Allocation-free.
    pub fn resources(&self) -> &[Resource] {
        match self {
            Self::Null => &[],
            Self::One(resource) => std::slice::from_ref(resource),
            Self::Many(resources) => resources,
        }
    }

    /// The primary resources as a mutable slice.
    pub fn resources_mut(&mut self) -> &mut [Resource] {
        match self {
            Self::Null => &mut [],
            Self::One(resource) => std::slice::from_mut(resource),
            Self::Many(resources) => resources,
        }
    }

    /// True when every member carries only identifier members.
    pub fn is_identifier_shaped(&self) -> bool {
        self.resources().iter().all(Resource::is_identifier_shaped)
    }

    /// View the primary data as resource identifiers.
    ///
    /// Returns `None` if any member carries attributes, relationships, or
    /// links — that is, if it is a full resource rather than an identifier.
    pub fn as_identifiers(&self) -> Option<Vec<ResourceIdentifier>> {
        self.is_identifier_shaped()
            .then(|| self.identifiers().collect())
    }

    /// Identifiers for every primary resource, whatever shape they take.
    pub fn identifiers(&self) -> impl Iterator<Item = ResourceIdentifier> + '_ {
        self.resources().iter().map(Resource::identifier)
    }

    /// True for [`PrimaryData::Null`] and an empty [`PrimaryData::Many`].
    pub fn is_empty(&self) -> bool {
        self.resources().is_empty()
    }
}

/// Wrap an identifier as the identifier-shaped resource the wire format needs.
fn identifier_resource(identifier: ResourceIdentifier) -> Resource {
    Resource {
        resource_type: identifier.resource_type,
        id: identifier.id,
        lid: identifier.lid,
        meta: identifier.meta,
        ..Resource::default()
    }
}

impl Serialize for PrimaryData {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Null => serializer.serialize_none(),
            Self::One(resource) => resource.serialize(serializer),
            Self::Many(resources) => resources.serialize(serializer),
        }
    }
}

impl From<Resource> for PrimaryData {
    fn from(resource: Resource) -> Self {
        Self::one(resource)
    }
}

impl From<Vec<Resource>> for PrimaryData {
    fn from(resources: Vec<Resource>) -> Self {
        Self::Many(resources)
    }
}

impl From<Option<Resource>> for PrimaryData {
    fn from(resource: Option<Resource>) -> Self {
        match resource {
            Some(resource) => Self::one(resource),
            None => Self::Null,
        }
    }
}

/// JSON:API top-level document.
///
/// [`Document::parse`] is permissive; [`Document::validate`](Document::validate)
/// reports every MUST violation with a [`Pointer`](crate::Pointer).
///
/// # Example
///
/// ```
/// use jsonapi_kit::{Document, PrimaryData};
///
/// // Absent and null `data` are different documents.
/// assert_eq!(Document::parse("{}").unwrap().data, None);
/// assert_eq!(
///     Document::parse(r#"{"data":null}"#).unwrap().data,
///     Some(PrimaryData::Null)
/// );
/// ```
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Document {
    /// The document's primary data.
    ///
    /// `None` means the member is absent; `Some(PrimaryData::Null)` means
    /// `"data": null`.
    #[serde(
        default,
        deserialize_with = "crate::de::primary_data",
        skip_serializing_if = "Option::is_none"
    )]
    pub data: Option<PrimaryData>,
    /// Resources included to make this a compound document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub included: Option<Vec<Resource>>,
    /// Errors encountered processing the request. Must not coexist with `data`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub errors: Option<Vec<ErrorObject>>,
    /// Non-standard meta-information about the document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meta: Option<Meta>,
    /// The server's JSON:API implementation description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jsonapi: Option<JsonApiObject>,
    /// Top-level links.
    #[serde(default, skip_serializing_if = "OrderedMap::is_empty")]
    pub links: Links,
    /// Top-level members the base specification does not define — extension
    /// members such as `atomic:operations`.
    ///
    /// Captured so extension documents round-trip unchanged.
    /// [`Document::validate`](Document::validate) reports each one unless it
    /// carries an extension namespace prefix (`name:member`).
    #[serde(flatten)]
    pub unknown: Map<String, Value>,
}

impl Document {
    /// Parse a JSON:API document.
    ///
    /// Enforces syntax and member shape only — call
    /// [`Document::validate`](Document::validate) for the specification's
    /// semantic rules.
    pub fn parse(json: &str) -> Result<Self, JsonApiError> {
        serde_json::from_str(json).map_err(JsonApiError::from)
    }

    /// Parse a document from raw bytes.
    pub fn parse_slice(json: &[u8]) -> Result<Self, JsonApiError> {
        serde_json::from_slice(json).map_err(JsonApiError::from)
    }

    /// Serialize to compact JSON.
    pub fn to_json(&self) -> Result<String, JsonApiError> {
        serde_json::to_string(self).map_err(JsonApiError::from)
    }

    /// Serialize to indented JSON.
    pub fn to_json_pretty(&self) -> Result<String, JsonApiError> {
        serde_json::to_string_pretty(self).map_err(JsonApiError::from)
    }

    /// A document whose primary data is a single resource.
    pub fn from_resource(resource: Resource) -> Self {
        Self {
            data: Some(PrimaryData::one(resource)),
            ..Self::default()
        }
    }

    /// A document whose primary data is a list of resources.
    pub fn from_resources(resources: impl IntoIterator<Item = Resource>) -> Self {
        Self {
            data: Some(PrimaryData::Many(resources.into_iter().collect())),
            ..Self::default()
        }
    }

    /// A document whose primary data is `null`.
    pub fn empty() -> Self {
        Self {
            data: Some(PrimaryData::Null),
            ..Self::default()
        }
    }

    /// An errors document.
    pub fn from_errors(errors: impl IntoIterator<Item = ErrorObject>) -> Self {
        Self {
            errors: Some(errors.into_iter().collect()),
            ..Self::default()
        }
    }

    /// A meta-only document.
    pub fn from_meta(meta: Meta) -> Self {
        Self {
            meta: Some(meta),
            ..Self::default()
        }
    }

    /// Add a resource to `included`.
    pub fn include(&mut self, resource: Resource) {
        self.included.get_or_insert_default().push(resource);
    }

    /// Set a top-level link, replacing any already stored under `rel`.
    pub fn set_link(&mut self, rel: impl Into<String>, link: impl Into<Link>) {
        self.links.insert(rel, link.into());
    }

    /// The primary resources, or an empty slice when `data` is absent.
    pub fn primary_resources(&self) -> &[Resource] {
        self.data.as_ref().map_or(&[], PrimaryData::resources)
    }

    /// The included resources, or an empty slice when `included` is absent.
    pub fn included_resources(&self) -> &[Resource] {
        self.included.as_deref().unwrap_or_default()
    }

    /// Every resource in the document: primary data first, then `included`.
    pub fn resources(&self) -> impl Iterator<Item = &Resource> {
        self.primary_resources()
            .iter()
            .chain(self.included_resources())
    }

    /// True when this document reports errors rather than data.
    pub fn is_error(&self) -> bool {
        self.errors
            .as_ref()
            .is_some_and(|errors| !errors.is_empty())
    }
}
