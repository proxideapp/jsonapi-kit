//! One test per specification rule, with the exact pointer asserted.

use jsonapi_kit::{
    Document, ErrorObject, IdentifierError, JsonApiError, Meta, Relationship, Resource,
    ResourceIdentifier, ValidationOptions,
};

/// Validate and return the collected errors, failing if the document was valid.
fn errors_of(document: &Document) -> Vec<JsonApiError> {
    document.validate().unwrap_err().into_errors()
}

/// Every pointer in a report, as strings.
fn pointers(errors: &[JsonApiError]) -> Vec<String> {
    errors
        .iter()
        .filter_map(|e| e.pointer())
        .map(|p| p.as_str().to_owned())
        .collect()
}

#[test]
fn data_with_errors() {
    let mut document = Document::from_resource(Resource::new("articles", "1"));
    document.errors = Some(vec![ErrorObject::titled("Boom")]);

    let errors = errors_of(&document);
    assert!(errors.iter().any(|e| matches!(
        e,
        JsonApiError::MutuallyExclusive {
            first: "data",
            second: "errors",
            ..
        }
    )));
}

#[test]
fn empty_document() {
    let errors = errors_of(&Document::default());

    assert!(errors.iter().any(|e| matches!(
        e,
        JsonApiError::MissingOneOf {
            members: ["data", "errors", "meta"],
            ..
        }
    )));
}

#[test]
fn meta_only_document() {
    Document::from_meta(Meta::of("copyright", "2026"))
        .validate()
        .unwrap();
}

#[test]
fn included_without_data() {
    let mut document = Document::from_meta(Meta::new());
    document.include(Resource::new("people", "9"));

    let errors = errors_of(&document);
    let missing = errors
        .iter()
        .find(|e| matches!(e, JsonApiError::MissingMember { member: "data", .. }))
        .unwrap();

    assert_eq!(missing.pointer().unwrap().as_str(), "/included");
}

#[test]
fn errors_with_included() {
    let mut document = Document::from_errors([ErrorObject::titled("Boom")]);
    document.include(Resource::new("people", "9"));

    let errors = errors_of(&document);
    assert!(errors.iter().any(|e| matches!(
        e,
        JsonApiError::MutuallyExclusive {
            first: "errors",
            second: "included",
            ..
        }
    )));
}

#[test]
fn duplicate_resources() {
    let document = Document::from_resources([
        Resource::new("articles", "1"),
        Resource::new("articles", "1"),
    ]);

    let errors = errors_of(&document);
    let duplicate = errors
        .iter()
        .find(|e| matches!(e, JsonApiError::DuplicateResource { .. }))
        .unwrap();

    assert_eq!(duplicate.pointer().unwrap().as_str(), "/data/1");
}

#[test]
fn identifier_without_id() {
    let mut resource = Resource::new("articles", "1");
    resource.set_relationship(
        "author",
        Relationship::to_one(ResourceIdentifier {
            resource_type: "people".to_owned(),
            id: None,
            lid: None,
            meta: None,
        }),
    );

    let errors = errors_of(&Document::from_resource(resource));
    let invalid = errors
        .iter()
        .find(|e| {
            matches!(
                e,
                JsonApiError::InvalidIdentifier {
                    reason: IdentifierError::NoId,
                    ..
                }
            )
        })
        .unwrap();

    assert_eq!(
        invalid.pointer().unwrap().as_str(),
        "/data/relationships/author/data"
    );
}

#[test]
fn identifier_with_id_and_lid() {
    let mut resource = Resource::new("articles", "1");
    resource.lid = Some("local-1".to_owned());

    let errors = errors_of(&Document::from_resource(resource));
    assert!(errors.iter().any(|e| matches!(
        e,
        JsonApiError::InvalidIdentifier {
            reason: IdentifierError::BothIds,
            ..
        }
    )));
}

