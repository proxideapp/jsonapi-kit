use jsonapi_kit::{Document, ErrorObject, Meta, PrimaryData, Resource, ResourceIdentifier};

// The flatten smoke test. `#[serde(flatten)]` on `unknown` routes every sibling
// member through serde's `ContentDeserializer`, which represents JSON null
// differently from the direct path. If this regresses, absent and null `data`
// collapse into one state and the whole crate's four-state guarantee is gone.

#[test]
fn absent_data() {
    assert_eq!(Document::parse("{}").unwrap().data, None);
}

#[test]
fn null_data() {
    assert_eq!(
        Document::parse(r#"{"data":null}"#).unwrap().data,
        Some(PrimaryData::Null)
    );
}

#[test]
fn absent_vs_null_serialization() {
    let absent = Document::default();
    let null = Document::empty();

    assert_eq!(absent.to_json().unwrap(), "{}");
    assert_eq!(null.to_json().unwrap(), r#"{"data":null}"#);
    assert_ne!(absent, null);
}

#[test]
fn single_resource_round_trip() {
    let json = r#"{"data":{"type":"articles","id":"1"}}"#;
    let doc = Document::parse(json).unwrap();

    assert_eq!(
        doc.data,
        Some(PrimaryData::one(Resource::new("articles", "1")))
    );
    assert_eq!(doc.to_json().unwrap(), json);
}

#[test]
fn resource_array_round_trip() {
    let json = r#"{"data":[{"type":"articles","id":"1"},{"type":"articles","id":"2"}]}"#;
    let doc = Document::parse(json).unwrap();

    assert_eq!(doc.primary_resources().len(), 2);
    assert_eq!(doc.to_json().unwrap(), json);
}

#[test]
fn empty_array_data() {
    let empty = Document::parse(r#"{"data":[]}"#).unwrap();
    let null = Document::parse(r#"{"data":null}"#).unwrap();

    assert_eq!(empty.data, Some(PrimaryData::Many(Vec::new())));
    assert_ne!(empty.data, null.data);
    assert_eq!(empty.to_json().unwrap(), r#"{"data":[]}"#);
}

#[test]
fn errors_document_round_trip() {
    let json = r#"{"errors":[{"status":"404","title":"Not Found"}]}"#;
    let doc = Document::parse(json).unwrap();

    assert!(doc.is_error());
    assert_eq!(doc.errors.as_ref().unwrap().len(), 1);
    assert_eq!(doc.to_json().unwrap(), json);
}

#[test]
fn meta_only_round_trip() {
    let json = r#"{"meta":{"copyright":"2026"}}"#;
    let doc = Document::parse(json).unwrap();

    assert_eq!(
        doc.meta.as_ref().unwrap().get_as::<String>("copyright"),
        Some("2026".to_owned())
    );
    assert_eq!(doc.to_json().unwrap(), json);
}

#[test]
fn unknown_top_level_members() {
    let json = r#"{"data":null,"atomic:operations":[{"op":"add"}]}"#;
    let doc = Document::parse(json).unwrap();

    assert!(doc.unknown.contains_key("atomic:operations"));
    assert_eq!(doc.to_json().unwrap(), json);
}

#[test]
fn identifier_data() {
    let doc = Document::parse(r#"{"data":{"type":"people","id":"9"}}"#).unwrap();
    let data = doc.data.as_ref().unwrap();

    assert!(data.is_identifier_shaped());
    assert_eq!(
        data.as_identifiers().unwrap(),
        vec![ResourceIdentifier::new("people", "9")]
    );
}

#[test]
fn full_resource_shape() {
    let doc =
        Document::parse(r#"{"data":{"type":"articles","id":"1","attributes":{"t":1}}}"#).unwrap();

    assert!(!doc.data.as_ref().unwrap().is_identifier_shaped());
    assert_eq!(doc.data.as_ref().unwrap().as_identifiers(), None);
}

#[test]
fn constructors() {
    assert!(
        Document::from_resource(Resource::new("a", "1"))
            .data
            .is_some()
    );
    assert_eq!(Document::from_resources([]).primary_resources().len(), 0);
    assert!(Document::from_errors([ErrorObject::titled("Boom")]).is_error());
    assert!(Document::from_meta(Meta::new()).meta.is_some());
}

#[test]
fn included_order() {
    let json = r#"{"data":{"type":"articles","id":"1"},"included":[{"type":"people","id":"9"}]}"#;
    let doc = Document::parse(json).unwrap();

    assert_eq!(doc.included_resources().len(), 1);
    assert_eq!(doc.resources().count(), 2);
    assert_eq!(doc.to_json().unwrap(), json);
}

#[test]
fn malformed_json_position() {
    let error = Document::parse("{").unwrap_err();

    assert!(matches!(
        error,
        jsonapi_kit::JsonApiError::Json { line, .. } if line == 1
    ));
}
