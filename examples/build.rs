//! Build a compound document, check it and write it.
//!
//! Run with `cargo run --example build`.

use jsonapi_kit::prelude::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let author = Resource::builder("people", "9")
        .attr("firstName", "Dan")
        .attr("lastName", "Gebhardt")
        .link("self", "/people/9")
        .build()?;

    let article = Resource::builder("articles", "1")
        .attr("title", "JSON:API paints my bikeshed!")
        .to_one("author", author.identifier())
        .to_many("comments", [ResourceIdentifier::new("comments", "5")])
        .link("self", "/articles/1")
        .build()?;

    let comment = Resource::builder("comments", "5")
        .attr("body", "First!")
        .to_one("author", author.identifier())
        .build()?;

    // `build` validates: every included resource must be reachable from the
    // primary data, and no resource may appear twice.
    let document = Document::builder()
        .jsonapi(JsonApiObject::v1_1())
        .resource(article)
        .include(author)
        .include(comment)
        .link("self", "/articles/1?include=author,comments.author")
        .meta("generated", true)
        .build()?;

    println!("{}", document.to_json_pretty()?);

    // Follow relationships to the resources they name.
    let index = document.index();
    let article = document.resources().next().expect("there is an article");
    let author = index
        .related_one(article, "author")
        .expect("the author is included");
    println!("\nauthor: {:?}", author.attributes.get("firstName"));

    // A broken document is refused, with every problem listed.
    let stray = Resource::new("tags", "1");
    let report = Document::builder()
        .resource(Resource::new("articles", "2"))
        .include(stray)
        .build()
        .unwrap_err();
    for problem in report.errors() {
        println!("problem: {problem}");
    }
    Ok(())
}
