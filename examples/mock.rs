//! Edit a captured response to make a mock of it.
//!
//! Run with `cargo run --example mock`.

use jsonapi_kit::Pointer;
use jsonapi_kit::lossless::{Document, Value};

const CAPTURED: &str = r#"{"data":{"type":"articles","id":"1","attributes":{"title":"Draft","views":10},"relationships":{"author":{"data":{"type":"people","id":"9"}},"tags":{"data":[{"type":"tags","id":"1"}]}}},"included":[{"type":"people","id":"9","attributes":{"name":"Dan"}},{"type":"tags","id":"1","attributes":{"label":"rust"}}]}"#;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut document = Document::parse(CAPTURED)?;
    let article = Pointer::from("/data");

    // Change attributes.
    document.set_attribute(&article, "title", "Published")?;
    document.set_attribute(&article, "views", 12_000)?;

    // Give the article another author, and include that author.
    let mut author = jsonapi_kit::lossless::Object::new();
    author.insert("type", "people");
    author.insert("id", "42");
    let mut attributes = jsonapi_kit::lossless::Object::new();
    attributes.insert("name", "Yehuda");
    author.insert("attributes", Value::Object(attributes));
    document.add_included(Value::Object(author))?;
    document.set_to_one(&article, "author", Some(("people", "42")))?;

    // The old author is no longer referred to. Drop what became unreachable,
    // so that the mock still has full linkage.
    let pruned = document.prune_included();
    println!("pruned {pruned} resource(s)");

    // Remove a resource, and every reference to it with it.
    let removed = document.remove_resource("tags", "1");
    println!(
        "removed {} resource(s), unlinked {} reference(s)",
        removed.resources.len(),
        removed.unlinked
    );

    // The result is still a valid document.
    document.validate()?;
    println!("{}", document.to_json_pretty());
    Ok(())
}
