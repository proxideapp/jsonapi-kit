use jsonapi_kit::{Document, Relationship, Resource, ResourceIdentifier};

/// An article linking to one author and two comments, with the author and one
/// comment included.
fn sparse_document() -> Document {
    let mut article = Resource::new("articles", "1");
    article.set_relationship(
        "author",
        Relationship::to_one(ResourceIdentifier::new("people", "9")),
    );
    article.set_relationship(
        "comments",
        Relationship::to_many([
            ResourceIdentifier::new("comments", "5"),
            ResourceIdentifier::new("comments", "12"),
        ]),
    );

    let mut author = Resource::new("people", "9");
    author.set_attribute("name", "Dan").unwrap();

    let mut comment = Resource::new("comments", "5");
    comment.set_attribute("body", "First!").unwrap();

    let mut document = Document::from_resource(article);
    document.include(author);
    document.include(comment);
    document
}

#[test]
fn to_one_resolution() {
    let document = sparse_document();
    let index = document.index();
    let article = &document.primary_resources()[0];

    let author = index.related_one(article, "author").unwrap();
    assert_eq!(author.attributes.get_as::<String>("name").unwrap(), "Dan");
}

#[test]
fn to_many_order_and_absentees() {
    let document = sparse_document();
    let index = document.index();
    let article = &document.primary_resources()[0];

    let comments = index.related_by_name(article, "comments").unwrap();

    // `comments:12` is referenced but not included, so it is skipped.
    assert_eq!(comments.len(), 1);
    assert_eq!(comments[0].id.as_deref(), Some("5"));
}

#[test]
fn try_related_dangling() {
    let document = sparse_document();
    let index = document.index();
    let article = &document.primary_resources()[0];

    let result = index.try_related(article.relationship("comments").unwrap());

    assert!(matches!(
        result.unwrap_err(),
        jsonapi_kit::JsonApiError::DanglingLinkage { id, .. } if id == "12"
    ));
    // The fully-resolvable one still succeeds.
    index
        .try_related(article.relationship("author").unwrap())
        .unwrap();
}

#[test]
fn primary_data_indexing() {
    let document = sparse_document();
    let index = document.index();

    assert!(index.get("articles", "1").is_some());
    assert_eq!(index.len(), 3);
    assert!(!index.is_empty());
}

#[test]
fn self_reference() {
    let mut article = Resource::new("articles", "1");
    article.set_relationship(
        "canonical",
        Relationship::to_one(ResourceIdentifier::new("articles", "1")),
    );

    let document = Document::from_resource(article);
    let index = document.index();
    let primary = &document.primary_resources()[0];

    assert_eq!(
        index
            .related_one(primary, "canonical")
            .unwrap()
            .id
            .as_deref(),
        Some("1")
    );
}

#[test]
fn id_lid_separation() {
    let mut server = Resource::new("people", "1");
    server.set_attribute("kind", "server").unwrap();
    let mut local = Resource::local("people", "1");
    local.set_attribute("kind", "local").unwrap();

    let mut document = Document::from_resources([server, local]);
    document.included = None;

    let index = document.index();

    assert_eq!(
        index
            .get("people", "1")
            .unwrap()
            .attributes
            .get_as::<String>("kind")
            .unwrap(),
        "server"
    );
    assert_eq!(
        index
            .get_local("people", "1")
            .unwrap()
            .attributes
            .get_as::<String>("kind")
            .unwrap(),
        "local"
    );
    assert_eq!(index.len(), 2);
}

#[test]
fn resolve_by_id_kind() {
    let document = Document::from_resources([Resource::local("people", "tmp")]);
    let index = document.index();

    assert!(
        index
            .resolve(&ResourceIdentifier::local("people", "tmp"))
            .is_some()
    );
    // The same string as a server id must not resolve.
    assert!(
        index
            .resolve(&ResourceIdentifier::new("people", "tmp"))
            .is_none()
    );
}

#[test]
fn missing_relationship_name() {
    let document = sparse_document();
    let index = document.index();
    let article = &document.primary_resources()[0];

    assert!(index.related_by_name(article, "nonexistent").is_none());
}

#[test]
fn empty_relationship() {
    let mut article = Resource::new("articles", "1");
    article.set_relationship("editor", Relationship::to_one_empty());

    let document = Document::from_resource(article);
    let index = document.index();
    let primary = &document.primary_resources()[0];

    assert_eq!(index.related_by_name(primary, "editor").unwrap().len(), 0);
    assert!(index.related_one(primary, "editor").is_none());
}
