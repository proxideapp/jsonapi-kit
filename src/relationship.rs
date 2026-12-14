use serde::{Deserialize, Serialize};

use crate::identifier::ResourceIdentifier;
use crate::link::{Link, Links};
use crate::linkage::Linkage;
use crate::meta::Meta;
use crate::ordered_map::OrderedMap;

/// One named connection. At least one of `links`/`data`/`meta` (constructors satisfy this).
///
/// See [`Linkage`] for `data`. Unknown members are not captured.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Relationship {
    /// Links for the relationship itself; `self` and `related` are the
    /// defined relation names.
    #[serde(default, skip_serializing_if = "OrderedMap::is_empty")]
    pub links: Links,
    /// Resource linkage.
    ///
    /// `None` means the member is absent; `Some(Linkage::ToOneEmpty)` means
    /// `"data": null`.
    #[serde(
        default,
        deserialize_with = "crate::de::linkage",
        skip_serializing_if = "Option::is_none"
    )]
    pub data: Option<Linkage>,
    /// Non-standard meta-information about the relationship.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meta: Option<Meta>,
}

/// A resource's `relationships` object, keyed by name, in document order.
pub type Relationships = OrderedMap<Relationship>;

impl Relationship {
    /// A to-one relationship pointing at `target`.
    pub fn to_one(target: ResourceIdentifier) -> Self {
        Self {
            data: Some(Linkage::ToOne(target)),
            ..Self::default()
        }
    }

    /// A to-one relationship pointing at nothing — serializes to `"data": null`.
    pub fn to_one_empty() -> Self {
        Self {
            data: Some(Linkage::ToOneEmpty),
            ..Self::default()
        }
    }

    /// A to-many relationship. An empty iterator yields `"data": []`, which is
    /// *not* the same as [`Relationship::to_one_empty`].
    pub fn to_many(targets: impl IntoIterator<Item = ResourceIdentifier>) -> Self {
        Self {
            data: Some(Linkage::ToMany(targets.into_iter().collect())),
            ..Self::default()
        }
    }

    /// A relationship carrying links but no linkage — the common shape for a
    /// relationship the client must fetch separately.
    pub fn links_only(links: Links) -> Self {
        Self {
            links,
            ..Self::default()
        }
    }

    /// A relationship carrying only meta-information.
    pub fn meta_only(meta: Meta) -> Self {
        Self {
            meta: Some(meta),
            ..Self::default()
        }
    }

    /// Add a link, replacing any link already stored under `rel`.
    pub fn with_link(mut self, rel: impl Into<String>, link: impl Into<Link>) -> Self {
        self.links.insert(rel, link.into());
        self
    }

    /// Attach meta-information, replacing anything already set.
    pub fn with_meta(mut self, meta: Meta) -> Self {
        self.meta = Some(meta);
        self
    }

    /// True when none of `links`, `data`, or `meta` is present, which the
    /// specification forbids.
    pub fn is_empty(&self) -> bool {
        self.links.is_empty() && self.data.is_none() && self.meta.is_none()
    }

    /// Every identifier this relationship's linkage names.
    ///
    /// Yields nothing when `data` is absent or empty.
    pub fn identifiers(&self) -> std::slice::Iter<'_, ResourceIdentifier> {
        match &self.data {
            Some(linkage) => linkage.identifiers(),
            None => [].iter(),
        }
    }
}
