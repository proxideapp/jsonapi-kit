use jsonapi_kit::lossless::{Document, Object, Value};
use jsonapi_kit::{JsonApiError, Pointer};

const BASE: &str = r#"{"data":[{"type":"articles","id":"1","x":true,"attributes":{"title":"Old","views":3},"relationships":{"author":{"links":{"related":"/a"},"data":{"type":"people","id":"9"}},"tags":{"data":[{"type":"tags","id":"a"},{"type":"tags","id":"b"}]}}},{"type":"articles","id":"2","relationships":{"author":{"data":{"type":"people","id":"9"}},"tags":{"data":[{"type":"tags","id":"b"}]}}}],"included":[{"type":"people","id":"9"},{"type":"tags","id":"a"},{"type":"tags","id":"b"}],"meta":{"n":2}}"#;

fn base() -> Document {
    Document::parse(BASE).unwrap()
}

fn at(pointer: &str) -> Pointer {
    Pointer::from(pointer)
}

fn resource(resource_type: &str, id: &str) -> Value {
    let object: Object = [("type", resource_type), ("id", id)].into_iter().collect();
    Value::Object(object)
}

#[test]
fn set_existing_member() {
    let mut document = base();
    let old = document
        .set(&at("/data/0/attributes/title"), "New")
        .unwrap();
    assert_eq!(old, Some(Value::from("Old")));
    // Nothing else moved.
    assert_eq!(document.to_json(), BASE.replace("\"Old\"", "\"New\""));
}

