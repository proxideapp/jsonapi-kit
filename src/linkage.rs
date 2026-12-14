use serde::{Serialize, Serializer};

use crate::identifier::ResourceIdentifier;

/// Relationship `data`: to-one, empty to-one (`null`), or to-many.
///
/// Absent is `Option<Linkage>` on [`Relationship::data`](crate::Relationship::data).
/// Empty `[]` and `null` are different.
///
/// # Example
///
/// ```
/// use jsonapi_kit::{Linkage, Relationship, ResourceIdentifier};
///
/// let empty_collection = Relationship::to_many([]);
/// let nothing = Relationship::to_one_empty();
///
/// assert_eq!(empty_collection.data, Some(Linkage::ToMany(vec![])));
/// assert_eq!(nothing.data, Some(Linkage::ToOneEmpty));
/// assert_ne!(empty_collection.data, nothing.data);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Linkage {
    /// `"data": null` — a to-one relationship pointing at nothing.
    ToOneEmpty,
    /// `"data": { … }` — a to-one relationship.
    ToOne(ResourceIdentifier),
    /// `"data": [ … ]` — a to-many relationship; may be empty.
    ToMany(Vec<ResourceIdentifier>),
}

impl Linkage {
    /// True for [`Linkage::ToOneEmpty`] and [`Linkage::ToOne`].
    pub fn is_to_one(&self) -> bool {
        matches!(self, Self::ToOneEmpty | Self::ToOne(_))
    }

    /// True for [`Linkage::ToMany`], including the empty case.
    pub fn is_to_many(&self) -> bool {
        matches!(self, Self::ToMany(_))
    }

    /// True when this linkage names no resources at all.
    pub fn is_empty(&self) -> bool {
        match self {
            Self::ToOneEmpty => true,
            Self::ToOne(_) => false,
            Self::ToMany(identifiers) => identifiers.is_empty(),
        }
    }

    /// The single identifier, if this is a populated to-one linkage.
    pub fn as_to_one(&self) -> Option<&ResourceIdentifier> {
        match self {
            Self::ToOne(identifier) => Some(identifier),
            _ => None,
        }
    }

    /// The identifiers, if this is a to-many linkage.
    pub fn as_to_many(&self) -> Option<&[ResourceIdentifier]> {
        match self {
            Self::ToMany(identifiers) => Some(identifiers),
            _ => None,
        }
    }

    /// Every identifier in this linkage, in order: none, one, or many.
    ///
    /// This is the single traversal point used by validation and by
    /// [`ResourceIndex`](crate::ResourceIndex), so the three states cannot
    /// drift apart.
    pub fn identifiers(&self) -> std::slice::Iter<'_, ResourceIdentifier> {
        match self {
            // An empty array literal is const-promoted to `&'static [T; 0]`,
            // so this borrows nothing and allocates nothing.
            Self::ToOneEmpty => [].iter(),
            Self::ToOne(identifier) => std::slice::from_ref(identifier).iter(),
            Self::ToMany(identifiers) => identifiers.iter(),
        }
    }

    /// How many resources this linkage names.
    pub fn len(&self) -> usize {
        self.identifiers().len()
    }
}

impl Serialize for Linkage {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::ToOneEmpty => serializer.serialize_none(),
            Self::ToOne(identifier) => identifier.serialize(serializer),
            Self::ToMany(identifiers) => identifiers.serialize(serializer),
        }
    }
}

impl From<ResourceIdentifier> for Linkage {
    fn from(identifier: ResourceIdentifier) -> Self {
        Self::ToOne(identifier)
    }
}

impl From<Option<ResourceIdentifier>> for Linkage {
    fn from(identifier: Option<ResourceIdentifier>) -> Self {
        match identifier {
            Some(identifier) => Self::ToOne(identifier),
            None => Self::ToOneEmpty,
        }
    }
}

impl From<Vec<ResourceIdentifier>> for Linkage {
    fn from(identifiers: Vec<ResourceIdentifier>) -> Self {
        Self::ToMany(identifiers)
    }
}
