use jsonapi_kit::lossless::{Document, LinkageRef, Value};
use jsonapi_kit::{IdKind, Pointer, ResourceKey};

const COMPOUND: &str = r#"{
  "links": {"self": "http://example.com/articles"},
  "data": [{
    "type": "articles",
    "id": "1",
    "attributes": {"title": "JSON:API paints my bikeshed!", "body": null},
    "relationships": {
      "author": {
        "links": {"related": "http://example.com/articles/1/author"},
        "data": {"type": "people", "id": "9"}
      },
      "comments": {
        "data": [{"type": "comments", "id": "5"}, {"type": "comments", "id": "12"}]
      },
      "editor": {"data": null},
      "reviewers": {"links": {"related": "/r"}}
    }
  }],
  "included": [
    {"type": "people", "id": "9", "attributes": {"firstName": "Dan"}},
    {"type": "comments", "id": "5", "attributes": {"body": "First!"},
     "relationships": {"author": {"data": {"type": "people", "id": "2"}}}}
  ]
}"#;

/// The text without the white space between its tokens, made without the
/// crate's own reader so that it is an independent check.
fn compact(json: &str) -> String {
    let mut out = String::new();
    let mut in_string = false;
    let mut escaped = false;
    for character in json.chars() {
        if in_string {
            out.push(character);
            match character {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_string = false,
                _ => {}
            }
        } else if !character.is_ascii_whitespace() {
            in_string = character == '"';
            out.push(character);
        }
    }
    out
}

#[test]
fn round_trip() {
    let document = Document::parse(COMPOUND).unwrap();
    assert_eq!(document.to_json(), compact(COMPOUND));
}

#[test]
fn unknown_members_round_trip() {
    let json = r#"{"zzz":1,"data":{"x-vendor":{"b":1,"a":2},"type":"t","id":"1","relationships":{"r":{"extra":[],"data":{"id":"2","type":"u","note":"n"}}}},"aaa":2}"#;
    let document = Document::parse(json).unwrap();
    assert_eq!(document.to_json(), json);
}

#[test]
fn any_json_parses() {
    for json in [
        "null",
        "42",
        r#""text""#,
        "[]",
        "[1,[2]]",
        "{}",
        r#"{"data":7}"#,
    ] {
        let document = Document::parse(json).unwrap();
        assert_eq!(document.to_json(), json);
        assert!(document.primary().is_empty());
        assert!(document.index().is_empty());
    }
}

#[test]
fn invalid_json() {
    let error = Document::parse("{\"data\":").unwrap_err();
    assert!(matches!(
        error,
        jsonapi_kit::JsonApiError::Json { line: 1, .. }
    ));
    assert!(Document::parse_slice(&[0xff, 0xfe]).is_err());
}

#[test]
fn pretty_output() {
    let document = Document::parse(r#"{"data":null}"#).unwrap();
    assert_eq!(document.to_json_pretty(), "{\n  \"data\": null\n}");
}

#[test]
fn resource_views() {
    let document = Document::parse(COMPOUND).unwrap();
    let primary = document.primary();
    assert_eq!(primary.len(), 1);

    let article = &primary[0];
    assert_eq!(article.pointer().as_str(), "/data/0");
    assert_eq!(article.resource_type(), Some("articles"));
    assert_eq!(article.id(), Some("1"));
    assert_eq!(article.lid(), None);
    assert_eq!(
        article.key(),
        Some(ResourceKey {
            resource_type: "articles",
            kind: IdKind::Id,
            id: "1"
        })
    );
    assert_eq!(
        article.attributes().unwrap().keys().collect::<Vec<_>>(),
        ["title", "body"]
    );
    assert_eq!(article.attribute("body"), Some(&Value::Null));
    assert_eq!(article.attribute("missing"), None);

    let included: Vec<_> = document.included().iter().map(|r| r.id()).collect();
    assert_eq!(included, [Some("9"), Some("5")]);
    assert_eq!(document.resources().len(), 3);
}

#[test]
fn single_primary_resource() {
    let document = Document::parse(r#"{"data":{"type":"t","lid":"local"}}"#).unwrap();
    let primary = document.primary();
    assert_eq!(primary[0].pointer().as_str(), "/data");
    assert_eq!(primary[0].key().unwrap().kind, IdKind::Lid);
    assert!(document.index().get_local("t", "local").is_some());
    assert!(document.index().get("t", "local").is_none());
}

#[test]
fn key_needs_one_id() {
    let document = Document::parse(
        r#"{"data":[{"type":"t"},{"type":"t","id":"1","lid":"a"},{"type":"t","id":1},{"id":"1"}]}"#,
    )
    .unwrap();
    assert!(document.primary().iter().all(|r| r.key().is_none()));
}

#[test]
fn linkage_states() {
    let document = Document::parse(COMPOUND).unwrap();
    let article = &document.primary()[0];
    let names: Vec<_> = article.relationships().iter().map(|r| r.name()).collect();
    assert_eq!(names, ["author", "comments", "editor", "reviewers"]);

    assert!(matches!(
        article.relationship("author").unwrap().linkage(),
        LinkageRef::ToOne(_)
    ));
    let comments = article.relationship("comments").unwrap();
    assert_eq!(comments.identifiers().len(), 2);
    assert_eq!(
        comments.identifiers()[1].pointer().as_str(),
        "/data/0/relationships/comments/data/1"
    );
    assert_eq!(
        article.relationship("editor").unwrap().linkage(),
        LinkageRef::Null
    );
    assert_eq!(
        article.relationship("reviewers").unwrap().linkage(),
        LinkageRef::Absent
    );
    assert!(article.relationship("reviewers").unwrap().links().is_some());
    assert!(article.relationship("nobody").is_none());
}

#[test]
fn malformed_linkage() {
    let document = Document::parse(
        r#"{"data":{"type":"t","id":"1","relationships":{"a":{"data":"nope"},"b":"nope","c":{"data":[1,{"type":"u","id":"2"}]}}}}"#,
    )
    .unwrap();
    let resource = &document.primary()[0];
    assert!(matches!(
        resource.relationship("a").unwrap().linkage(),
        LinkageRef::Malformed(_)
    ));
    assert!(resource.relationship("b").is_none());
    let c = resource.relationship("c").unwrap().identifiers();
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].pointer().as_str(), "/data/relationships/c/data/1");
}

