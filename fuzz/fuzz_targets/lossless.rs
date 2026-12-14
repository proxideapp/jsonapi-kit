//! Any bytes into the lossless model: parse, diagnose, resolve, edit, write.

#![no_main]

use jsonapi_kit::lossless::{Document, Value};
use jsonapi_kit::{Pointer, ValidationOptions};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(mut document) = Document::parse_slice(data) else {
        return;
    };

    let _ = document.diagnostics();
    let _ = document.diagnostics_with(ValidationOptions::strict());

    // What was parsed is written back and parses to the same thing.
    let json = document.to_json();
    let again = Document::parse(&json).expect("its own output parses");
    assert_eq!(again, document);

    let mut keys = Vec::new();
    let mut pointers = Vec::new();
    {
        let index = document.index();
        for resource in index.resources() {
            pointers.push(resource.pointer().clone());
            if let Some(key) = resource.key() {
                keys.push((key.resource_type.to_owned(), key.id.to_owned()));
                let _ = index.referrers(key);
            }
            for relationship in resource.relationships() {
                let _ = index.related(&relationship);
            }
        }
    }
    let _ = document.to_typed();

    for pointer in &pointers {
        let _ = document.set_attribute(pointer, "fuzzed", true);
        let _ = document.set_to_one(pointer, "one", Some(("t", "1")));
        let _ = document.add_to_many(pointer, "many", ("t", "2"));
        let _ = document.remove_from_to_many(pointer, "many", ("t", "2"));
    }
    if let Some((resource_type, id)) = keys.first() {
        let _ = document.rename_resource(resource_type, id, "renamed");
        let _ = document.remove_resource(resource_type, "renamed");
    }
    let _ = document.prune_included();
    let _ = document.add_included(Value::Null);
    let _ = document.set(&Pointer::from("/data/0/x"), 1);
    let _ = document.remove(&Pointer::from("/data/0"));
    let _ = document.diagnostics();
    let _ = document.to_json();
});
