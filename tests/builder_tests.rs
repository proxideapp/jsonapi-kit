use jsonapi_kit::{
    Document, ErrorObject, JsonApiError, JsonApiObject, Linkage, Resource, ResourceIdentifier,
    ValidationOptions,
};

#[test]
fn resource_builder() {
    let resource = Resource::builder("articles", "1")
        .attr("title", "Rust")
        .attr("views", 42)
        .to_one("author", ResourceIdentifier::new("people", "9"))
        .link("self", "http://example.com/articles/1")
        .meta("draft", true)
        .build()
        .unwrap();

    assert_eq!(
        resource.attributes.get_as::<String>("title").unwrap(),
        "Rust"
    );
    assert_eq!(resource.attributes.get_as::<u32>("views").unwrap(), 42);
    assert!(resource.relationship("author").is_some());
    assert_eq!(
        resource.links.self_link().unwrap().href().unwrap(),
        "http://example.com/articles/1"
    );
    assert_eq!(resource.meta.unwrap().get_as::<bool>("draft"), Some(true));
}

#[test]
fn relationship_data_methods() {
    let resource = Resource::builder("articles", "1")
        .to_one("author", ResourceIdentifier::new("people", "9"))
        .to_one_empty("editor")
        .to_many("comments", [])
        .build()
        .unwrap();

    assert!(matches!(
        resource.relationship("author").unwrap().data,
        Some(Linkage::ToOne(_))
    ));
    assert_eq!(
        resource.relationship("editor").unwrap().data,
        Some(Linkage::ToOneEmpty)
    );
    assert_eq!(
        resource.relationship("comments").unwrap().data,
        Some(Linkage::ToMany(Vec::new()))
    );

    // And the wire form keeps them apart.
    let json = serde_json::to_string(&resource).unwrap();
    assert!(json.contains(r#""editor":{"data":null}"#));
    assert!(json.contains(r#""comments":{"data":[]}"#));
}

#[test]
fn local_resource_builder() {
    let resource = Resource::local_builder("articles", "tmp-1")
        .build()
        .unwrap();

    assert_eq!(resource.lid.as_deref(), Some("tmp-1"));
    assert!(resource.id.is_none());
}

#[test]
fn build_vs_build_unchecked() {
    // An invalid resource type: `+` is not a legal member-name character.
    let invalid = || Resource::builder("bad+type", "1");

    assert!(invalid().build().is_err());
    assert_eq!(invalid().build_unchecked().resource_type, "bad+type");
}

#[test]
fn poisoned_builder() {
    // A map with non-string keys cannot become a JSON object.
    let bad = std::collections::HashMap::from([(vec![1u8, 2], "value")]);

    let report = Resource::builder("articles", "1")
        .attr("broken", bad)
        .build()
        .unwrap_err();

    let error = &report.errors()[0];
    assert!(matches!(error, JsonApiError::Serialize { .. }));
    assert_eq!(error.pointer().unwrap().as_str(), "/attributes/broken");
}

#[test]
fn compound_document_builder() {
    let author = Resource::builder("people", "9")
        .attr("name", "Dan")
        .build()
        .unwrap();
    let article = Resource::builder("articles", "1")
        .to_one("author", author.identifier())
        .build()
        .unwrap();

    let document = Document::builder()
        .jsonapi(JsonApiObject::v1_1())
        .resource(article)
        .include(author)
        .link("self", "http://example.com/articles")
        .meta("total", 1)
        .build()
        .unwrap();

    assert_eq!(document.primary_resources().len(), 1);
    assert_eq!(document.included_resources().len(), 1);
    assert_eq!(document.jsonapi.unwrap().version.as_deref(), Some("1.1"));
}

#[test]
fn unreferenced_include() {
    let report = Document::builder()
        .resource(Resource::new("articles", "1"))
        .include(Resource::new("people", "9"))
        .build()
        .unwrap_err();

    assert!(
        report
            .errors()
            .iter()
            .any(|e| matches!(e, JsonApiError::UnreferencedInclude { .. }))
    );
}

#[test]
fn validation_options_override() {
    Document::builder()
        .resource(Resource::new("articles", "1"))
        .include(Resource::new("people", "9"))
        .validation(ValidationOptions::permissive())
        .build()
        .unwrap();
}

#[test]
fn null_data_document() {
    let document = Document::builder().no_data().build().unwrap();

    assert_eq!(document.to_json().unwrap(), r#"{"data":null}"#);
}

#[test]
fn identifier_document() {
    let document = Document::builder()
        .identifiers([
            ResourceIdentifier::new("comments", "5"),
            ResourceIdentifier::new("comments", "12"),
        ])
        .build()
        .unwrap();

    assert!(document.data.as_ref().unwrap().is_identifier_shaped());
    assert_eq!(
        document.to_json().unwrap(),
        r#"{"data":[{"type":"comments","id":"5"},{"type":"comments","id":"12"}]}"#
    );
}

#[test]
fn error_document() {
    let error = ErrorObject::builder()
        .status("422")
        .code("invalid-title")
        .title("Invalid Attribute")
        .detail("Title must contain at least one character.")
        .pointer("/data/attributes/title")
        .build();

    let document = Document::builder().error(error).build().unwrap();

    assert!(document.is_error());
    assert_eq!(
        document.to_json().unwrap(),
        r#"{"errors":[{"status":"422","code":"invalid-title","title":"Invalid Attribute","detail":"Title must contain at least one character.","source":{"pointer":"/data/attributes/title"}}]}"#
    );
}

#[test]
fn error_sources() {
    let error = ErrorObject::builder()
        .parameter("include")
        .header("Accept")
        .build();

    let source = error.source.unwrap();
    assert_eq!(source.parameter.as_deref(), Some("include"));
    assert_eq!(source.header.as_deref(), Some("Accept"));
}

#[test]
fn extension_members() {
    let document = Document::builder()
        .no_data()
        .extension(
            "atomic:operations",
            serde_json::json!([{"op": "remove", "ref": {"type": "articles", "id": "1"}}]),
        )
        .build()
        .unwrap();

    assert!(document.unknown.contains_key("atomic:operations"));
    document.validate().unwrap();
}
