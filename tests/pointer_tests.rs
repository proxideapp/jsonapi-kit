use jsonapi_kit::Pointer;

#[test]
fn root_pointer() {
    let root = Pointer::root();

    assert!(root.is_root());
    assert_eq!(root.as_str(), "");
    assert_eq!(root.tokens().count(), 0);
}

#[test]
fn children_and_indices() {
    let at = Pointer::root()
        .child("data")
        .index(2)
        .child("relationships")
        .child("author")
        .child("data");

    assert_eq!(at.as_str(), "/data/2/relationships/author/data");
    assert!(!at.is_root());
}

#[test]
fn escape_order() {
    // Escaping in the wrong order would turn the `~1` produced by a literal
    // slash into `~01`, decoding back to a tilde-one instead of a slash.
    assert_eq!(Pointer::root().child("a/b").as_str(), "/a~1b");
    assert_eq!(Pointer::root().child("a~b").as_str(), "/a~0b");
    assert_eq!(Pointer::root().child("a~1b").as_str(), "/a~01b");
}

#[test]
fn unescape_order() {
    for token in ["plain", "a/b", "a~b", "~0", "~1", "~01", "//~~", "a b"] {
        let pointer = Pointer::root().child(token);
        assert_eq!(
            pointer.tokens().collect::<Vec<_>>(),
            vec![token.to_owned()],
            "round trip failed for {token:?}"
        );
    }
}

#[test]
fn tokens() {
    let at = Pointer::root().child("data").index(0).child("attributes");

    assert_eq!(
        at.tokens().collect::<Vec<_>>(),
        ["data".to_owned(), "0".to_owned(), "attributes".to_owned()]
    );
}

#[test]
fn serialization() {
    let at = Pointer::root().child("data").child("type");

    assert_eq!(serde_json::to_string(&at).unwrap(), r#""/data/type""#);
    assert_eq!(
        serde_json::from_str::<Pointer>(r#""/data/type""#).unwrap(),
        at
    );
}

#[test]
fn display() {
    let at = Pointer::root().child("a/b");

    assert_eq!(at.to_string(), at.as_str());
    assert_eq!(at.to_string(), "/a~1b");
}

#[test]
fn from_existing_string() {
    // `From` accepts an already-formed pointer; it must not re-escape it.
    assert_eq!(Pointer::from("/data/0/type").as_str(), "/data/0/type");
}
