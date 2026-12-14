//! Compound-document checks: duplicates, full linkage, and dangling linkage.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::document::Document;
use crate::error::JsonApiError;
use crate::identifier::{IdKind, ResourceKey};
use crate::pointer::Pointer;
use crate::resource::Resource;

/// An owned identity key, for the sets the BFS needs to keep across borrows.
type OwnedKey = (String, IdKind, String);

/// Promote a borrowed key to an owned one.
fn owned(key: ResourceKey<'_>) -> OwnedKey {
    (key.resource_type.to_owned(), key.kind, key.id.to_owned())
}

/// Report resources that share a type and id.
///
/// Primary data is checked first, then `included`, so the pointer names the
/// later of each colliding pair.
pub(crate) fn check_duplicates(document: &Document, errors: &mut Vec<JsonApiError>) {
    let mut seen: HashSet<OwnedKey> = HashSet::new();

    let primary = document
        .primary_resources()
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let at = match &document.data {
                Some(crate::document::PrimaryData::Many(_)) => {
                    Pointer::root().child("data").index(i)
                }
                _ => Pointer::root().child("data"),
            };
            (r, at)
        });
    let included = document
        .included_resources()
        .iter()
        .enumerate()
        .map(|(i, r)| (r, Pointer::root().child("included").index(i)));

    for (resource, at) in primary.chain(included) {
        let Some(key) = resource.key() else { continue };
        if !seen.insert(owned(key)) {
            errors.push(JsonApiError::DuplicateResource {
                pointer: at,
                resource_type: key.resource_type.to_owned(),
                id: key.id.to_owned(),
            });
        }
    }
}

/// Report `included` resources unreachable from the primary data.
///
/// This is a breadth-first traversal, not a set-membership test, and is
/// therefore **stricter than the specification's literal wording**. The spec
/// requires every included resource to be "identified by at least one resource
/// identifier object in the same document", which a mutually-referencing island
/// (`b` links to `c`, `c` links to `b`, nothing links to either) satisfies
/// while being exactly the orphan the full-linkage rule exists to forbid. The
/// BFS catches it.
pub(crate) fn check_full_linkage(document: &Document, errors: &mut Vec<JsonApiError>) {
    let included = document.included_resources();
    if included.is_empty() {
        return;
    }

    let mut frontier: VecDeque<OwnedKey> = VecDeque::new();
    let mut queued: HashSet<OwnedKey> = HashSet::new();

    // Seed from the primary data: the resources themselves and everything
    // their relationships name.
    for resource in document.primary_resources() {
        if let Some(key) = resource.key() {
            queued.insert(owned(key));
        }
        for identifier in resource.linked_identifiers() {
            if let Some(key) = identifier.key()
                && queued.insert(owned(key))
            {
                frontier.push_back(owned(key));
            }
        }
    }

    // Looked up once per step of the traversal, so a scan of `included`
    // here would make the check quadratic. Of two resources with one
    // identity, the first is the one that is found.
    let mut by_key: HashMap<OwnedKey, &Resource> = HashMap::with_capacity(included.len());
    for resource in included {
        if let Some(key) = resource.key() {
            by_key.entry(owned(key)).or_insert(resource);
        }
    }

    let mut reachable: HashSet<OwnedKey> = HashSet::new();
    while let Some(key) = frontier.pop_front() {
        let Some(&resource) = by_key.get(&key) else {
            continue;
        };
        if !reachable.insert(key) {
            continue;
        }
        for identifier in resource.linked_identifiers() {
            if let Some(next) = identifier.key()
                && queued.insert(owned(next))
            {
                frontier.push_back(owned(next));
            }
        }
    }

    for (i, resource) in included.iter().enumerate() {
        let Some(key) = resource.key() else { continue };
        if !reachable.contains(&owned(key)) {
            errors.push(JsonApiError::UnreferencedInclude {
                pointer: Pointer::root().child("included").index(i),
                resource_type: key.resource_type.to_owned(),
                id: key.id.to_owned(),
            });
        }
    }
}

/// Report linkage naming a resource the document does not contain.
///
/// Only run when [`ValidationOptions::require_resolvable_linkage`] is set: a
/// document may legitimately reference a resource without including it, which
/// is a sparse compound document rather than an error.
///
/// [`ValidationOptions::require_resolvable_linkage`]: crate::ValidationOptions::require_resolvable_linkage
pub(crate) fn check_resolvable_linkage(document: &Document, errors: &mut Vec<JsonApiError>) {
    let present: HashSet<OwnedKey> = document
        .resources()
        .filter_map(Resource::key)
        .map(owned)
        .collect();

    for (resource, at) in resources_with_pointers(document) {
        for (name, relationship) in resource.relationships.iter() {
            let base = at.child("relationships").child(name).child("data");
            let to_many = relationship
                .data
                .as_ref()
                .is_some_and(crate::linkage::Linkage::is_to_many);

            for (i, identifier) in relationship.identifiers().enumerate() {
                let Some(key) = identifier.key() else {
                    continue;
                };
                if present.contains(&owned(key)) {
                    continue;
                }
                errors.push(JsonApiError::DanglingLinkage {
                    pointer: if to_many { base.index(i) } else { base.clone() },
                    resource_type: key.resource_type.to_owned(),
                    id: key.id.to_owned(),
                });
            }
        }
    }
}

/// Every resource in the document paired with the pointer that reaches it.
pub(crate) fn resources_with_pointers(
    document: &Document,
) -> impl Iterator<Item = (&Resource, Pointer)> {
    let is_many = matches!(document.data, Some(crate::document::PrimaryData::Many(_)));
    let primary = document
        .primary_resources()
        .iter()
        .enumerate()
        .map(move |(i, resource)| {
            let at = Pointer::root().child("data");
            (resource, if is_many { at.index(i) } else { at })
        });
    let included = document
        .included_resources()
        .iter()
        .enumerate()
        .map(|(i, resource)| (resource, Pointer::root().child("included").index(i)));

    primary.chain(included)
}
