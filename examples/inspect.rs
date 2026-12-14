//! Read a response that breaks the specification, as a proxy has to.
//!
//! The typed `Document` refuses this response.
//! The lossless one takes it, says what is wrong and where, and still lets
//! its relationships be followed.
//!
//! Run with `cargo run --example inspect`.

use jsonapi_kit::lossless::{Document, LinkageRef};

const RESPONSE: &str = r#"{
  "data": [{
    "type": "articles",
    "id": 1,
    "attributes": {"title": "Rails is Omakase", "price": 12.50},
    "relationships": {
      "author": {"data": {"type": "people", "id": "9"}},
      "comments": {"data": [{"type": "comments", "id": "5"}, {"type": "comments", "id": "12"}]},
      "editor": {"data": null}
    }
  }],
  "included": [
    {"type": "people", "id": "9", "attributes": {"name": "Dan", "type": "admin"}},
    {"type": "comments", "id": "5", "attributes": {"body": "First!"}},
    {"type": "tags", "id": "1"}
  ],
  "customTopLevel": true
}"#;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    assert!(jsonapi_kit::Document::parse(RESPONSE).is_err());

    let document = Document::parse(RESPONSE)?;

    println!("problems:");
    for problem in document.diagnostics() {
        println!("  {problem}");
    }

    println!("\nresources:");
    let index = document.index();
    for resource in index.resources() {
        println!(
            "  {} {} at {}",
            resource.resource_type().unwrap_or("?"),
            resource.id().unwrap_or("(no string id)"),
            resource.pointer()
        );
        for relationship in resource.relationships() {
            match relationship.linkage() {
                LinkageRef::Null => println!("    {} -> nothing", relationship.name()),
                LinkageRef::Absent => println!("    {} -> not given", relationship.name()),
                _ => {
                    for related in index.related(&relationship) {
                        let target = related.identifier;
                        println!(
                            "    {} -> {} {} ({})",
                            relationship.name(),
                            target.resource_type().unwrap_or("?"),
                            target.id().unwrap_or("?"),
                            if related.resource.is_some() {
                                "included"
                            } else {
                                "not in the document"
                            }
                        );
                    }
                }
            }
        }
    }

    // Nothing was lost: the member the specification does not know is still
    // there, and `12.50` is still `12.50`.
    let written = document.to_json();
    assert!(written.contains(r#""customTopLevel":true"#));
    assert!(written.contains("12.50"));
    Ok(())
}
