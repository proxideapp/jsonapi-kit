use jsonapi_kit::{
    Document, JsonApiError, MemberNameError, Relationship, ReservedNameError, Resource,
    ResourceIdentifier, check_member_name,
};

#[test]
fn ordinary_names() {
    for name in [
        "a",
        "Z",
        "0",
        "title",
        "first-name",
        "first_name",
        "a b",
        "é",
        "漢字",
    ] {
        check_member_name(name).unwrap_or_else(|e| panic!("{name:?} rejected: {e}"));
    }
}

#[test]
fn empty_name() {
    assert_eq!(check_member_name(""), Err(MemberNameError::Empty));
}

#[test]
fn inside_only_characters() {
    for ch in ['-', '_', ' '] {
        assert_eq!(
            check_member_name(&format!("{ch}name")),
            Err(MemberNameError::BadBoundary(ch))
        );
        assert_eq!(
            check_member_name(&format!("name{ch}")),
            Err(MemberNameError::BadBoundary(ch))
        );
        // The same character is fine in the interior.
        check_member_name(&format!("na{ch}me")).unwrap();
    }
}

#[test]
fn forbidden_characters() {
    assert_eq!(
        check_member_name("a+b"),
        Err(MemberNameError::ForbiddenCharacter('+'))
    );
    assert_eq!(
        check_member_name("+ab"),
        Err(MemberNameError::ForbiddenCharacter('+'))
    );
    assert_eq!(
        check_member_name("a.b"),
        Err(MemberNameError::ForbiddenCharacter('.'))
    );
    assert_eq!(
        check_member_name("a:b"),
        Err(MemberNameError::ForbiddenCharacter(':'))
    );
}

#[test]
fn bad_resource_type_pointer() {
    let document = Document::from_resource(Resource::new("bad+type", "1"));
    let report = document.validate().unwrap_err();

    let invalid = report
        .errors()
        .iter()
        .find(|e| matches!(e, JsonApiError::InvalidMemberName { .. }))
        .unwrap();

    assert_eq!(invalid.pointer().unwrap().as_str(), "/data/type");
}

#[test]
fn bad_relationship_name_pointer() {
    let mut resource = Resource::new("articles", "1");
    resource.set_relationship(
        "bad+name",
        Relationship::to_one(ResourceIdentifier::new("people", "9")),
    );

    let report = Document::from_resource(resource).validate().unwrap_err();
    let invalid = report
        .errors()
        .iter()
        .find(|e| matches!(e, JsonApiError::InvalidMemberName { .. }))
        .unwrap();

    assert_eq!(
        invalid.pointer().unwrap().as_str(),
        "/data/relationships/bad+name"
    );
}

#[test]
fn nested_attribute_objects() {
    // The rules apply to *all* member names in a document, not only the ones
    // the specification names, so nested objects are walked too.
    let document = Document::parse(
        r#"{"data":{"type":"articles","id":"1","attributes":{"config":{"bad+name":1}}}}"#,
    )
    .unwrap();

    let report = document.validate().unwrap_err();
    let invalid = report
        .errors()
        .iter()
        .find(|e| matches!(e, JsonApiError::InvalidMemberName { .. }))
        .unwrap();

    assert_eq!(
        invalid.pointer().unwrap().as_str(),
        "/data/attributes/config/bad+name"
    );
}

#[test]
fn attribute_arrays() {
    let document = Document::parse(
        r#"{"data":{"type":"articles","id":"1","attributes":{"items":[{"ok":1},{"bad+name":2}]}}}"#,
    )
    .unwrap();

    let report = document.validate().unwrap_err();
    assert_eq!(
        report.errors()[0].pointer().unwrap().as_str(),
        "/data/attributes/items/1/bad+name"
    );
}

#[test]
fn reserved_attribute_names() {
    let document = Document::parse(
        r#"{"data":{"type":"articles","id":"1","attributes":{"type":"x","id":"y"}}}"#,
    )
    .unwrap();

    let report = document.validate().unwrap_err();
    let reserved: Vec<_> = report
        .errors()
        .iter()
        .filter(|e| {
            matches!(
                e,
                JsonApiError::ReservedMemberName {
                    reason: ReservedNameError::ReservedByResource,
                    ..
                }
            )
        })
        .collect();

    assert_eq!(reserved.len(), 2);
    assert_eq!(
        reserved[0].pointer().unwrap().as_str(),
        "/data/attributes/type"
    );
}

#[test]
fn shared_field_namespace() {
    let document = Document::parse(
        r#"{"data":{"type":"articles","id":"1","attributes":{"author":"x"},"relationships":{"author":{"data":null}}}}"#,
    )
    .unwrap();

    let report = document.validate().unwrap_err();
    let collision = report
        .errors()
        .iter()
        .find(|e| {
            matches!(
                e,
                JsonApiError::ReservedMemberName {
                    reason: ReservedNameError::SharedNamespaceCollision,
                    ..
                }
            )
        })
        .unwrap();

    assert_eq!(
        collision.pointer().unwrap().as_str(),
        "/data/relationships/author"
    );
}

#[test]
fn member_name_check_disabled() {
    let document = Document::from_resource(Resource::new("bad+type", "1"));
    let options = jsonapi_kit::ValidationOptions {
        member_names: false,
        ..jsonapi_kit::ValidationOptions::default()
    };

    document.validate_with(options).unwrap();
}
