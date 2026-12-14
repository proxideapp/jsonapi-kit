use jsonapi_kit::lossless::Document;
use jsonapi_kit::{IdentifierError, JsonApiError, ValidationOptions};

fn diagnostics(json: &str) -> Vec<JsonApiError> {
    Document::parse(json).unwrap().diagnostics()
}

/// The pointers of the diagnostics, in the order they were reported.
fn pointers(json: &str) -> Vec<String> {
    diagnostics(json)
        .iter()
        .map(|error| error.pointer().unwrap().as_str().to_owned())
        .collect()
}

#[test]
fn valid_compound_document() {
    let json = r#"{
      "jsonapi": {"version": "1.1", "ext": ["https://jsonapi.org/ext/atomic"]},
      "links": {"self": "/articles", "next": null, "about": {"href": "/a", "hreflang": ["en"]}},
      "data": [{"type": "articles", "id": "1",
                "relationships": {"author": {"data": {"type": "people", "id": "9"}}}}],
      "included": [{"type": "people", "id": "9", "links": {"self": "/people/9"}}],
      "meta": {"count": 1}
    }"#;
    assert_eq!(diagnostics(json), []);
    assert!(Document::parse(json).unwrap().validate().is_ok());
}

#[test]
fn non_object_root() {
    for json in ["null", "[]", "7", r#""x""#] {
        let found = diagnostics(json);
        assert_eq!(found.len(), 1, "{json}");
        assert!(matches!(
            &found[0],
            JsonApiError::UnexpectedType { pointer, expected: "object", .. } if pointer.is_root()
        ));
    }
}

