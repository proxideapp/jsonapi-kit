//! Property tests for the hand-written serde impls.
//!
//! `Linkage` and `PrimaryData` are the only places in the crate where the wire
//! form and the Rust form can silently diverge — everything else is derived.
//! Their state space is a product (4 linkage states x k relationships x 3
//! primary-data shapes x the optional members), which a table of examples can
//! only sample. These properties cover it.
//!
//! Strategies are hand-written rather than derived, so proptest is the only
//! dev-dependency this file needs.

use jsonapi_kit::{
    Attributes, Document, Linkage, Meta, Pointer, PrimaryData, Relationship, Resource,
    ResourceIdentifier,
};
use proptest::prelude::*;
use serde_json::{Map, Value};

/// A legal JSON:API member name.
fn member_name() -> impl Strategy<Value = String> {
    "[a-z][a-z0-9]{0,5}".prop_map(String::from)
}

/// A scalar JSON value. Floats are excluded so equality is exact.
fn scalar() -> impl Strategy<Value = Value> {
    prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::from),
        any::<i32>().prop_map(Value::from),
        "[a-z ]{0,8}".prop_map(Value::from),
    ]
}

/// A free-form JSON object, at most two levels deep.
fn json_object() -> impl Strategy<Value = Map<String, Value>> {
    let nested = prop::collection::vec((member_name(), scalar()), 0..3)
        .prop_map(|entries| Value::Object(entries.into_iter().collect()));
    let value = prop_oneof![3 => scalar(), 1 => nested];

    prop::collection::vec((member_name(), value), 0..4)
        .prop_map(|entries| entries.into_iter().collect())
}

fn resource_identifier() -> impl Strategy<Value = ResourceIdentifier> {
    (member_name(), "[a-z0-9]{1,4}", any::<bool>(), any::<bool>()).prop_map(
        |(resource_type, id, is_local, with_meta)| {
            let mut identifier = if is_local {
                ResourceIdentifier::local(resource_type, id)
            } else {
                ResourceIdentifier::new(resource_type, id)
            };
            if with_meta {
                identifier.meta = Some(Meta::of("n", 1));
            }
            identifier
        },
    )
}

/// All four linkage states, `None` standing for an absent `data` member.
fn linkage() -> impl Strategy<Value = Option<Linkage>> {
    prop_oneof![
        Just(None),
        Just(Some(Linkage::ToOneEmpty)),
        resource_identifier().prop_map(|id| Some(Linkage::ToOne(id))),
        prop::collection::vec(resource_identifier(), 0..3)
            .prop_map(|ids| Some(Linkage::ToMany(ids))),
    ]
}

fn relationship() -> impl Strategy<Value = Relationship> {
    (linkage(), any::<bool>(), any::<bool>()).prop_map(|(data, with_link, with_meta)| {
        let mut relationship = Relationship {
            data,
            ..Relationship::default()
        };
        if with_link {
            relationship.links.insert("self", "http://x/1".into());
        }
        if with_meta {
            relationship.meta = Some(Meta::of("count", 1));
        }
        relationship
    })
}

fn resource() -> impl Strategy<Value = Resource> {
    (
        member_name(),
        "[a-z0-9]{1,4}",
        any::<bool>(),
        json_object(),
        prop::collection::vec((member_name(), relationship()), 0..4),
        any::<bool>(),
    )
        .prop_map(
            |(resource_type, id, is_local, attributes, relationships, with_link)| {
                let mut resource = if is_local {
                    Resource::local(resource_type, id)
                } else {
                    Resource::new(resource_type, id)
                };
                resource.attributes = Attributes(attributes);
                for (name, relationship) in relationships {
                    resource.set_relationship(name, relationship);
                }
                if with_link {
                    resource.links.insert("self", "http://x/1".into());
                }
                resource
            },
        )
}

/// All four primary-data states, `None` standing for an absent `data` member.
fn primary_data() -> impl Strategy<Value = Option<PrimaryData>> {
    prop_oneof![
        Just(None),
        Just(Some(PrimaryData::Null)),
        resource().prop_map(|r| Some(PrimaryData::one(r))),
        prop::collection::vec(resource(), 0..3).prop_map(|rs| Some(PrimaryData::Many(rs))),
    ]
}

fn document() -> impl Strategy<Value = Document> {
    (
        primary_data(),
        prop::option::of(prop::collection::vec(resource(), 0..3)),
        prop::option::of(json_object()),
        any::<bool>(),
        // Prefixed so a generated extension member can never collide with a
        // member the base specification defines.
        prop::collection::vec((member_name(), scalar()), 0..2),
    )
        .prop_map(|(data, included, meta, with_link, unknown)| {
            let mut document = Document {
                data,
                included,
                meta: meta.map(Meta),
                ..Document::default()
            };
            if with_link {
                document.set_link("self", "http://x/articles");
            }
            for (name, value) in unknown {
                document.unknown.insert(format!("x-{name}"), value);
            }
            document
        })
}

proptest! {
    /// The load-bearing property: no document changes shape on a round trip.
    ///
    /// This is what catches `Some(ToOneEmpty)` collapsing to `None`, `[]`
    /// becoming `null`, and `One`/`Many` confusion.
    #[test]
    fn document_round_trip(document in document()) {
        let json = document.to_json().unwrap();
        let reparsed = Document::parse(&json).unwrap();

        prop_assert_eq!(&document, &reparsed, "diverged through: {}", json);
        prop_assert_eq!(reparsed.to_json().unwrap(), json);
    }

    /// Relationship linkage in isolation, so a failure points at `Linkage`
    /// rather than at the document around it.
    #[test]
    fn relationship_round_trip(relationship in relationship()) {
        let json = serde_json::to_string(&relationship).unwrap();
        let reparsed: Relationship = serde_json::from_str(&json).unwrap();

        prop_assert_eq!(&relationship.data, &reparsed.data, "diverged through: {}", json);
        prop_assert_eq!(&relationship, &reparsed);
    }

    /// Pointer escaping is an involution, including for names that already
    /// contain `~0` and `~1`.
    #[test]
    fn pointer_escaping(token in any::<String>()) {
        let pointer = Pointer::root().child(&token);
        let tokens: Vec<String> = pointer.tokens().collect();

        prop_assert_eq!(tokens, vec![token]);
    }

    /// Pointers compose without losing any segment.
    #[test]
    fn pointer_composition(segments in prop::collection::vec(any::<String>(), 1..5)) {
        let mut pointer = Pointer::root();
        for segment in &segments {
            pointer = pointer.child(segment);
        }

        prop_assert_eq!(pointer.tokens().collect::<Vec<_>>(), segments);
    }

    /// Validation must never panic, whatever it is handed — including
    /// documents that are deliberately invalid.
    #[test]
    fn validation_no_panic(document in document()) {
        let _ = document.validate();
        let _ = document.validate_with(jsonapi_kit::ValidationOptions::strict());
        let _ = document.validate_with(jsonapi_kit::ValidationOptions::permissive());
    }

    /// Indexing must never panic, and every resource it holds must be findable.
    #[test]
    fn index_coverage(document in document()) {
        let index = document.index();

        for resource in document.resources() {
            if let Some(key) = resource.key() {
                prop_assert!(
                    index.resolve(&resource.identifier()).is_some(),
                    "{:?} was indexed but not findable",
                    key
                );
            }
        }
    }
}