#[test]
fn empty_relationship() {
    let mut resource = Resource::new("articles", "1");
    resource.set_relationship("author", Relationship::default());

    let errors = errors_of(&Document::from_resource(resource));
    let empty = errors
        .iter()
        .find(|e| {
            matches!(
                e,
                JsonApiError::MissingOneOf {
                    members: ["links", "data", "meta"],
                    ..
                }
            )
        })
        .unwrap();

    assert_eq!(
        empty.pointer().unwrap().as_str(),
        "/data/relationships/author"
    );
}

#[test]
fn unreferenced_includes() {
    let mut document = Document::from_resource(Resource::new("articles", "1"));
    document.include(Resource::new("people", "9"));

    let errors = errors_of(&document);
    let orphan = errors
        .iter()
        .find(|e| matches!(e, JsonApiError::UnreferencedInclude { .. }))
        .unwrap();

    assert_eq!(orphan.pointer().unwrap().as_str(), "/included/0");
}

#[test]
fn referenced_include() {
    let mut article = Resource::new("articles", "1");
    article.set_relationship(
        "author",
        Relationship::to_one(ResourceIdentifier::new("people", "9")),
    );

    let mut document = Document::from_resource(article);
    document.include(Resource::new("people", "9"));

    document.validate().unwrap();
}

#[test]
fn transitive_linkage() {
    // article -> author, author -> employer. The employer is reachable only
    // through the included author, which a set-membership check would still
    // accept but only a traversal proves.
    let mut article = Resource::new("articles", "1");
    article.set_relationship(
        "author",
        Relationship::to_one(ResourceIdentifier::new("people", "9")),
    );

    let mut author = Resource::new("people", "9");
    author.set_relationship(
        "employer",
        Relationship::to_one(ResourceIdentifier::new("companies", "3")),
    );

    let mut document = Document::from_resource(article);
    document.include(author);
    document.include(Resource::new("companies", "3"));

    document.validate().unwrap();
}

#[test]
fn cycle_island() {
    // `b` and `c` reference each other but nothing in the primary data
    // references either. The specification's literal wording ("identified by at
    // least one resource identifier object in the same document") accepts this;
    // the traversal correctly rejects it as the orphan it is.
    let mut b = Resource::new("things", "b");
    b.set_relationship(
        "peer",
        Relationship::to_one(ResourceIdentifier::new("things", "c")),
    );

    let mut c = Resource::new("things", "c");
    c.set_relationship(
        "peer",
        Relationship::to_one(ResourceIdentifier::new("things", "b")),
    );

    let mut document = Document::from_resource(Resource::new("articles", "1"));
    document.include(b);
    document.include(c);

    let errors = errors_of(&document);
    let orphans: Vec<_> = errors
        .iter()
        .filter(|e| matches!(e, JsonApiError::UnreferencedInclude { .. }))
        .collect();

    assert_eq!(orphans.len(), 2, "both island members must be reported");
}

#[test]
fn dangling_linkage_default() {
    // A sparse compound document: `comments:5` is referenced but not included.
    let mut article = Resource::new("articles", "1");
    article.set_relationship(
        "comments",
        Relationship::to_many([ResourceIdentifier::new("comments", "5")]),
    );

    Document::from_resource(article).validate().unwrap();
}

#[test]
fn dangling_linkage_required() {
    let mut article = Resource::new("articles", "1");
    article.set_relationship(
        "comments",
        Relationship::to_many([ResourceIdentifier::new("comments", "5")]),
    );

    let report = Document::from_resource(article)
        .validate_with(ValidationOptions::strict())
        .unwrap_err();

    let dangling = report
        .errors()
        .iter()
        .find(|e| matches!(e, JsonApiError::DanglingLinkage { .. }))
        .unwrap();

    assert_eq!(
        dangling.pointer().unwrap().as_str(),
        "/data/relationships/comments/data/0"
    );
}

