use serde::{Deserialize, Serialize};

use crate::identifier::{ResourceIdentifier, ResourceKey};
use crate::link::Links;
use crate::meta::{Attributes, Meta};
use crate::ordered_map::OrderedMap;
use crate::relationship::{Relationship, Relationships};

/// Resource object. Exactly one of `id`/`lid`; checked by [`Document::validate`](crate::Document::validate).
///
/// Unknown members are dropped (only [`Document`](crate::Document) keeps extensions).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Resource {
    /// The resource type.
    #[serde(rename = "type")]
    pub resource_type: String,
    /// The server-assigned id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The client-generated local id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lid: Option<String>,
    /// The resource's data, excluding identity and linkage.
    #[serde(default, skip_serializing_if = "Attributes::is_empty")]
    pub attributes: Attributes,
    /// The resource's relationships, keyed by name.
    #[serde(default, skip_serializing_if = "OrderedMap::is_empty")]
    pub relationships: Relationships,
    /// Links for the resource itself.
    #[serde(default, skip_serializing_if = "OrderedMap::is_empty")]
    pub links: Links,
    /// Non-standard meta-information about the resource.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meta: Option<Meta>,
}

impl Resource {
    /// A resource with a server-assigned id.
    pub fn new(resource_type: impl Into<String>, id: impl Into<String>) -> Self {
        Self {
            resource_type: resource_type.into(),
            id: Some(id.into()),
            ..Self::default()
        }
    }

    /// A resource with a client-generated local id.
    pub fn local(resource_type: impl Into<String>, lid: impl Into<String>) -> Self {
        Self {
            resource_type: resource_type.into(),
            lid: Some(lid.into()),
            ..Self::default()
        }
    }

    /// The resource identifier denoting this resource.
    ///
    /// `meta` is not carried across — it belongs to the resource, not to
    /// references to it.
    pub fn identifier(&self) -> ResourceIdentifier {
        ResourceIdentifier {
            resource_type: self.resource_type.clone(),
            id: self.id.clone(),
            lid: self.lid.clone(),
            meta: None,
        }
    }

    /// The borrowed identity key, or `None` when neither or both of `id` and
    /// `lid` are set.
    pub fn key(&self) -> Option<ResourceKey<'_>> {
        match (&self.id, &self.lid) {
            (Some(id), None) => Some(ResourceKey {
                resource_type: &self.resource_type,
                kind: crate::identifier::IdKind::Id,
                id,
            }),
            (None, Some(lid)) => Some(ResourceKey {
                resource_type: &self.resource_type,
                kind: crate::identifier::IdKind::Lid,
                id: lid,
            }),
            _ => None,
        }
    }

    /// The `id` or `lid`, whichever is set, preferring `id`.
    pub fn any_id(&self) -> Option<&str> {
        self.id.as_deref().or(self.lid.as_deref())
    }

    /// True when this resource carries nothing beyond identity and meta.
    ///
    /// A relationship endpoint returns bare resource identifiers where a
    /// primary-data endpoint returns full resources, and the JSON alone cannot
    /// tell the two apart — an identifier object is a structural subset of a
    /// resource object. This is the test that distinguishes them.
    pub fn is_identifier_shaped(&self) -> bool {
        self.attributes.is_empty() && self.relationships.is_empty() && self.links.is_empty()
    }

    /// Set an attribute, serializing `value`.
    ///
    /// Returns the error unchanged if `value` cannot be serialized; the
    /// attribute is left unset in that case.
    pub fn set_attribute<T: Serialize>(
        &mut self,
        name: impl Into<String>,
        value: T,
    ) -> Result<(), serde_json::Error> {
        let value = serde_json::to_value(value)?;
        self.attributes.insert(name.into(), value);
        Ok(())
    }

    /// The relationship stored under `name`.
    pub fn relationship(&self, name: &str) -> Option<&Relationship> {
        self.relationships.get(name)
    }

    /// Set a relationship, replacing any already stored under `name`.
    pub fn set_relationship(&mut self, name: impl Into<String>, relationship: Relationship) {
        self.relationships.insert(name, relationship);
    }

    /// Every identifier named by every one of this resource's relationships.
    pub fn linked_identifiers(&self) -> impl Iterator<Item = &ResourceIdentifier> {
        self.relationships
            .values()
            .flat_map(Relationship::identifiers)
    }
}
