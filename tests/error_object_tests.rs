use jsonapi_kit::{
    Document, ErrorObject, ErrorSource, IdentifierError, JsonApiError, Pointer, Resource,
};

#[test]
fn full_round_trip() {
    let json = r#"{"id":"e-1","links":{"about":"http://example.com/errors/1"},"status":"422","code":"invalid","title":"Invalid Attribute","detail":"Title is required.","source":{"pointer":"/data/attributes/title"},"meta":{"retryable":false}}"#;
    let error: ErrorObject = serde_json::from_str(json).unwrap();

    assert_eq!(error.id.as_deref(), Some("e-1"));
    assert_eq!(error.pointer().unwrap().as_str(), "/data/attributes/title");
    assert_eq!(serde_json::to_string(&error).unwrap(), json);
}

#[test]
fn empty_serialization() {
    assert_eq!(serde_json::to_string(&ErrorObject::new()).unwrap(), "{}");
}

#[test]
fn source_forms() {
    assert_eq!(
        serde_json::to_string(&ErrorSource::pointer(Pointer::from("/data"))).unwrap(),
        r#"{"pointer":"/data"}"#
    );
    assert_eq!(
        serde_json::to_string(&ErrorSource::parameter("include")).unwrap(),
        r#"{"parameter":"include"}"#
    );
    assert_eq!(
        serde_json::to_string(&ErrorSource::header("Accept")).unwrap(),
        r#"{"header":"Accept"}"#
    );
}

#[test]
fn validation_failure_conversion() {
    let mut resource = Resource::new("articles", "1");
    resource.lid = Some("also-local".to_owned());
    let report = Document::from_resource(resource).validate().unwrap_err();

    let error = ErrorObject::from(&report.errors()[0]);

    assert_eq!(error.status.as_deref(), Some("400"));
    assert_eq!(error.title.as_deref(), Some("Invalid resource identifier"));
    assert_eq!(error.pointer().unwrap().as_str(), "/data");
    assert!(error.detail.unwrap().contains("`id` and `lid`"));
}

#[test]
fn query_failure_parameter() {
    let failure = JsonApiError::InvalidQuery {
        parameter: "include".to_owned(),
        message: "bad".to_owned(),
    };

    let error = ErrorObject::from(&failure);
    let source = error.source.unwrap();

    assert_eq!(source.parameter.as_deref(), Some("include"));
    assert!(source.pointer.is_none());
}

#[test]
fn pointerless_failure() {
    let failure = JsonApiError::Json {
        message: "eof".to_owned(),
        line: 1,
        column: 1,
    };

    assert!(ErrorObject::from(&failure).source.is_none());
}

#[test]
fn serialization_failure_status() {
    let failure = JsonApiError::Serialize {
        pointer: Pointer::from("/data/attributes/x"),
        message: "nope".to_owned(),
    };

    assert_eq!(ErrorObject::from(&failure).status.as_deref(), Some("500"));
}

#[test]
fn display() {
    let at_root = JsonApiError::MutuallyExclusive {
        pointer: Pointer::root(),
        first: "data",
        second: "errors",
    };
    let nested = JsonApiError::InvalidIdentifier {
        pointer: Pointer::from("/data/0"),
        reason: IdentifierError::NoId,
    };

    assert!(at_root.to_string().contains("the document root"));
    assert!(nested.to_string().contains("/data/0"));
}

#[test]
fn about_and_type_links() {
    let error: ErrorObject =
        serde_json::from_str(r#"{"links":{"about":"/errors/42","type":"/problems/out-of-stock"}}"#)
            .unwrap();
    assert_eq!(error.about().unwrap().href(), Some("/errors/42"));
    assert_eq!(
        error.type_link().unwrap().href(),
        Some("/problems/out-of-stock")
    );
    assert!(ErrorObject::new().about().is_none());
}
