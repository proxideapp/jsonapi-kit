use std::collections::HashMap;

use crate::document::Document;
use crate::error::JsonApiError;
use crate::identifier::{IdKind, ResourceIdentifier};
use crate::pointer::Pointer;
use crate::relationship::Relationship;
use crate::resource::Resource;

/// Borrowed index of a document's resources by type and id.
///
/// Primary data and `included` share the index so self-links resolve.
///
/// # Example
///
/// ```
/// use jsonapi_kit::Document;
///
/// let doc = Document::parse(
///     r#"{
///         "data": {
///             "type": "articles",
///             "id": "1",
///             "relationships": {
///                 "author": { "data": { "type": "people", "id": "9" } }
///             }
///         },
///         "included": [
///             { "type": "people", "id": "9", "attributes": { "name": "Dan" } }
///         ]
///     }"#,
/// )
/// .unwrap();
///
/// let index = doc.index();
/// let article = &doc.primary_resources()[0];
/// let author = index.related_by_name(article, "author").unwrap().remove(0);
///
/// assert_eq!(author.attributes.get_as::<String>("name").unwrap(), "Dan");
/// ```
#[derive(Debug, Clone, Default)]
pub struct ResourceIndex<'doc> {
    // Two levels rather than a flat map keyed by a tuple: `HashMap<&str, _>`
    // can be queried with a shorter-lived `&str` because `&str: Borrow<str>`,
    // whereas tuple and lifetime-shortened keys cannot. Separate `ids` and
    // `lids` keep `id: "1"` from colliding with `lid: "1"`.
    ids: HashMap<&'doc str, HashMap<&'doc str, &'doc Resource>>,
    lids: HashMap<&'doc str, HashMap<&'doc str, &'doc Resource>>,
}

impl<'doc> ResourceIndex<'doc> {
    /// Index a document's primary data and `included` resources.
    pub fn new(document: &'doc Document) -> Self {
        let mut index = Self::default();
        for resource in document.resources() {
            index.insert(resource);
        }
        index
    }

    /// Add one resource to the index.
    fn insert(&mut self, resource: &'doc Resource) {
        let Some(key) = resource.key() else { return };
        let by_type = match key.kind {
            IdKind::Id => &mut self.ids,
            IdKind::Lid => &mut self.lids,
        };
        by_type
            .entry(key.resource_type)
            .or_default()
            .insert(key.id, resource);
    }

    /// Look up a resource by type and server-assigned id.
    pub fn get(&self, resource_type: &str, id: &str) -> Option<&'doc Resource> {
        self.ids.get(resource_type)?.get(id).copied()
    }

    /// Look up a resource by type and client-generated local id.
    pub fn get_local(&self, resource_type: &str, lid: &str) -> Option<&'doc Resource> {
        self.lids.get(resource_type)?.get(lid).copied()
    }

    /// Resolve a resource identifier to the resource it denotes.
    pub fn resolve(&self, identifier: &ResourceIdentifier) -> Option<&'doc Resource> {
        let key = identifier.key()?;
        match key.kind {
            IdKind::Id => self.get(key.resource_type, key.id),
            IdKind::Lid => self.get_local(key.resource_type, key.id),
        }
    }

    /// Resolve every identifier in a relationship's linkage, in order.
    ///
    /// Identifiers the document does not contain are skipped — a sparse
    /// compound document is legal. Use [`ResourceIndex::try_related`] when a
    /// missing target should be an error.
    pub fn related(&self, relationship: &Relationship) -> Vec<&'doc Resource> {
        relationship
            .identifiers()
            .filter_map(|identifier| self.resolve(identifier))
            .collect()
    }

    /// Like [`ResourceIndex::related`], but fails on the first identifier the
    /// document does not contain.
    pub fn try_related(
        &self,
        relationship: &Relationship,
    ) -> Result<Vec<&'doc Resource>, JsonApiError> {
        relationship
            .identifiers()
            .map(|identifier| {
                self.resolve(identifier)
                    .ok_or_else(|| JsonApiError::DanglingLinkage {
                        pointer: Pointer::root(),
                        resource_type: identifier.resource_type.clone(),
                        id: identifier.any_id().unwrap_or_default().to_owned(),
                    })
            })
            .collect()
    }

    /// Resolve a named relationship of a resource in one call.
    ///
    /// Returns `None` when the resource has no such relationship, and an empty
    /// vector when it has one that resolves to nothing.
    pub fn related_by_name(&self, resource: &Resource, name: &str) -> Option<Vec<&'doc Resource>> {
        Some(self.related(resource.relationship(name)?))
    }

    /// Resolve a to-one relationship to its single target.
    pub fn related_one(&self, resource: &Resource, name: &str) -> Option<&'doc Resource> {
        self.resolve(resource.relationship(name)?.data.as_ref()?.as_to_one()?)
    }

    /// How many resources are indexed.
    pub fn len(&self) -> usize {
        let count = |maps: &HashMap<&str, HashMap<&str, &Resource>>| {
            maps.values().map(HashMap::len).sum::<usize>()
        };
        count(&self.ids) + count(&self.lids)
    }

    /// True when the index holds no resources.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Document {
    /// Build a `(type, id)` index over the primary data and `included`.
    ///
    /// The index borrows this document, so it must not outlive it.
    pub fn index(&self) -> ResourceIndex<'_> {
        ResourceIndex::new(self)
    }
}
