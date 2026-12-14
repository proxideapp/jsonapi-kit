use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use jsonapi_kit::{IdKind, Meta, ResourceIdentifier};

fn hash_of(identifier: &ResourceIdentifier) -> u64 {
    let mut hasher = DefaultHasher::new();
    identifier.hash(&mut hasher);
    hasher.finish()
}

#[test]
fn type_rename() {
    let json = r#"{"type":"people","id":"9"}"#;
    let identifier: ResourceIdentifier = serde_json::from_str(json).unwrap();

    assert_eq!(identifier.resource_type, "people");
    assert_eq!(serde_json::to_string(&identifier).unwrap(), json);
}

#[test]
fn absent_members() {
    assert_eq!(
        serde_json::to_string(&ResourceIdentifier::new("a", "1")).unwrap(),
        r#"{"type":"a","id":"1"}"#
    );
    assert_eq!(
        serde_json::to_string(&ResourceIdentifier::local("a", "tmp")).unwrap(),
        r#"{"type":"a","lid":"tmp"}"#
    );
}

#[test]
fn equality_without_meta() {
    let plain = ResourceIdentifier::new("people", "9");
    let annotated = ResourceIdentifier::new("people", "9").with_meta(Meta::of("note", 1));

    assert_eq!(plain, annotated);
    assert_eq!(hash_of(&plain), hash_of(&annotated));
}

#[test]
fn id_vs_lid() {
    assert_ne!(
        ResourceIdentifier::new("people", "9"),
        ResourceIdentifier::local("people", "9")
    );
}

#[test]
fn equality_by_type_and_id() {
    let base = ResourceIdentifier::new("people", "9");

    assert_ne!(base, ResourceIdentifier::new("people", "10"));
    assert_ne!(base, ResourceIdentifier::new("comments", "9"));
}

#[test]
fn key_id_kind() {
    let server = ResourceIdentifier::new("people", "9");
    let key = server.key().unwrap();
    assert_eq!(key.kind, IdKind::Id);
    assert_eq!(key.resource_type, "people");
    assert_eq!(key.id, "9");

    let local = ResourceIdentifier::local("people", "tmp");
    assert_eq!(local.key().unwrap().kind, IdKind::Lid);
}

#[test]
fn key_without_single_id() {
    let neither = ResourceIdentifier {
        resource_type: "people".to_owned(),
        id: None,
        lid: None,
        meta: None,
    };
    let both = ResourceIdentifier {
        resource_type: "people".to_owned(),
        id: Some("9".to_owned()),
        lid: Some("tmp".to_owned()),
        meta: None,
    };

    assert!(neither.key().is_none());
    assert!(both.key().is_none());
}

#[test]
fn any_id_precedence() {
    assert_eq!(ResourceIdentifier::new("a", "1").any_id(), Some("1"));
    assert_eq!(ResourceIdentifier::local("a", "tmp").any_id(), Some("tmp"));
}

#[test]
fn meta_round_trip() {
    let json = r#"{"type":"people","id":"9","meta":{"role":"author"}}"#;
    let identifier: ResourceIdentifier = serde_json::from_str(json).unwrap();

    assert_eq!(
        identifier.meta.as_ref().unwrap().get_as::<String>("role"),
        Some("author".to_owned())
    );
    assert_eq!(serde_json::to_string(&identifier).unwrap(), json);
}
