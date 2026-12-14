use jsonapi_kit::atomic::{
    ATOMIC_EXT_URI, Operation, OperationCode, OperationRef, OperationResult,
};
use jsonapi_kit::{Document, JsonApiError, JsonApiObject, Resource, ResourceIdentifier};

const REQUEST: &str = r#"{"atomic:operations":[{"op":"add","data":{"type":"authors","lid":"a1","attributes":{"name":"Dan"}}},{"op":"update","ref":{"type":"articles","id":"1","relationship":"author"},"data":{"type":"authors","lid":"a1"}},{"op":"remove","ref":{"type":"comments","id":"5"}},{"op":"add","href":"/articles/1/relationships/tags","data":[{"type":"tags","id":"2"}]}]}"#;

/// Parsed JSON, so that a comparison does not depend on member order: the
/// members of `Document::unknown` are only ordered with `preserve-order`.
fn value(json: &str) -> serde_json::Value {
    serde_json::from_str(json).unwrap()
}

#[test]
fn request_parsing() {
    let document = Document::parse(REQUEST).unwrap();
    let operations = document.atomic_operations().unwrap().unwrap();
    assert_eq!(operations.len(), 4);

    assert_eq!(operations[0].op, OperationCode::Add);
    let created = &operations[0].data.as_ref().unwrap().resources()[0];
    assert_eq!(created.lid.as_deref(), Some("a1"));

    let target = operations[1].target.as_ref().unwrap();
    assert_eq!(target.relationship.as_deref(), Some("author"));
    assert_eq!(operations[2].op, OperationCode::Remove);
    assert_eq!(
        operations[3].href.as_deref(),
        Some("/articles/1/relationships/tags")
    );

    assert!(document.validate().is_ok());
    assert!(document.atomic_results().is_none());
}

#[test]
fn request_round_trip() {
    let document = Document::parse(REQUEST).unwrap();
    assert_eq!(value(&document.to_json().unwrap()), value(REQUEST));

    let operations = document.atomic_operations().unwrap().unwrap();
    let rebuilt = Document::from_atomic_operations(&operations).unwrap();
    assert_eq!(value(&rebuilt.to_json().unwrap()), value(REQUEST));
}

#[test]
fn constructors() {
    let article = OperationRef::new("articles", "1");
    let operations = [
        Operation::add(Resource::local("authors", "a1")),
        Operation::update(Resource::new("articles", "1")),
        Operation::remove(article.clone()),
        Operation::add_to_relationship(
            article.clone().with_relationship("tags"),
            [ResourceIdentifier::new("tags", "2")],
        ),
        Operation::update_to_one(article.clone().with_relationship("author"), None),
        Operation::update_to_many(article.clone().with_relationship("tags"), []),
        Operation::remove_from_relationship(
            OperationRef::local("articles", "x").with_relationship("tags"),
            [ResourceIdentifier::new("tags", "2")],
        ),
    ];
    let mut document = Document::from_atomic_operations(&operations).unwrap();
    document.jsonapi = Some(JsonApiObject::v1_1().with_ext(ATOMIC_EXT_URI));
    assert!(document.validate().is_ok());

    let json = document.to_json().unwrap();
    assert_eq!(
        value(&json)["atomic:operations"][4],
        value(
            r#"{"op":"update","ref":{"type":"articles","id":"1","relationship":"author"},"data":null}"#
        )
    );
    assert_eq!(
        Document::parse(&json)
            .unwrap()
            .atomic_operations()
            .unwrap()
            .unwrap(),
        operations
    );
}

#[test]
fn results() {
    let results = [
        OperationResult::resource(Resource::new("authors", "9")),
        OperationResult::empty(),
    ];
    let document = Document::from_atomic_results(&results).unwrap();
    assert_eq!(
        value(&document.to_json().unwrap()),
        value(r#"{"atomic:results":[{"data":{"type":"authors","id":"9"}},{}]}"#)
    );
    assert_eq!(document.atomic_results().unwrap().unwrap(), results);
    assert!(document.validate().is_ok());
}

#[test]
fn ref_with_href() {
    let json =
        r#"{"atomic:operations":[{"op":"remove","ref":{"type":"t","id":"1"},"href":"/t/1"}]}"#;
    let report = Document::parse(json).unwrap().validate().unwrap_err();
    assert!(matches!(
        report.errors(),
        [JsonApiError::MutuallyExclusive { pointer, first: "ref", second: "href" }]
            if pointer.as_str() == "/atomic:operations/0"
    ));
}

#[test]
fn operation_rules() {
    let json = r#"{"atomic:operations":[
        {"op":"remove"},
        {"op":"add"},
        {"op":"update","ref":{"type":"t","id":"1","lid":"x"},"data":null},
        {"op":"update","ref":{"type":"t","relationship":"r"},"data":null},
        {"op":"update","ref":{"type":"","id":"1"},"data":null}
    ]}"#;
    let report = Document::parse(json).unwrap().validate().unwrap_err();
    let at: Vec<_> = report
        .errors()
        .iter()
        .map(|error| error.pointer().unwrap().as_str())
        .collect();
    assert_eq!(
        at,
        [
            "/atomic:operations/0",
            "/atomic:operations/1",
            "/atomic:operations/2/ref",
            "/atomic:operations/3/ref",
            "/atomic:operations/4/ref",
        ]
    );
}

#[test]
fn malformed_members() {
    let not_array = Document::parse(r#"{"atomic:operations":{}}"#).unwrap();
    assert!(matches!(
        not_array.atomic_operations().unwrap(),
        Err(JsonApiError::UnexpectedType {
            expected: "array",
            found: "object",
            ..
        })
    ));
    assert_eq!(not_array.validate().unwrap_err().len(), 1);

    let bad_op =
        Document::parse(r#"{"atomic:operations":[{"op":"add","data":null},{"op":"destroy"}]}"#)
            .unwrap();
    let error = bad_op.atomic_operations().unwrap().unwrap_err();
    assert_eq!(error.pointer().unwrap().as_str(), "/atomic:operations/1");

    let bad_result = Document::parse(r#"{"atomic:results":[{"data":7}]}"#).unwrap();
    assert!(bad_result.atomic_results().unwrap().is_err());
    assert_eq!(bad_result.validate().unwrap_err().len(), 1);
}

#[test]
fn lossless_validation() {
    use jsonapi_kit::lossless;

    assert!(
        lossless::Document::parse(REQUEST)
            .unwrap()
            .validate()
            .is_ok()
    );

    let json = r#"{"atomic:operations":[{"op":"remove"}],"atomic:results":7}"#;
    let found = lossless::Document::parse(json).unwrap().diagnostics();
    let at: Vec<_> = found
        .iter()
        .map(|error| error.pointer().unwrap().as_str())
        .collect();
    assert_eq!(at, ["/atomic:operations/0", "/atomic:results"]);
}
