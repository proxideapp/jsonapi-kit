use serde::{Deserialize, Serialize};

use crate::meta::Meta;

/// Resource identifier: `{ "type", "id" | "lid", "meta"? }`.
///
/// Exactly one of `id`/`lid` is required; checked by [`Document::validate`](crate::Document::validate),
/// not parse. Eq/hash ignore `meta`. `id` and `lid` of the same string are not equal.
///
/// # Example
///
/// ```
/// use jsonapi_kit::ResourceIdentifier;
///
/// let author = ResourceIdentifier::new("people", "9");
/// assert_eq!(author.resource_type, "people");
/// assert_ne!(author, ResourceIdentifier::local("people", "9"));
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceIdentifier {
    /// The resource type.
    #[serde(rename = "type")]
    pub resource_type: String,
    /// The server-assigned id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The client-generated local id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lid: Option<String>,
    /// Non-standard meta-information about the identifier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meta: Option<Meta>,
}

/// Whether an identifier is keyed by a server `id` or a client `lid`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IdKind {
    /// A server-assigned `id`.
    Id,
    /// A client-generated `lid`.
    Lid,
}

/// A borrowed identity key for a resource, usable without allocating.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ResourceKey<'a> {
    /// The resource type.
    pub resource_type: &'a str,
    /// Whether `id` came from `id` or from `lid`.
    pub kind: IdKind,
    /// The id value.
    pub id: &'a str,
}

impl ResourceIdentifier {
    /// A server-identified resource identifier.
    pub fn new(resource_type: impl Into<String>, id: impl Into<String>) -> Self {
        Self {
            resource_type: resource_type.into(),
            id: Some(id.into()),
            lid: None,
            meta: None,
        }
    }

    /// A client-identified (local) resource identifier.
    pub fn local(resource_type: impl Into<String>, lid: impl Into<String>) -> Self {
        Self {
            resource_type: resource_type.into(),
            id: None,
            lid: Some(lid.into()),
            meta: None,
        }
    }

    /// Attach meta-information, replacing anything already set.
    pub fn with_meta(mut self, meta: Meta) -> Self {
        self.meta = Some(meta);
        self
    }

    /// The borrowed identity key.
    ///
    /// Returns `None` when neither `id` nor `lid` is set, or when both are —
    /// in both cases the identifier does not denote exactly one resource.
    pub fn key(&self) -> Option<ResourceKey<'_>> {
        match (&self.id, &self.lid) {
            (Some(id), None) => Some(ResourceKey {
                resource_type: &self.resource_type,
                kind: IdKind::Id,
                id,
            }),
            (None, Some(lid)) => Some(ResourceKey {
                resource_type: &self.resource_type,
                kind: IdKind::Lid,
                id: lid,
            }),
            _ => None,
        }
    }

    /// The `id` or `lid`, whichever is set, preferring `id`.
    pub fn any_id(&self) -> Option<&str> {
        self.id.as_deref().or(self.lid.as_deref())
    }
}

// Hand-written so `meta` is excluded from identity. This is what lets `Linkage`
// and `Relationship` derive `Eq`, which in turn keeps `assert_eq!` on parsed
// linkage cheap.
impl PartialEq for ResourceIdentifier {
    fn eq(&self, other: &Self) -> bool {
        self.resource_type == other.resource_type && self.id == other.id && self.lid == other.lid
    }
}

impl Eq for ResourceIdentifier {}

impl std::hash::Hash for ResourceIdentifier {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.resource_type.hash(state);
        self.id.hash(state);
        self.lid.hash(state);
    }
}
