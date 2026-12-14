//! The four-state matrix. Everything downstream assumes these hold.

use jsonapi_kit::{Linkage, Relationship, ResourceIdentifier};

/// Round-trip a relationship's JSON and return both the parsed linkage and the
/// re-serialized text, so state and wire form are checked together.
fn round_trip(json: &str) -> (Option<Linkage>, String) {
    let relationship: Relationship = serde_json::from_str(json).unwrap();
    let text = serde_json::to_string(&relationship).unwrap();
    (relationship.data, text)
}

#[test]
fn absent_data() {
    let (data, json) = round_trip(r#"{"meta":{"note":1}}"#);

    assert_eq!(data, None);
    assert_eq!(json, r#"{"meta":{"note":1}}"#);
}

#[test]
fn null_data() {
    let (data, json) = round_trip(r#"{"data":null}"#);

    assert_eq!(data, Some(Linkage::ToOneEmpty));
    assert_eq!(json, r#"{"data":null}"#);
}

#[test]
fn to_one_data() {
    let (data, json) = round_trip(r#"{"data":{"type":"people","id":"9"}}"#);

    assert_eq!(
        data,
        Some(Linkage::ToOne(ResourceIdentifier::new("people", "9")))
    );
    assert_eq!(json, r#"{"data":{"type":"people","id":"9"}}"#);
}

#[test]
fn empty_to_many_data() {
    let (data, json) = round_trip(r#"{"data":[]}"#);

    assert_eq!(data, Some(Linkage::ToMany(Vec::new())));
    assert_eq!(json, r#"{"data":[]}"#);
}

#[test]
fn populated_to_many_data() {
    let (data, json) =
        round_trip(r#"{"data":[{"type":"tags","id":"1"},{"type":"tags","id":"2"}]}"#);

    assert_eq!(
        data,
        Some(Linkage::ToMany(vec![
            ResourceIdentifier::new("tags", "1"),
            ResourceIdentifier::new("tags", "2"),
        ]))
    );
    assert_eq!(
        json,
        r#"{"data":[{"type":"tags","id":"1"},{"type":"tags","id":"2"}]}"#
    );
}

#[test]
fn four_states() {
    let absent = round_trip(r#"{"meta":{}}"#).0;
    let null = round_trip(r#"{"data":null}"#).0;
    let empty_many = round_trip(r#"{"data":[]}"#).0;
    let one = round_trip(r#"{"data":{"type":"a","id":"1"}}"#).0;

    let states = [&absent, &null, &empty_many, &one];
    for (i, left) in states.iter().enumerate() {
        for (j, right) in states.iter().enumerate() {
            if i != j {
                assert_ne!(left, right, "states {i} and {j} must differ");
            }
        }
    }
}

#[test]
fn empty_to_many_vs_empty_to_one() {
    // The distinction the whole design exists to preserve: `[]` says "this
    // collection has no members"; `null` says "this singular relationship
    // points at nothing".
    assert_ne!(Linkage::ToMany(Vec::new()), Linkage::ToOneEmpty);
    assert!(Linkage::ToMany(Vec::new()).is_to_many());
    assert!(Linkage::ToOneEmpty.is_to_one());
    assert!(Linkage::ToMany(Vec::new()).is_empty());
    assert!(Linkage::ToOneEmpty.is_empty());
}

#[test]
fn identifiers() {
    assert_eq!(Linkage::ToOneEmpty.identifiers().count(), 0);
    assert_eq!(
        Linkage::ToOne(ResourceIdentifier::new("a", "1"))
            .identifiers()
            .count(),
        1
    );
    assert_eq!(
        Linkage::ToMany(vec![
            ResourceIdentifier::new("a", "1"),
            ResourceIdentifier::new("a", "2"),
        ])
        .identifiers()
        .count(),
        2
    );
}

#[test]
fn len() {
    for linkage in [
        Linkage::ToOneEmpty,
        Linkage::ToOne(ResourceIdentifier::new("a", "1")),
        Linkage::ToMany(vec![ResourceIdentifier::new("a", "1")]),
    ] {
        assert_eq!(linkage.len(), linkage.identifiers().count());
    }
}

#[test]
fn shape_accessors() {
    let one = Linkage::ToOne(ResourceIdentifier::new("a", "1"));
    let many = Linkage::ToMany(vec![ResourceIdentifier::new("a", "1")]);

    assert!(one.as_to_one().is_some());
    assert!(one.as_to_many().is_none());
    assert!(many.as_to_many().is_some());
    assert!(many.as_to_one().is_none());
    assert!(Linkage::ToOneEmpty.as_to_one().is_none());
    assert!(Linkage::ToOneEmpty.as_to_many().is_none());
}

#[test]
fn scalar_linkage() {
    for json in [
        r#"{"data":42}"#,
        r#"{"data":"nope"}"#,
        r#"{"data":true}"#,
        r#"{"data":1.5}"#,
    ] {
        assert!(
            serde_json::from_str::<Relationship>(json).is_err(),
            "{json} should not parse"
        );
    }
}

#[test]
fn conversions() {
    assert_eq!(
        Linkage::from(ResourceIdentifier::new("a", "1")),
        Linkage::ToOne(ResourceIdentifier::new("a", "1"))
    );
    assert_eq!(
        Linkage::from(None::<ResourceIdentifier>),
        Linkage::ToOneEmpty
    );
    assert_eq!(Linkage::from(Vec::new()), Linkage::ToMany(Vec::new()));
}
