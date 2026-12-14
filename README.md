# jsonapi-kit

[JSON:API](https://jsonapi.org) v1.1 documents: resources, `included`, errors, links, relationships.
A typed model for well-formed documents, and a lossless one for inspecting and editing whatever a server sent.
Depends only on `serde` / `serde_json`.
Transport-agnostic: no HTTP, no fetching.

## Installation

```toml
[dependencies]
jsonapi-kit = "1.0"
```

Optional `preserve-order`: [Cargo features](#cargo-features).

## Getting started

```rust
use jsonapi_kit::prelude::*;

fn main() {
    let author = Resource::builder("people", "9")
        .attr("firstName", "Dan")
        .link("self", "http://example.com/people/9")
        .build()
        .unwrap();

    let article = Resource::builder("articles", "1")
        .attr("title", "JSON:API paints my bikeshed!")
        .to_one("author", author.identifier())
        .to_many("comments", [ResourceIdentifier::new("comments", "5")])
        .build()
        .unwrap();

    let document = Document::builder()
        .jsonapi(JsonApiObject::v1_1())
        .resource(article)
        .include(author)
        .build()
        .unwrap();

    let json = document.to_json().unwrap();
    let parsed = Document::parse(&json).unwrap();

    let index = parsed.index();
    let article = &parsed.primary_resources()[0];
    let author = index.related_one(article, "author").unwrap();

    assert_eq!(author.attributes.get_as::<String>("firstName").unwrap(), "Dan");
}
```

Validation is separate from parse and reports everything at once:

```rust
let report = Document::parse(r#"{"included":[{"type":"people","id":"9"}]}"#)
    .unwrap()
    .validate()
    .unwrap_err();

for error in report.errors() {
    println!("{error}");
}

let response = report.into_document();
```

Tools that cannot choose their input use the lossless model, which takes any JSON, keeps all of it, and says what is wrong:

```rust
use jsonapi_kit::lossless::Document;

let mut document = Document::parse(r#"{"data":{"type":"articles","id":1,"attributes":{"price":1.10}}}"#).unwrap();

for problem in document.diagnostics() {
    println!("{problem}");    // expected string at /data/id, found number
}

document.set_attribute(&"/data".into(), "title", "Edited").unwrap();
assert!(document.to_json().contains("1.10"));
```

## Core concepts

| Concept              | Purpose                                                    |
| -------------------- | ---------------------------------------------------------- |
| `Document`           | `data`, `included`, `errors`, `meta`, `jsonapi`, `links`   |
| `PrimaryData`        | `Null` / `One` / `Many`                                    |
| `Resource`           | `type`, `id`/`lid`, attributes, relationships, links       |
| `ResourceIdentifier` | `{ type, id \| lid, meta? }`                               |
| `Relationship`       | `links`, `data`, `meta` (at least one)                     |
| `Linkage`            | `ToOneEmpty` / `ToOne` / `ToMany`                          |
| `ResourceIndex`      | Borrowed `(type, id)` over primary + `included`            |
| `ValidationReport`   | All violations with `Pointer`; converts to errors document |
| `Pointer`            | RFC 6901 JSON Pointer                                      |
| `IncludePaths`       | Parsed `include=` tree                                     |
| `Fieldsets`          | Parsed `fields[type]=`, applied in place                   |
| `Query`              | A whole query string: include, fields, sort, page, filter  |
| `JsonApiError`       | One problem + pointer                                      |
| `lossless::Document` | Any JSON, kept whole: diagnostics, resolution, edits       |
| `atomic::Operation`  | One operation of the Atomic Operations extension           |

## Guide map

- [architecture.md](docs/architecture.md) — two governing rules, module split
- [relationships.md](docs/relationships.md) — four-state `data`, to-one vs to-many
- [document.md](docs/document.md) — top-level document, primary data
- [building.md](docs/building.md) — builders, poisoning, constructors
- [validation.md](docs/validation.md) — rules, options, pointers
- [linkage-resolution.md](docs/linkage-resolution.md) — `ResourceIndex`, full linkage
- [query.md](docs/query.md) — `include` trees, sparse fieldsets, `sort`, `page`, `filter`
- [errors.md](docs/errors.md) — `JsonApiError`, `ValidationReport`, `ErrorObject`
- [lossless.md](docs/lossless.md) — the lossless model: diagnostics, resolution, edits
- [atomic.md](docs/atomic.md) — the Atomic Operations extension

Runnable examples are in [`examples/`](examples): `cargo run --example inspect`.

## Rust version

The crate builds on Rust 1.88 and later.

## Cargo features

- `preserve-order` — `serde_json/preserve_order` for free-form `meta`/`attributes`.

  **Workspace-wide:** Cargo unifies features, so this flips `serde_json::Map` to `IndexMap` for every crate in the build.
  Typed `links`/`relationships` keep order via `OrderedMap` without the feature.

Spec: [JSON:API v1.1](https://jsonapi.org/format/1.1/).
Pointers: [RFC 6901](https://datatracker.ietf.org/doc/html/rfc6901).