#[test]
fn relationship_resolution() {
    let document = Document::parse(COMPOUND).unwrap();
    let index = document.index();
    let article = &document.primary()[0];

    let author = index.related_by_name(article, "author").unwrap();
    assert_eq!(author.len(), 1);
    let person = author[0].resource.as_ref().unwrap();
    assert_eq!(person.pointer().as_str(), "/included/0");
    assert_eq!(
        person.attribute("firstName").and_then(Value::as_str),
        Some("Dan")
    );

    // Dangling identifiers stay in the result, in linkage order.
    let comments = index.related_by_name(article, "comments").unwrap();
    assert_eq!(comments.len(), 2);
    assert!(comments[0].resource.is_some());
    assert!(comments[1].resource.is_none());
    assert_eq!(comments[1].identifier.id(), Some("12"));

    assert_eq!(index.related_by_name(article, "editor").unwrap(), []);
    assert!(index.related_by_name(article, "nobody").is_none());
    assert_eq!(index.len(), 3);
}

#[test]
fn referrers() {
    let document = Document::parse(COMPOUND).unwrap();
    let index = document.index();
    let key = ResourceKey {
        resource_type: "people",
        kind: IdKind::Id,
        id: "9",
    };
    let referrers = index.referrers(key);
    assert_eq!(referrers.len(), 1);
    assert_eq!(
        referrers[0].pointer().as_str(),
        "/data/0/relationships/author"
    );
}

#[test]
fn first_duplicate_is_indexed() {
    let document = Document::parse(
        r#"{"data":[{"type":"t","id":"1","attributes":{"n":1}},{"type":"t","id":"1","attributes":{"n":2}}]}"#,
    )
    .unwrap();
    let index = document.index();
    assert_eq!(index.get("t", "1").unwrap().pointer().as_str(), "/data/0");
    assert_eq!(index.len(), 1);
}

#[test]
fn pointer_access() {
    let mut document = Document::parse(COMPOUND).unwrap();
    let at = Pointer::from("/included/0/attributes/firstName");
    assert_eq!(document.get(&at).and_then(Value::as_str), Some("Dan"));
    *document.get_mut(&at).unwrap() = Value::from("Yehuda");
    assert_eq!(document.get(&at).and_then(Value::as_str), Some("Yehuda"));

    let resource = document.resource_at(&Pointer::from("/included/1")).unwrap();
    assert_eq!(resource.id(), Some("5"));
    assert!(
        document
            .resource_at(&Pointer::from("/links/self"))
            .is_none()
    );
}

#[test]
fn errors_view() {
    let document = Document::parse(r#"{"errors":[{"status":"422","title":"Invalid"},7]}"#).unwrap();
    let errors = document.errors();
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].get("status").and_then(Value::as_str), Some("422"));
}

#[test]
fn typed_conversion() {
    let lossless = Document::parse(COMPOUND).unwrap();
    let typed = lossless.to_typed().unwrap();
    assert_eq!(typed.primary_resources()[0].resource_type, "articles");
    assert_eq!(typed.included_resources().len(), 2);

    let back = Document::from_typed(&typed).unwrap();
    assert_eq!(back.resources().len(), 3);

    // The typed model refuses what the lossless one accepts.
    let broken = Document::parse(r#"{"data":{"id":"1"}}"#).unwrap();
    assert!(broken.to_typed().is_err());
}

#[test]
fn number_text() {
    // Numbers are written back as they were read, digit for digit.
    let json = r#"{"meta":{"price":1.10,"big":98888888888888888888888888888888888888,"exp":1E+5,"zero":-0.0,"tiny":1e-400}}"#;
    let document = Document::parse(json).unwrap();
    assert_eq!(document.to_json(), json);

    let price = document.get(&Pointer::from("/meta/price")).unwrap();
    assert_eq!(price.as_number().unwrap().as_str(), "1.10");
    assert_eq!(price.as_number().unwrap().as_f64(), 1.1);
}

#[test]
fn pretty_round_trip() {
    let document = Document::parse(COMPOUND).unwrap();
    let pretty = document.to_json_pretty();
    assert!(pretty.contains("\n  \"data\": ["));
    assert_eq!(Document::parse(&pretty).unwrap(), document);
}

#[test]
fn syntax_error_position() {
    let error = Document::parse("{\n  \"data\": [1,\n}").unwrap_err();
    assert!(matches!(
        error,
        jsonapi_kit::JsonApiError::Json {
            line: 3,
            column: 1,
            ..
        }
    ));
}
