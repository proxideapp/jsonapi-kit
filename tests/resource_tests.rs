use jsonapi_kit::{IdKind, Meta, Relationship, Resource, ResourceIdentifier};

#[test]
fn full_round_trip() {
    let json = r#"{"type":"articles","id":"1","attributes":{"title":"Rust"},"relationships":{"author":{"data":{"type":"people","id":"9"}}},"links":{"self":"http://example.com/articles/1"}}"#;
    let resource: Resource = serde_json::from_str(json).unwrap();

    assert_eq!(resource.resource_type, "articles");
    assert_eq!(resource.id.as_deref(), Some("1"));
    assert_eq!(serde_json::to_string(&resource).unwrap(), json);
}

#[test]
fn empty_containers() {
    assert_eq!(
        serde_json::to_string(&Resource::new("articles", "1")).unwrap(),
        r#"{"type":"articles","id":"1"}"#
    );
}

#[test]
fn local_resource() {
    let resource = Resource::local("articles", "tmp-1");

    assert_eq!(
        serde_json::to_string(&resource).unwrap(),
        r#"{"type":"articles","lid":"tmp-1"}"#
    );
    assert_eq!(resource.key().unwrap().kind, IdKind::Lid);
}

#[test]
fn identifier_without_meta() {
    let mut resource = Resource::new("people", "9");
    resource.meta = Some(Meta::of("role", "author"));

    let identifier = resource.identifier();

    assert_eq!(identifier, ResourceIdentifier::new("people", "9"));
    assert!(identifier.meta.is_none());
}

#[test]
fn get_as() {
    let mut resource = Resource::new("articles", "1");
    resource.set_attribute("title", "Rust").unwrap();
    resource.set_attribute("views", 42).unwrap();

    assert_eq!(
        resource.attributes.get_as::<String>("title").unwrap(),
        "Rust"
    );
    assert_eq!(resource.attributes.get_as::<u32>("views").unwrap(), 42);
    assert_eq!(resource.attributes.get_as::<String>("views"), None);
}

#[test]
fn identifier_shape() {
    // A relationship endpoint's payload is a bare identifier; a primary-data
    // endpoint's is a full resource. The JSON alone cannot tell them apart,
    // so this is the test that does.
    let bare: Resource = serde_json::from_str(r#"{"type":"people","id":"9"}"#).unwrap();
    let full: Resource =
        serde_json::from_str(r#"{"type":"people","id":"9","attributes":{"n":1}}"#).unwrap();

    assert!(bare.is_identifier_shaped());
    assert!(!full.is_identifier_shaped());
}

#[test]
fn links_only_shape() {
    let resource: Resource =
        serde_json::from_str(r#"{"type":"people","id":"9","links":{"self":"s"}}"#).unwrap();

    assert!(!resource.is_identifier_shaped());
}

#[test]
fn relationship_by_name() {
    let mut resource = Resource::new("articles", "1");
    resource.set_relationship(
        "author",
        Relationship::to_one(ResourceIdentifier::new("people", "9")),
    );

    assert!(resource.relationship("author").is_some());
    assert!(resource.relationship("missing").is_none());
}

#[test]
fn linked_identifiers() {
    let mut resource = Resource::new("articles", "1");
    resource.set_relationship(
        "author",
        Relationship::to_one(ResourceIdentifier::new("people", "9")),
    );
    resource.set_relationship(
        "comments",
        Relationship::to_many([
            ResourceIdentifier::new("comments", "5"),
            ResourceIdentifier::new("comments", "12"),
        ]),
    );
    resource.set_relationship("editor", Relationship::to_one_empty());

    assert_eq!(resource.linked_identifiers().count(), 3);
}

#[test]
fn any_id_precedence() {
    assert_eq!(Resource::new("a", "1").any_id(), Some("1"));
    assert_eq!(Resource::local("a", "tmp").any_id(), Some("tmp"));
    assert_eq!(Resource::default().any_id(), None);
}

#[test]
fn unknown_members() {
    // Only `Document` preserves undefined members; a resource does not, and
    // that asymmetry is deliberate.
    let resource: Resource =
        serde_json::from_str(r#"{"type":"articles","id":"1","bogus":true}"#).unwrap();

    assert_eq!(
        serde_json::to_string(&resource).unwrap(),
        r#"{"type":"articles","id":"1"}"#
    );
}
