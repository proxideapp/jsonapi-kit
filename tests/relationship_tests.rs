use jsonapi_kit::{Linkage, Links, Meta, Relationship, Relationships, ResourceIdentifier};

#[test]
fn constructors() {
    let links: Links = serde_json::from_str(r#"{"self":"s"}"#).unwrap();

    for relationship in [
        Relationship::to_one(ResourceIdentifier::new("a", "1")),
        Relationship::to_one_empty(),
        Relationship::to_many([]),
        Relationship::links_only(links),
        Relationship::meta_only(Meta::of("count", 1)),
    ] {
        assert!(!relationship.is_empty());
    }
}

#[test]
fn default_relationship() {
    assert!(Relationship::default().is_empty());
}

#[test]
fn links_only() {
    let links: Links = serde_json::from_str(r#"{"self":"s","related":"r"}"#).unwrap();
    let relationship = Relationship::links_only(links);

    assert_eq!(
        serde_json::to_string(&relationship).unwrap(),
        r#"{"links":{"self":"s","related":"r"}}"#
    );
}

#[test]
fn meta_only() {
    let relationship = Relationship::meta_only(Meta::of("count", 3));

    assert_eq!(
        serde_json::to_string(&relationship).unwrap(),
        r#"{"meta":{"count":3}}"#
    );
}

#[test]
fn member_order() {
    let relationship = Relationship::to_one(ResourceIdentifier::new("people", "9"))
        .with_link("self", "s")
        .with_meta(Meta::of("count", 1));

    assert_eq!(
        serde_json::to_string(&relationship).unwrap(),
        r#"{"links":{"self":"s"},"data":{"type":"people","id":"9"},"meta":{"count":1}}"#
    );
}

#[test]
fn identifiers_without_data() {
    let relationship = Relationship::meta_only(Meta::new());

    assert_eq!(relationship.identifiers().count(), 0);
    assert_eq!(relationship.data, None);
}

#[test]
fn identifiers() {
    let relationship = Relationship::to_many([
        ResourceIdentifier::new("tags", "1"),
        ResourceIdentifier::new("tags", "2"),
    ]);

    assert_eq!(
        relationship.identifiers().collect::<Vec<_>>(),
        [
            &ResourceIdentifier::new("tags", "1"),
            &ResourceIdentifier::new("tags", "2"),
        ]
    );
}

#[test]
fn empty_to_many() {
    assert_eq!(
        serde_json::to_string(&Relationship::to_many([])).unwrap(),
        r#"{"data":[]}"#
    );
    assert_eq!(
        serde_json::to_string(&Relationship::to_one_empty()).unwrap(),
        r#"{"data":null}"#
    );
}

#[test]
fn relationships_order() {
    let json = r#"{"comments":{"data":[]},"author":{"data":null}}"#;
    let relationships: Relationships = serde_json::from_str(json).unwrap();

    assert_eq!(
        relationships.keys().collect::<Vec<_>>(),
        ["comments", "author"]
    );
    assert_eq!(
        relationships.get("author").unwrap().data,
        Some(Linkage::ToOneEmpty)
    );
    assert_eq!(serde_json::to_string(&relationships).unwrap(), json);
}
