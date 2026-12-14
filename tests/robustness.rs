//! Broken input gives an error or diagnostics, and never a panic.
//!
//! A proxy hands this crate whatever a server sent, so these tests feed it
//! truncated, mutated and random input, and then use every part of the API on
//! whatever parsed.

use jsonapi_kit::lossless::{self, Value};
use jsonapi_kit::{Document, Pointer, Query, ValidationOptions};
use proptest::prelude::*;

const SAMPLE: &str = r#"{"jsonapi":{"version":"1.1"},"links":{"self":"/articles","next":null},"data":[{"type":"articles","id":"1","attributes":{"title":"T","n":1.5e3,"tags":["a",{"b":null}]},"relationships":{"author":{"links":{"related":{"href":"/a","meta":{}}},"data":{"type":"people","id":"9"}},"comments":{"data":[{"type":"comments","id":"5"},{"type":"comments","lid":"x"}]}},"links":{"self":"/articles/1"},"meta":{"m":true}}],"included":[{"type":"people","id":"9","attributes":{"name":"Dan é 😀"}},{"type":"comments","id":"5","relationships":{"author":{"data":{"type":"people","id":"9"}}}}],"meta":{"total":1}}"#;

/// Documents that break the specification in ways real servers do.
const MALFORMED: &[&str] = &[
    r#"{"data":{"id":"1"}}"#,
    r#"{"data":{"type":"t","id":1}}"#,
    r#"{"data":42}"#,
    r#"{"data":"text"}"#,
    r#"{"data":[null,1,"x",[],{}]}"#,
    r#"{"data":null,"included":{"type":"t","id":"1"}}"#,
    r#"{"data":{"type":"t","id":"1","attributes":[1,2]}}"#,
    r#"{"data":{"type":"t","id":"1","relationships":{"r":7,"s":{"data":"x"},"u":{"data":[1]}}}}"#,
    r#"{"data":{"type":"t","id":"1","links":{"self":{"title":"no href"},"x":5}}}"#,
    r#"{"data":{"type":"t","id":"1"},"errors":[{"status":404}]}"#,
    r#"{"errors":{"title":"not an array"}}"#,
    r#"{"errors":[1,null,{"source":"x","links":[]}]}"#,
    r#"{"data":{"type":"t","id":"1","type":"u"}}"#,
    r#"{"jsonapi":"1.0","meta":7,"links":[]}"#,
    r#"{"atomic:operations":{"op":"add"}}"#,
    r#"{"atomic:operations":[7,{"op":"explode"},{"op":"add","ref":5}]}"#,
    "[]",
    "null",
    "\"just a string\"",
    "3.14",
    "{}",
];

/// Use every part of the API on the input. Nothing here may panic.
fn exercise(input: &[u8]) {
    if let Ok(mut document) = lossless::Document::parse_slice(input) {
        let _ = document.diagnostics();
        let _ = document.diagnostics_with(ValidationOptions::strict());
        let _ = document.diagnostics_with(ValidationOptions::permissive());
        let _ = document.errors();
        let _ = document.to_json_pretty();

        // What was parsed is written back and parses to the same thing.
        let json = document.to_json();
        let again = lossless::Document::parse(&json).expect("its own output parses");
        assert_eq!(again, document);

        let mut keys = Vec::new();
        let mut pointers = Vec::new();
        {
            let index = document.index();
            for resource in index.resources() {
                pointers.push(resource.pointer().clone());
                let _ = (resource.attributes(), resource.links(), resource.meta());
                if let Some(key) = resource.key() {
                    keys.push((key.resource_type.to_owned(), key.id.to_owned()));
                    let _ = index.referrers(key);
                }
                for relationship in resource.relationships() {
                    let _ = relationship.linkage();
                    let _ = index.related(&relationship);
                    let _ = (relationship.links(), relationship.meta());
                }
            }
        }
        let _ = document.to_typed();

        for pointer in &pointers {
            let _ = document.set_attribute(pointer, "fuzzed", true);
            let _ = document.set_to_one(pointer, "one", Some(("t", "1")));
            let _ = document.add_to_many(pointer, "many", ("t", "2"));
            let _ = document.remove_from_to_many(pointer, "many", ("t", "2"));
            let _ = document.remove_attribute(pointer, "fuzzed");
        }
        if let Some((resource_type, id)) = keys.first() {
            let _ = document.rename_resource(resource_type, id, "renamed");
            let _ = document.remove_resource(resource_type, "renamed");
        }
        let _ = document.prune_included();
        let _ = document.add_included(Value::Null);
        let _ = document.add_primary(Value::Object(Default::default()));
        let _ = document.set(&Pointer::from("/data/0/x"), 1);
        let _ = document.remove(&Pointer::from("/data/0"));
        let _ = document.diagnostics();
        let _ = document.to_json();
    }

    if let Ok(mut document) = Document::parse_slice(input) {
        let _ = document.validate();
        let _ = document.validate_with(ValidationOptions::strict());
        let _ = document.atomic_operations();
        let _ = document.atomic_results();
        {
            let index = document.index();
            for resource in document.resources() {
                for (name, _) in resource.relationships.iter() {
                    let _ = index.related_by_name(resource, name);
                }
            }
        }
        if let Ok(fields) = jsonapi_kit::Fieldsets::parse([("articles", "title")]) {
            document.apply_fieldsets(&fields);
        }
        let json = document.to_json().expect("a parsed document serializes");
        Document::parse(&json).expect("its own output parses");
    }

    if let Ok(text) = std::str::from_utf8(input) {
        let _ = Query::parse(text).map(|query| query.reserved_unknown().len());
        let _ = jsonapi_kit::Sort::parse(text);
        let _ = jsonapi_kit::IncludePaths::parse(text);
    }
}