#[test]
fn unknown_and_extension_members() {
    let document = Document::parse(r#"{"data":null,"bogus":1,"atomic:operations":[]}"#).unwrap();

    let errors = errors_of(&document);
    let unknown: Vec<_> = errors
        .iter()
        .filter_map(|e| match e {
            JsonApiError::UnknownMember { name, .. } => Some(name.as_str()),
            _ => None,
        })
        .collect();

    assert_eq!(unknown, ["bogus"]);
}

#[test]
fn report_collects_all() {
    // Three independent faults: data+errors, a duplicate, and an orphan.
    let mut document = Document::from_resources([
        Resource::new("articles", "1"),
        Resource::new("articles", "1"),
    ]);
    document.errors = Some(vec![ErrorObject::titled("Boom")]);
    document.include(Resource::new("people", "9"));

    let report = document.validate().unwrap_err();

    assert!(
        report.len() >= 3,
        "expected at least three faults, got: {report}"
    );
    assert!(
        report
            .errors()
            .iter()
            .any(|e| matches!(e, JsonApiError::MutuallyExclusive { first: "data", .. }))
    );
    assert!(
        report
            .errors()
            .iter()
            .any(|e| matches!(e, JsonApiError::DuplicateResource { .. }))
    );
    assert!(
        report
            .errors()
            .iter()
            .any(|e| matches!(e, JsonApiError::UnreferencedInclude { .. }))
    );
}

#[test]
fn report_into_document() {
    let report = Document::default().validate().unwrap_err();
    let document = report.into_document();

    assert!(document.is_error());
    let error = &document.errors.as_ref().unwrap()[0];
    assert_eq!(error.status.as_deref(), Some("400"));
    assert!(error.detail.is_some());
    // The document is now a valid JSON:API errors document in its own right.
    document.validate().unwrap();
}

#[test]
fn pointer_precision() {
    let mut resource = Resource::new("articles", "1");
    resource.set_relationship(
        "author",
        Relationship::to_many([ResourceIdentifier {
            resource_type: "people".to_owned(),
            id: None,
            lid: None,
            meta: None,
        }]),
    );

    let errors = errors_of(&Document::from_resource(resource));

    assert!(
        pointers(&errors).contains(&"/data/relationships/author/data/0".to_owned()),
        "got {:?}",
        pointers(&errors)
    );
}

#[test]
fn permissive_options() {
    let mut document = Document::from_resource(Resource::new("articles", "1"));
    document.include(Resource::new("people", "9"));

    // The orphan is a full-linkage fault, which `permissive` turns off.
    document
        .validate_with(ValidationOptions::permissive())
        .unwrap();
}

#[test]
fn parse_validated() {
    assert!(Document::parse_validated("{}").is_err());
    Document::parse_validated(r#"{"data":null}"#).unwrap();
}

#[test]
fn standalone_resource() {
    let mut resource = Resource::new("articles", "1");
    resource.lid = Some("local".to_owned());

    let report = resource.validate().unwrap_err();
    // Pointers are relative to the resource, not to a document.
    assert_eq!(report.errors()[0].pointer().unwrap().as_str(), "");
}

#[test]
fn at_members() {
    let document = Document::parse(
        r#"{"data":{"type":"t","id":"1","attributes":{"@context":{"bad+name":1},"ok":1},"meta":{"@type":"x"}},"@vocab":"v"}"#,
    )
    .unwrap();
    assert!(document.validate().is_ok());
}

#[test]
fn missing_id_allowed() {
    let document =
        Document::parse(r#"{"data":{"type":"t","attributes":{"a":1}},"included":[]}"#).unwrap();
    assert!(document.validate().is_err());
    let options = ValidationOptions {
        allow_missing_id: true,
        ..ValidationOptions::default()
    };
    assert!(document.validate_with(options).is_ok());

    // An included resource always needs an identity.
    let included = Document::parse(
        r#"{"data":{"type":"t","id":"1","relationships":{"r":{"data":{"type":"u","id":"1"}}}},"included":[{"type":"u"}]}"#,
    )
    .unwrap();
    assert!(included.validate_with(options).is_err());
}

#[test]
fn null_links_document() {
    let document =
        Document::parse(r#"{"data":[],"links":{"self":"/a","prev":null,"next":null}}"#).unwrap();
    assert!(document.validate().is_ok());
    assert!(document.links.next().unwrap().is_null());
}
