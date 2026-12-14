use jsonapi_kit::{HrefLang, Link, LinkObject, Links, Meta};

#[test]
fn string_link_round_trip() {
    let json = r#""http://example.com/articles/1""#;
    let link: Link = serde_json::from_str(json).unwrap();

    assert_eq!(link, Link::Url("http://example.com/articles/1".to_owned()));
    assert_eq!(link.href(), Some("http://example.com/articles/1"));
    assert_eq!(serde_json::to_string(&link).unwrap(), json);
}

#[test]
fn link_object_round_trip() {
    let json = r#"{"href":"http://example.com/1","title":"The One"}"#;
    let link: Link = serde_json::from_str(json).unwrap();

    assert!(matches!(link, Link::Object(_)));
    assert_eq!(link.href(), Some("http://example.com/1"));
    assert_eq!(serde_json::to_string(&link).unwrap(), json);
}

#[test]
fn string_form_precedence() {
    // `Url` is declared first, so a bare string never becomes a link object.
    let link: Link = serde_json::from_str(r#""http://example.com""#).unwrap();
    assert!(matches!(link, Link::Url(_)));
}

#[test]
fn media_type_rename() {
    let json = r#"{"href":"http://example.com/1","type":"application/vnd.api+json"}"#;
    let link: Link = serde_json::from_str(json).unwrap();

    let Link::Object(object) = &link else {
        panic!("expected a link object")
    };
    assert_eq!(
        object.media_type.as_deref(),
        Some("application/vnd.api+json")
    );
    assert_eq!(serde_json::to_string(&link).unwrap(), json);
}

#[test]
fn hreflang_one_or_many() {
    let one: Link = serde_json::from_str(r#"{"href":"h","hreflang":"en"}"#).unwrap();
    let many: Link = serde_json::from_str(r#"{"href":"h","hreflang":["en","fr"]}"#).unwrap();

    let Link::Object(one) = &one else {
        panic!("expected a link object")
    };
    let Link::Object(many) = &many else {
        panic!("expected a link object")
    };

    assert_eq!(one.hreflang, Some(HrefLang::One("en".to_owned())));
    assert_eq!(
        many.hreflang,
        Some(HrefLang::Many(vec!["en".to_owned(), "fr".to_owned()]))
    );
}

#[test]
fn describedby_nesting() {
    let json = r#"{"href":"http://example.com/1","describedby":"http://example.com/schema"}"#;
    let link: Link = serde_json::from_str(json).unwrap();

    let Link::Object(object) = &link else {
        panic!("expected a link object")
    };
    assert_eq!(
        object.describedby,
        Some(Link::Url("http://example.com/schema".to_owned()))
    );
    assert_eq!(serde_json::to_string(&link).unwrap(), json);
}

#[test]
fn links_order() {
    let json = r#"{"related":"r","self":"s","first":"f"}"#;
    let links: Links = serde_json::from_str(json).unwrap();

    assert_eq!(
        links.keys().collect::<Vec<_>>(),
        ["related", "self", "first"]
    );
    assert_eq!(serde_json::to_string(&links).unwrap(), json);
}

#[test]
fn named_accessors() {
    let links: Links = serde_json::from_str(r#"{"self":"s","related":"r"}"#).unwrap();

    assert_eq!(links.self_link().unwrap().href(), Some("s"));
    assert_eq!(links.related().unwrap().href(), Some("r"));
    assert!(links.get("missing").is_none());
}

#[test]
fn link_object_meta() {
    let plain = Link::Url("h".to_owned());
    let annotated = Link::from(Link::object("h").with_meta(Meta::of("count", 2)));

    assert!(plain.meta().is_none());
    assert_eq!(annotated.meta().unwrap().get_as::<u32>("count"), Some(2));
}

#[test]
fn setters() {
    let object = LinkObject {
        href: "h".to_owned(),
        ..LinkObject::default()
    }
    .with_title("Title")
    .with_rel("describedby")
    .with_media_type("text/html");

    assert_eq!(
        serde_json::to_string(&Link::from(object)).unwrap(),
        r#"{"href":"h","rel":"describedby","title":"Title","type":"text/html"}"#
    );
}

#[test]
fn null_link() {
    let links: Links = serde_json::from_str(r#"{"prev":null,"next":"/p2"}"#).unwrap();
    assert_eq!(links.prev(), Some(&Link::Null));
    assert!(links.prev().unwrap().is_null());
    assert_eq!(links.prev().unwrap().href(), None);
    assert_eq!(links.next().unwrap().href(), Some("/p2"));
    assert_eq!(links.first(), None);
    assert_eq!(
        serde_json::to_string(&links).unwrap(),
        r#"{"prev":null,"next":"/p2"}"#
    );
}

#[test]
fn pagination_and_error_links() {
    let links: Links = serde_json::from_str(
        r#"{"first":"/1","last":"/9","describedby":"/schema","about":"/occurrence","type":{"href":"/kind"}}"#,
    )
    .unwrap();
    assert_eq!(links.first().unwrap().href(), Some("/1"));
    assert_eq!(links.last().unwrap().href(), Some("/9"));
    assert_eq!(links.described_by().unwrap().href(), Some("/schema"));
    assert_eq!(links.about().unwrap().href(), Some("/occurrence"));
    assert_eq!(links.type_link().unwrap().href(), Some("/kind"));
}
