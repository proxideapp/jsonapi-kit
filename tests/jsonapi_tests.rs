use jsonapi_kit::{JsonApiObject, Meta};

#[test]
fn version_helpers() {
    assert_eq!(JsonApiObject::v1_1().version.as_deref(), Some("1.1"));
    assert_eq!(JsonApiObject::v1_0().version.as_deref(), Some("1.0"));
}

#[test]
fn empty_serialization() {
    assert_eq!(
        serde_json::to_string(&JsonApiObject::default()).unwrap(),
        "{}"
    );
}

#[test]
fn full_round_trip() {
    let json = r#"{"version":"1.1","ext":["https://jsonapi.org/ext/atomic"],"profile":["https://example.com/p"],"meta":{"impl":"test"}}"#;
    let object: JsonApiObject = serde_json::from_str(json).unwrap();

    assert_eq!(object.ext.as_ref().unwrap().len(), 1);
    assert_eq!(object.profile.as_ref().unwrap().len(), 1);
    assert_eq!(serde_json::to_string(&object).unwrap(), json);
}

#[test]
fn ext_and_profile() {
    let object = JsonApiObject::v1_1()
        .with_ext("https://jsonapi.org/ext/atomic")
        .with_ext("https://example.com/ext")
        .with_profile("https://example.com/profile");

    assert_eq!(object.ext.unwrap().len(), 2);
    assert_eq!(object.profile.unwrap().len(), 1);
}

#[test]
fn meta() {
    let mut object = JsonApiObject::v1_1();
    object.meta = Some(Meta::of("build", "abc123"));

    assert_eq!(
        serde_json::to_string(&object).unwrap(),
        r#"{"version":"1.1","meta":{"build":"abc123"}}"#
    );
}