#[test]
fn set_new_member() {
    let mut document = base();
    assert_eq!(document.set(&at("/meta/extra"), 1).unwrap(), None);
    assert!(document.to_json().ends_with(r#""meta":{"n":2,"extra":1}}"#));
}

#[test]
fn set_array_element() {
    let mut document = base();
    let tags = "/data/0/relationships/tags/data";
    document
        .set(&at(&format!("{tags}/0")), resource("tags", "z"))
        .unwrap();
    document
        .set(&at(&format!("{tags}/2")), resource("tags", "c"))
        .unwrap();
    document
        .set(&at(&format!("{tags}/-")), resource("tags", "d"))
        .unwrap();
    let ids: Vec<_> = document.primary()[0]
        .relationship("tags")
        .unwrap()
        .identifiers()
        .iter()
        .map(|identifier| identifier.id().unwrap().to_owned())
        .collect();
    assert_eq!(ids, ["z", "b", "c", "d"]);

    assert!(matches!(
        document.set(&at(&format!("{tags}/9")), 1),
        Err(JsonApiError::NotFound { .. })
    ));
}

#[test]
fn set_root() {
    let mut document = base();
    let old = document.set(&Pointer::root(), Value::Null).unwrap();
    assert!(old.unwrap().as_object().is_some());
    assert_eq!(document.to_json(), "null");
}

#[test]
fn set_errors() {
    let mut document = base();
    assert!(matches!(
        document.set(&at("/nowhere/deep"), 1),
        Err(JsonApiError::NotFound { pointer }) if pointer.as_str() == "/nowhere"
    ));
    assert!(matches!(
        document.set(&at("/meta/n/x"), 1),
        Err(JsonApiError::UnexpectedType {
            found: "number",
            ..
        })
    ));
    assert_eq!(document.to_json(), BASE);
}

#[test]
fn remove_by_pointer() {
    let mut document = base();
    assert_eq!(document.remove(&at("/data/0/x")), Some(Value::from(true)));
    assert_eq!(document.remove(&at("/data/0/x")), None);
    assert!(document.remove(&at("/included/1")).is_some());
    assert_eq!(document.included().len(), 2);
    assert_eq!(document.remove(&at("/included/7")), None);
    assert_eq!(document.remove(&Pointer::root()), None);
}

#[test]
fn attribute_edits() {
    let mut document = base();
    let first = at("/data/0");
    assert_eq!(
        document.set_attribute(&first, "title", "New").unwrap(),
        Some(Value::from("Old"))
    );
    assert_eq!(
        document.set_attribute(&first, "draft", false).unwrap(),
        None
    );
    assert_eq!(
        document.primary()[0]
            .attributes()
            .unwrap()
            .keys()
            .collect::<Vec<_>>(),
        ["title", "views", "draft"]
    );
    assert_eq!(
        document.remove_attribute(&first, "views"),
        Some(Value::from(3))
    );
    assert_eq!(document.remove_attribute(&first, "views"), None);
}

#[test]
fn attributes_created() {
    let mut document = base();
    let second = at("/data/1");
    document.set_attribute(&second, "title", "T").unwrap();
    assert_eq!(
        document.primary()[1]
            .attribute("title")
            .and_then(Value::as_str),
        Some("T")
    );
    assert!(document.validate().is_ok());
}

#[test]
fn attribute_edit_errors() {
    let mut document = Document::parse(r#"{"data":{"type":"t","id":"1","attributes":7}}"#).unwrap();
    assert!(matches!(
        document.set_attribute(&at("/data"), "a", 1),
        Err(JsonApiError::UnexpectedType { pointer, .. }) if pointer.as_str() == "/data/attributes"
    ));
    assert!(matches!(
        document.set_attribute(&at("/included/0"), "a", 1),
        Err(JsonApiError::NotFound { .. })
    ));
    assert!(matches!(
        document.set_attribute(&at("/data/type"), "a", 1),
        Err(JsonApiError::UnexpectedType {
            found: "string",
            ..
        })
    ));
}

#[test]
fn to_one_edits() {
    let mut document = base();
    let first = at("/data/0");
    document
        .set_to_one(&first, "author", Some(("people", "2")))
        .unwrap();
    let author = document.primary()[0].relationship("author").unwrap();
    assert_eq!(author.identifiers()[0].id(), Some("2"));
    // The relationship's other members are kept.
    assert!(author.links().is_some());

    document.set_to_one(&first, "author", None).unwrap();
    assert!(
        document
            .to_json()
            .contains(r#""author":{"links":{"related":"/a"},"data":null}"#)
    );

    document
        .set_to_one(&first, "editor", Some(("people", "9")))
        .unwrap();
    assert_eq!(
        document.primary()[0].relationships().last().unwrap().name(),
        "editor"
    );
}

#[test]
fn relationships_created() {
    let mut document = Document::parse(r#"{"data":{"type":"t","id":"1"}}"#).unwrap();
    document
        .set_to_one(&at("/data"), "owner", Some(("people", "1")))
        .unwrap();
    assert_eq!(
        document.to_json(),
        r#"{"data":{"type":"t","id":"1","relationships":{"owner":{"data":{"type":"people","id":"1"}}}}}"#
    );
}

#[test]
fn to_many_edits() {
    let mut document = base();
    let first = at("/data/0");
    assert!(document.add_to_many(&first, "tags", ("tags", "c")).unwrap());
    assert!(!document.add_to_many(&first, "tags", ("tags", "a")).unwrap());
    assert!(document.remove_from_to_many(&first, "tags", ("tags", "a")));
    assert!(!document.remove_from_to_many(&first, "tags", ("tags", "a")));
    assert!(!document.remove_from_to_many(&first, "nobody", ("tags", "a")));

    let ids = |document: &Document| -> Vec<String> {
        document.primary()[0]
            .relationship("tags")
            .unwrap()
            .identifiers()
            .iter()
            .map(|identifier| identifier.id().unwrap().to_owned())
            .collect()
    };
    assert_eq!(ids(&document), ["b", "c"]);

    document
        .set_to_many(&first, "tags", [("tags", "x"), ("tags", "y")])
        .unwrap();
    assert_eq!(ids(&document), ["x", "y"]);
    document.set_to_many(&first, "tags", []).unwrap();
    assert_eq!(ids(&document), [] as [&str; 0]);
}

#[test]
fn add_to_many_states() {
    let mut document = Document::parse(
        r#"{"data":{"type":"t","id":"1","relationships":{"empty":{"data":null},"bare":{"meta":{}}}}}"#,
    )
    .unwrap();
    let data = at("/data");
    assert!(document.add_to_many(&data, "empty", ("u", "1")).unwrap());
    assert!(document.add_to_many(&data, "bare", ("u", "1")).unwrap());
    assert!(document.add_to_many(&data, "fresh", ("u", "1")).unwrap());
    assert!(
        document
            .validate_with(jsonapi_kit::ValidationOptions::default())
            .is_ok()
    );

    document
        .set_to_one(&data, "single", Some(("u", "1")))
        .unwrap();
    assert!(matches!(
        document.add_to_many(&data, "single", ("u", "2")),
        Err(JsonApiError::UnexpectedType {
            expected: "array",
            ..
        })
    ));
}

#[test]
fn add_included() {
    let mut document = base();
    let pointer = document.add_included(resource("people", "10")).unwrap();
    assert_eq!(pointer.as_str(), "/included/3");

    let mut bare = Document::parse(r#"{"data":null}"#).unwrap();
    assert_eq!(
        bare.add_included(resource("people", "1")).unwrap().as_str(),
        "/included/0"
    );
    assert!(bare.add_included(7).is_err());

    let mut not_object = Document::parse("[]").unwrap();
    assert!(not_object.add_included(resource("people", "1")).is_err());
}

#[test]
fn add_primary() {
    let mut list = base();
    assert_eq!(
        list.add_primary(resource("articles", "3"))
            .unwrap()
            .as_str(),
        "/data/2"
    );

    let mut empty = Document::parse(r#"{"data":null}"#).unwrap();
    assert_eq!(
        empty
            .add_primary(resource("articles", "1"))
            .unwrap()
            .as_str(),
        "/data"
    );
    assert!(empty.add_primary(resource("articles", "2")).is_err());

    let mut absent = Document::parse(r#"{"meta":{}}"#).unwrap();
    absent.add_primary(resource("articles", "1")).unwrap();
    assert_eq!(absent.primary().len(), 1);
}

#[test]
fn remove_resource() {
    let mut document = base();
    let removed = document.remove_resource("people", "9");
    assert_eq!(removed.resources.len(), 1);
    assert_eq!(removed.unlinked, 2);
    assert!(document.index().get("people", "9").is_none());
    assert!(
        document
            .to_json()
            .contains(r#""author":{"links":{"related":"/a"},"data":null}"#)
    );

    let removed = document.remove_resource("tags", "b");
    assert_eq!(removed.unlinked, 2);
    assert_eq!(
        document.primary()[1]
            .relationship("tags")
            .unwrap()
            .identifiers(),
        []
    );
    assert!(document.validate().is_ok());

    let nothing = document.remove_resource("tags", "nope");
    assert_eq!((nothing.resources.len(), nothing.unlinked), (0, 0));
}

#[test]
fn remove_primary_resource() {
    let mut list = base();
    assert_eq!(list.remove_resource("articles", "1").resources.len(), 1);
    assert_eq!(list.primary().len(), 1);

    let mut single = Document::parse(r#"{"data":{"type":"t","id":"1"}}"#).unwrap();
    single.remove_resource("t", "1");
    assert_eq!(single.to_json(), r#"{"data":null}"#);
}

#[test]
fn rename_resource() {
    let mut document = base();
    assert_eq!(document.rename_resource("people", "9", "900"), 3);
    let index = document.index();
    assert!(index.get("people", "900").is_some());
    let author = index
        .related_by_name(&document.primary()[1], "author")
        .unwrap();
    assert!(author[0].resource.is_some());
    assert!(document.validate().is_ok());
    assert_eq!(document.rename_resource("people", "9", "1"), 0);
}

#[test]
fn prune_included() {
    let mut document = base();
    document.remove_resource("articles", "1");
    // `tags:a` was only named by the removed article.
    assert!(document.validate().is_err());
    assert_eq!(document.prune_included(), 1);
    assert!(document.validate().is_ok());
    assert_eq!(document.prune_included(), 0);

    let ids: Vec<_> = document
        .included()
        .iter()
        .map(|r| r.id().unwrap().to_owned())
        .collect();
    assert_eq!(ids, ["9", "b"]);
}

#[test]
fn prune_keeps_transitive_and_unkeyed() {
    let mut document = Document::parse(
        r#"{"data":{"type":"a","id":"1","relationships":{"r":{"data":{"type":"b","id":"1"}}}},"included":[{"type":"c","id":"1"},{"type":"b","id":"1","relationships":{"r":{"data":{"type":"c","id":"1"}}}},{"type":"orphan","id":"1"},{"note":"no identity"},7]}"#,
    )
    .unwrap();
    assert_eq!(document.prune_included(), 1);
    assert_eq!(
        document.to_json(),
        r#"{"data":{"type":"a","id":"1","relationships":{"r":{"data":{"type":"b","id":"1"}}}},"included":[{"type":"c","id":"1"},{"type":"b","id":"1","relationships":{"r":{"data":{"type":"c","id":"1"}}}},{"note":"no identity"},7]}"#
    );
}

#[test]
fn edits_on_non_documents() {
    let mut document = Document::parse("[1,2]").unwrap();
    assert_eq!(document.remove_resource("t", "1").unlinked, 0);
    assert_eq!(document.rename_resource("t", "1", "2"), 0);
    assert_eq!(document.prune_included(), 0);
    assert!(document.add_primary(resource("t", "1")).is_err());
}