#[test]
fn malformed_documents() {
    for json in MALFORMED {
        // The lossless model takes every one of them, and says what is wrong.
        let document = lossless::Document::parse(json).unwrap();
        assert!(
            !document.diagnostics().is_empty() || *json == r#"{"data":null}"#,
            "{json}"
        );
        exercise(json.as_bytes());
    }
}

#[test]
fn sample_is_valid() {
    assert_eq!(lossless::Document::parse(SAMPLE).unwrap().diagnostics(), []);
    assert!(Document::parse(SAMPLE).unwrap().validate().is_ok());
    exercise(SAMPLE.as_bytes());
}

#[test]
fn truncated_input() {
    let bytes = SAMPLE.as_bytes();
    for end in 0..bytes.len() {
        exercise(&bytes[..end]);
    }
}

#[test]
fn mutated_input() {
    // A small deterministic generator, so a failure can be reproduced.
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let interesting = b"{}[]\":,0-9.eE\\ntfu \x00\xff";
    for _ in 0..4000 {
        let mut bytes = SAMPLE.as_bytes().to_vec();
        for _ in 0..=(next() % 3) {
            let at = (next() as usize) % bytes.len();
            match next() % 3 {
                0 => bytes[at] = interesting[(next() as usize) % interesting.len()],
                1 => {
                    bytes.remove(at);
                }
                _ => bytes.insert(at, interesting[(next() as usize) % interesting.len()]),
            }
        }
        exercise(&bytes);
    }
}

#[test]
fn deep_nesting() {
    // The parser refuses input nested this deeply instead of overflowing the stack.
    for (open, close) in [("[", "]"), ("{\"a\":", "}")] {
        let deep = format!("{}1{}", open.repeat(50_000), close.repeat(50_000));
        assert!(lossless::Document::parse(&deep).is_err());
        assert!(Document::parse(&deep).is_err());

        let unclosed = open.repeat(50_000);
        assert!(lossless::Document::parse(&unclosed).is_err());

        let in_attributes = format!(
            r#"{{"data":{{"type":"t","id":"1","attributes":{{"deep":{}1{}}}}}}}"#,
            open.repeat(50_000),
            close.repeat(50_000)
        );
        assert!(lossless::Document::parse(&in_attributes).is_err());
        assert!(Document::parse(&in_attributes).is_err());
    }

    // Nesting within the limit works throughout.
    let fine = format!(
        r#"{{"data":{{"type":"t","id":"1","attributes":{{"deep":{}1{}}}}}}}"#,
        "[".repeat(100),
        "]".repeat(100)
    );
    assert_eq!(lossless::Document::parse(&fine).unwrap().diagnostics(), []);
    exercise(fine.as_bytes());
}

