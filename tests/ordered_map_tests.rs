use jsonapi_kit::{Link, Links, OrderedMap};

#[test]
fn round_trip_order() {
    // The reason this type exists: a `BTreeMap` would alphabetize these.
    let json = r#"{"zulu":"z","alpha":"a","mike":"m"}"#;
    let map: OrderedMap<String> = serde_json::from_str(json).unwrap();

    assert_eq!(map.keys().collect::<Vec<_>>(), ["zulu", "alpha", "mike"]);
    assert_eq!(serde_json::to_string(&map).unwrap(), json);
}

#[test]
fn duplicate_key() {
    let map: OrderedMap<u32> = serde_json::from_str(r#"{"a":1,"b":2,"a":3}"#).unwrap();

    assert_eq!(map.len(), 2);
    assert_eq!(map.get("a"), Some(&3));
    assert_eq!(map.keys().collect::<Vec<_>>(), ["a", "b"]);
}

#[test]
fn empty_map_skipped() {
    let links = Links::new();

    assert!(links.is_empty());
    assert_eq!(serde_json::to_string(&links).unwrap(), "{}");
}

#[test]
fn borrowed_key_access() {
    let mut map: OrderedMap<u32> = [("a", 1), ("b", 2)].into_iter().collect();

    assert!(map.contains_key("a"));
    *map.get_mut("a").unwrap() = 9;
    assert_eq!(map.get("a"), Some(&9));
    assert_eq!(map.get("missing"), None);
}

#[test]
fn retain_order() {
    let mut map: OrderedMap<u32> = [("a", 1), ("b", 2), ("c", 3)].into_iter().collect();

    map.retain(|_, value| *value % 2 == 1);

    assert_eq!(map.keys().collect::<Vec<_>>(), ["a", "c"]);
}

#[test]
fn iteration_order() {
    let map: OrderedMap<u32> = [("c", 3), ("a", 1), ("b", 2)].into_iter().collect();

    assert_eq!(
        map.iter().map(|(k, v)| (k, *v)).collect::<Vec<_>>(),
        [("c", 3), ("a", 1), ("b", 2)]
    );
    assert_eq!(map.values().copied().collect::<Vec<_>>(), [3, 1, 2]);
    assert_eq!(
        map.into_iter().map(|(k, _)| k).collect::<Vec<_>>(),
        ["c", "a", "b"]
    );
}

#[test]
fn order_sensitive_equality() {
    let forwards: OrderedMap<u32> = [("a", 1), ("b", 2)].into_iter().collect();
    let backwards: OrderedMap<u32> = [("b", 2), ("a", 1)].into_iter().collect();

    assert_ne!(forwards, backwards);
}

#[test]
fn crate_value_types() {
    let mut links = Links::new();
    links.insert("self", Link::from("http://example.com/1"));
    links.insert("related", Link::from(Link::object("http://example.com/2")));

    assert_eq!(
        serde_json::to_string(&links).unwrap(),
        r#"{"self":"http://example.com/1","related":{"href":"http://example.com/2"}}"#
    );
}
