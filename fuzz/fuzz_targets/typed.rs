//! Any bytes into the typed model: parse, validate, resolve, write.

#![no_main]

use jsonapi_kit::{Document, ValidationOptions};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(document) = Document::parse_slice(data) else {
        return;
    };

    let _ = document.validate();
    let _ = document.validate_with(ValidationOptions::strict());
    let _ = document.atomic_operations();
    let _ = document.atomic_results();

    let index = document.index();
    for resource in document.resources() {
        for (name, _) in resource.relationships.iter() {
            let _ = index.related_by_name(resource, name);
        }
    }

    // What was parsed is written back and parses to the same thing.
    let json = document.to_json().expect("a parsed document serializes");
    let again = Document::parse(&json).expect("its own output parses");
    assert_eq!(again, document);
});
