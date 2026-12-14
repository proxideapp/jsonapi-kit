//! A request and a response of the Atomic Operations extension.
//!
//! Run with `cargo run --example atomic`.

use jsonapi_kit::atomic::{ATOMIC_EXT_URI, Operation, OperationRef, OperationResult};
use jsonapi_kit::prelude::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Create an author, and make it the author of an article, in one request.
    // The `lid` lets the second operation name what the first one creates.
    let author = Resource::local_builder("people", "new-author")
        .attr("name", "Dan")
        .build()?;
    let operations = [
        Operation::add(author),
        Operation::update_to_one(
            OperationRef::new("articles", "1").with_relationship("author"),
            Some(ResourceIdentifier::local("people", "new-author")),
        ),
        Operation::remove(OperationRef::new("comments", "5")),
    ];

    let mut request = Document::from_atomic_operations(&operations)?;
    request.jsonapi = Some(JsonApiObject::v1_1().with_ext(ATOMIC_EXT_URI));
    request.validate()?;
    println!("request:\n{}", request.to_json_pretty()?);

    // The response has one result for each operation, in order.
    let response = Document::from_atomic_results(&[
        OperationResult::resource(
            Resource::builder("people", "9")
                .attr("name", "Dan")
                .build()?,
        ),
        OperationResult::empty(),
        OperationResult::empty(),
    ])?;
    println!("\nresponse:\n{}", response.to_json_pretty()?);

    // Reading them back.
    let parsed = Document::parse(&request.to_json()?)?;
    if let Some(operations) = parsed.atomic_operations() {
        for operation in operations? {
            println!("{:?} {:?}", operation.op, operation.target);
        }
    }
    Ok(())
}
