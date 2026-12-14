//! Read the query string of a request, and apply it to a document.
//!
//! Run with `cargo run --example query`.

use jsonapi_kit::Query;
use jsonapi_kit::prelude::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let query = Query::parse(
        "?include=author&fields[articles]=title,author&fields[people]=name&sort=-created,title&page[number]=2&page[size]=10&filter[tag]=rust&debug=1",
    )?;

    if let Some(include) = &query.include {
        println!("include author: {}", include.contains("author"));
    }
    if let Some(sort) = &query.sort {
        for field in sort.fields() {
            let order = if field.descending {
                "descending"
            } else {
                "ascending"
            };
            println!("sort by {} {order}", field.path);
        }
    }
    println!(
        "page {:?} of size {:?}",
        query.page.number(),
        query.page.size()
    );
    println!("filter[tag] = {:?}", query.filter.get(&["tag"]));
    // A name of only lower-case letters is reserved by the specification.
    println!("reserved but unknown: {:?}", query.reserved_unknown());

    // Sparse fieldsets remove the fields the client did not ask for.
    let mut document = Document::parse(
        r#"{"data":{"type":"articles","id":"1","attributes":{"title":"T","body":"B"},"relationships":{"author":{"data":{"type":"people","id":"9"}}}},"included":[{"type":"people","id":"9","attributes":{"name":"Dan","email":"dan@example.com"}}]}"#,
    )?;
    document.apply_fieldsets(&query.fields);
    println!("{}", document.to_json_pretty()?);
    Ok(())
}