#[test]
fn wide_documents() {
    let resources: Vec<String> = (0..20_000)
        .map(|i| format!(r#"{{"type":"t","id":"{i}","relationships":{{"next":{{"data":{{"type":"t","id":"{}"}}}}}}}}"#, i + 1))
        .collect();
    let json = format!(
        r#"{{"data":{{"type":"t","id":"0","relationships":{{"next":{{"data":{{"type":"t","id":"1"}}}}}}}},"included":[{}]}}"#,
        resources[1..].join(",")
    );
    let document = lossless::Document::parse(&json).unwrap();
    // A chain of twenty thousand resources is walked without recursion.
    assert_eq!(document.diagnostics(), []);
    assert_eq!(document.index().len(), 20_000);
    // The typed validator is linear too: this took minutes when it searched
    // `included` once for every resource.
    assert!(Document::parse(&json).unwrap().validate().is_ok());
}

#[test]
fn odd_scalars() {
    for json in [
        r#"{"meta":{"n":1e400}}"#,
        r#"{"meta":{"n":-0.0,"big":123456789012345678901234567890,"tiny":1e-400}}"#,
        r#"{"meta":{"s":"\u0000\ud800"}}"#,
        r#"{"meta":{"":1,"\u0000":2,"~/":3}}"#,
        "{\"meta\":{\"k\":\"\u{feff}\u{202e}\"}}",
        "\u{feff}{}",
    ] {
        exercise(json.as_bytes());
    }
}

#[test]
fn invalid_utf8() {
    exercise(b"{\"data\":\"\xff\xfe\"}");
    exercise(b"\xff\xfe\x00\x00");
    exercise(b"{\"\xc3\x28\":1}");
}

/// JSON values built from the member names the specification gives a meaning.
fn jsonish() -> impl Strategy<Value = serde_json::Value> {
    let key = prop_oneof![
        Just("data"),
        Just("included"),
        Just("errors"),
        Just("meta"),
        Just("links"),
        Just("jsonapi"),
        Just("type"),
        Just("id"),
        Just("lid"),
        Just("attributes"),
        Just("relationships"),
        Just("self"),
        Just("related"),
        Just("href"),
        Just("source"),
        Just("atomic:operations"),
        Just("op"),
        Just("ref"),
        Just("@context"),
        Just("bad+name"),
        Just("author"),
        Just("title"),
    ];
    let leaf = prop_oneof![
        Just(serde_json::Value::Null),
        any::<bool>().prop_map(serde_json::Value::from),
        (0i64..4).prop_map(serde_json::Value::from),
        prop_oneof![
            Just("t"),
            Just("u"),
            Just("1"),
            Just("2"),
            Just("add"),
            Just("")
        ]
        .prop_map(serde_json::Value::from),
    ];
    leaf.prop_recursive(6, 96, 5, move |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..4).prop_map(serde_json::Value::Array),
            prop::collection::vec((key.clone(), inner), 0..5).prop_map(|entries| {
                serde_json::Value::Object(
                    entries
                        .into_iter()
                        .map(|(name, value)| (name.to_owned(), value))
                        .collect(),
                )
            }),
        ]
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn random_bytes(bytes in prop::collection::vec(any::<u8>(), 0..256)) {
        exercise(&bytes);
    }

    #[test]
    fn random_json_text(text in r#"[\[\]{}":,0-9a-z\\ ntfule.-]{0,96}"#) {
        exercise(text.as_bytes());
    }

    #[test]
    fn random_documents(value in jsonish()) {
        let json = serde_json::to_string(&value).unwrap();
        // Any JSON value is a lossless document.
        prop_assert!(lossless::Document::parse(&json).is_ok());
        exercise(json.as_bytes());
    }

    #[test]
    fn random_queries(query in r#"[a-z\[\]=&%+,.\-0-9A-F]{0,64}"#) {
        let _ = Query::parse(&query);
    }
}

/// Write the inputs of this file to `fuzz/corpus`, where the fuzzer starts from them.
///
/// Run with `cargo test --test robustness seed_fuzz_corpus -- --ignored`.
#[test]
#[ignore = "writes files; run it before fuzzing"]
fn seed_fuzz_corpus() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fuzz/corpus");
    let documents = MALFORMED.iter().copied().chain([SAMPLE]);
    for target in ["lossless", "typed"] {
        let dir = root.join(target);
        std::fs::create_dir_all(&dir).unwrap();
        for (i, json) in documents.clone().enumerate() {
            std::fs::write(dir.join(format!("seed-{i:02}.json")), json).unwrap();
        }
    }
    let dir = root.join("query");
    std::fs::create_dir_all(&dir).unwrap();
    let queries = [
        "include=author,comments.author&fields[articles]=title&sort=-created",
        "page[number]=2&page[size]=10&filter[tag]=rust&filter[a][b]=c",
        "fields%5Barticles%5D=title%2Cbody&q=a+b%20c",
    ];
    for (i, query) in queries.iter().enumerate() {
        std::fs::write(dir.join(format!("seed-{i:02}.txt")), query).unwrap();
    }
}