#[test]
fn top_level_rules() {
    assert!(matches!(
        diagnostics("{}")[..],
        [JsonApiError::MissingOneOf { .. }]
    ));
    assert!(matches!(
        diagnostics(r#"{"data":null,"errors":[]}"#)[..],
        [JsonApiError::MutuallyExclusive {
            first: "data",
            second: "errors",
            ..
        }]
    ));
    assert!(matches!(
        diagnostics(r#"{"meta":{},"included":[]}"#)[..],
        [JsonApiError::MissingMember { member: "data", .. }]
    ));
}

#[test]
fn unknown_and_extension_members() {
    let json = r#"{"data":null,"mystery":1,"atomic:results":[],"@context":{"bad+name":1}}"#;
    let found = diagnostics(json);
    assert_eq!(found.len(), 1);
    assert!(matches!(&found[0], JsonApiError::UnknownMember { name, .. } if name == "mystery"));

    let options = ValidationOptions {
        unknown_members: false,
        ..ValidationOptions::default()
    };
    assert!(
        Document::parse(json)
            .unwrap()
            .validate_with(options)
            .is_ok()
    );
}

#[test]
fn data_shape() {
    assert_eq!(pointers(r#"{"data":42}"#), ["/data"]);
    assert_eq!(pointers(r#"{"data":"x"}"#), ["/data"]);
    assert_eq!(
        pointers(r#"{"data":[{"type":"t","id":"1"},3,null]}"#),
        ["/data/1", "/data/2"]
    );
}

#[test]
fn included_shape() {
    assert_eq!(pointers(r#"{"data":null,"included":{}}"#), ["/included"]);
    assert_eq!(
        pointers(r#"{"data":null,"included":[true]}"#),
        ["/included/0"]
    );
}

#[test]
fn missing_type() {
    let found = diagnostics(r#"{"data":{"id":"1"}}"#);
    assert!(matches!(
        &found[..],
        [JsonApiError::MissingMember { pointer, member: "type" }] if pointer.as_str() == "/data"
    ));
    assert!(matches!(
        diagnostics(r#"{"data":{"type":"","id":"1"}}"#)[..],
        [JsonApiError::MissingMember { member: "type", .. }]
    ));
}

#[test]
fn identity_types() {
    assert_eq!(pointers(r#"{"data":{"type":7,"id":"1"}}"#), ["/data/type"]);
    assert_eq!(pointers(r#"{"data":{"type":"t","id":1}}"#), ["/data/id"]);
    assert_eq!(pointers(r#"{"data":{"type":"t","lid":[]}}"#), ["/data/lid"]);
}

#[test]
fn id_rules() {
    assert!(matches!(
        diagnostics(r#"{"data":{"type":"t"}}"#)[..],
        [JsonApiError::InvalidIdentifier {
            reason: IdentifierError::NoId,
            ..
        }]
    ));
    assert!(matches!(
        diagnostics(r#"{"data":{"type":"t","id":"1","lid":"a"}}"#)[..],
        [JsonApiError::InvalidIdentifier {
            reason: IdentifierError::BothIds,
            ..
        }]
    ));
}

#[test]
fn missing_id_allowed() {
    let options = ValidationOptions {
        allow_missing_id: true,
        ..ValidationOptions::default()
    };
    let created = Document::parse(r#"{"data":{"type":"t","attributes":{"a":1}}}"#).unwrap();
    assert!(created.validate().is_err());
    assert!(created.validate_with(options).is_ok());

    // Only a primary resource may leave the id out.
    let linked =
        Document::parse(r#"{"data":{"type":"t","relationships":{"r":{"data":{"type":"u"}}}}}"#)
            .unwrap();
    let report = linked.validate_with(options).unwrap_err();
    assert_eq!(report.len(), 1);
    assert_eq!(
        report.first().unwrap().pointer().unwrap().as_str(),
        "/data/relationships/r/data"
    );
}

#[test]
fn resource_member_shapes() {
    let json = r#"{"data":{"type":"t","id":"1","attributes":[],"relationships":"x","links":3,"meta":null}}"#;
    assert_eq!(
        pointers(json),
        [
            "/data/attributes",
            "/data/relationships",
            "/data/links",
            "/data/meta"
        ]
    );
}

#[test]
fn relationship_shapes() {
    let json = r#"{"data":{"type":"t","id":"1","relationships":{
        "a":7, "b":{}, "c":{"data":"x"}, "d":{"data":[{"type":"u","id":"1"},5]},
        "e":{"data":{"id":"1"}}, "f":{"meta":{}}, "g":{"ext:info":1}
    }}}"#;
    assert_eq!(
        pointers(json),
        [
            "/data/relationships/a",
            "/data/relationships/b",
            "/data/relationships/c/data",
            "/data/relationships/d/data/1",
            "/data/relationships/e/data",
        ]
    );
}

#[test]
fn reserved_names() {
    let json = r#"{"data":{"type":"t","id":"1","attributes":{"id":1,"title":2},"relationships":{"type":{"meta":{}},"title":{"meta":{}}}}}"#;
    assert_eq!(
        pointers(json),
        [
            "/data/attributes/id",
            "/data/relationships/type",
            "/data/relationships/title"
        ]
    );

    let options = ValidationOptions {
        reserved_names: false,
        ..ValidationOptions::default()
    };
    assert!(
        Document::parse(json)
            .unwrap()
            .validate_with(options)
            .is_ok()
    );
}

#[test]
fn member_names() {
    let json = r#"{"data":{"type":"bad+type","id":"1","attributes":{"ok":{"in/side":[{"-edge":1}]}}},"meta":{"fine_name":1}}"#;
    let found = diagnostics(json);
    let mut at: Vec<_> = found
        .iter()
        .map(|error| error.pointer().unwrap().as_str())
        .collect();
    at.sort_unstable();
    assert_eq!(
        at,
        [
            "/data/attributes/ok/in~1side",
            "/data/attributes/ok/in~1side/0/-edge",
            "/data/type"
        ]
    );
    assert!(
        found
            .iter()
            .all(|error| matches!(error, JsonApiError::InvalidMemberName { .. }))
    );

    let options = ValidationOptions {
        member_names: false,
        ..ValidationOptions::default()
    };
    assert!(
        Document::parse(json)
            .unwrap()
            .validate_with(options)
            .is_ok()
    );
}

#[test]
fn at_members() {
    let json = r#"{"data":{"type":"t","id":"1","@id":"x","attributes":{"@context":{"bad+":1},"a":1},"relationships":{"@note":7}},"@vocab":"v"}"#;
    assert_eq!(diagnostics(json), []);
}

#[test]
fn duplicate_members() {
    let json = r#"{"data":{"type":"t","id":"1","id":"2","attributes":{"a":1,"a":2}}}"#;
    let found = diagnostics(json);
    assert_eq!(found.len(), 2);
    assert!(matches!(
        &found[0],
        JsonApiError::DuplicateMember { pointer, name } if name == "id" && pointer.as_str() == "/data/id"
    ));
    assert_eq!(found[1].pointer().unwrap().as_str(), "/data/attributes/a");

    // Reported whatever the options say.
    let document = Document::parse(json).unwrap();
    assert_eq!(
        document
            .diagnostics_with(ValidationOptions::permissive())
            .len(),
        2
    );
}

#[test]
fn link_shapes() {
    let json = r#"{"data":null,"links":{
        "a":"/ok", "b":null, "c":{"href":"/ok","title":"t","meta":{}},
        "d":7, "e":{}, "f":{"href":1}, "g":{"href":"/x","rel":2,"hreflang":[1],"describedby":false,"meta":[]}
    }}"#;
    assert_eq!(
        pointers(json),
        [
            "/links/d",
            "/links/e",
            "/links/f/href",
            "/links/g/rel",
            "/links/g/describedby",
            "/links/g/hreflang/0",
            "/links/g/meta",
        ]
    );
}

#[test]
fn error_object_shapes() {
    let json = r#"{"errors":[{"status":422,"title":"t","source":{"pointer":1,"parameter":"p"},"links":{"about":5}},"x",{"source":[]}]}"#;
    assert_eq!(
        pointers(json),
        [
            "/errors/0/status",
            "/errors/0/links/about",
            "/errors/0/source/pointer",
            "/errors/1",
            "/errors/2/source",
        ]
    );
    assert_eq!(pointers(r#"{"errors":{}}"#), ["/errors"]);
}

#[test]
fn jsonapi_object_shapes() {
    let json = r#"{"meta":{},"jsonapi":{"version":1.1,"ext":"x","profile":["ok",2],"meta":7}}"#;
    assert_eq!(
        pointers(json),
        [
            "/jsonapi/version",
            "/jsonapi/meta",
            "/jsonapi/ext",
            "/jsonapi/profile/1"
        ]
    );
    assert_eq!(pointers(r#"{"meta":{},"jsonapi":[]}"#), ["/jsonapi"]);
}

#[test]
fn duplicate_resources() {
    let json = r#"{"data":[{"type":"t","id":"1"},{"type":"t","id":"1"}]}"#;
    assert!(matches!(
        &diagnostics(json)[..],
        [JsonApiError::DuplicateResource { pointer, .. }] if pointer.as_str() == "/data/1"
    ));
}

#[test]
fn full_linkage() {
    let json = r#"{"data":{"type":"a","id":"1","relationships":{"r":{"data":{"type":"b","id":"1"}}}},
      "included":[
        {"type":"b","id":"1","relationships":{"r":{"data":[{"type":"c","id":"1"}]}}},
        {"type":"c","id":"1"},
        {"type":"d","id":"1","relationships":{"r":{"data":{"type":"e","id":"1"}}}},
        {"type":"e","id":"1","relationships":{"r":{"data":{"type":"d","id":"1"}}}}
      ]}"#;
    let found = diagnostics(json);
    assert_eq!(found.len(), 2);
    assert!(
        found
            .iter()
            .all(|error| matches!(error, JsonApiError::UnreferencedInclude { .. }))
    );
    assert_eq!(pointers(json), ["/included/2", "/included/3"]);

    let options = ValidationOptions {
        full_linkage: false,
        ..ValidationOptions::default()
    };
    assert!(
        Document::parse(json)
            .unwrap()
            .validate_with(options)
            .is_ok()
    );
}

#[test]
fn dangling_linkage() {
    let json = r#"{"data":{"type":"a","id":"1","relationships":{"r":{"data":[{"type":"b","id":"1"},{"type":"b","id":"2"}]}}},"included":[{"type":"b","id":"1"}]}"#;
    assert_eq!(diagnostics(json), []);

    let strict = Document::parse(json)
        .unwrap()
        .diagnostics_with(ValidationOptions::strict());
    assert!(matches!(
        &strict[..],
        [JsonApiError::DanglingLinkage { pointer, id, .. }]
            if pointer.as_str() == "/data/relationships/r/data/1" && id == "2"
    ));
}

#[test]
fn agreement_with_typed_validator() {
    // Documents the typed model can hold get the same verdict from both.
    let cases = [
        r#"{"data":null}"#,
        r#"{}"#,
        r#"{"data":null,"errors":[]}"#,
        r#"{"data":{"type":"t","id":"1","attributes":{"type":1}}}"#,
        r#"{"data":{"type":"t","id":"1","relationships":{"r":{}}}}"#,
        r#"{"data":[],"included":[{"type":"t","id":"1"}]}"#,
        r#"{"data":{"type":"t"},"mystery":true}"#,
        r#"{"data":{"type":"t","id":"1","attributes":{"bad name ":1}}}"#,
    ];
    for json in cases {
        let typed = jsonapi_kit::Document::parse(json).unwrap().validate();
        let lossless = Document::parse(json).unwrap().validate();
        let count = |result: Result<(), jsonapi_kit::ValidationReport>| {
            result.err().map_or(0, |report| report.len())
        };
        assert_eq!(count(typed), count(lossless), "{json}");
    }
}

#[test]
fn report_into_document() {
    let report = Document::parse(r#"{"data":{"id":"1"}}"#)
        .unwrap()
        .validate()
        .unwrap_err();
    let response = report.into_document();
    let error = &response.errors.as_ref().unwrap()[0];
    assert_eq!(error.pointer().unwrap().as_str(), "/data");
}
