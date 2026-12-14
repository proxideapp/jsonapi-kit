# The document

`Document` is the top level of every JSON:API request and response body.

```rust
pub struct Document {
    pub data:     Option<PrimaryData>,
    pub included: Option<Vec<Resource>>,
    pub errors:   Option<Vec<ErrorObject>>,
    pub meta:     Option<Meta>,
    pub jsonapi:  Option<JsonApiObject>,
    pub links:    Links,
    pub unknown:  serde_json::Map<String, serde_json::Value>,
}
```

## Parsing and serializing

```rust
let document = Document::parse(json)?;              // &str
let document = Document::parse_slice(bytes)?;       // &[u8]
let document = Document::parse_validated(json)?;    // parse, then validate

let json = document.to_json()?;
let json = document.to_json_pretty()?;
```

`parse` enforces syntax and shape only. Everything semantic lives in `validate` — see [validation.md](./validation.md).

## Primary data has four states too

Exactly as with relationship linkage, `Option<PrimaryData>` covers four states:

| JSON            | Rust                              |
| --------------- | --------------------------------- |
| member absent   | `None`                            |
| `"data": null`  | `Some(PrimaryData::Null)`         |
| `"data": {…}`   | `Some(PrimaryData::One(_))`       |
| `"data": []`    | `Some(PrimaryData::Many(vec![]))` |
| `"data": [{…}]` | `Some(PrimaryData::Many(_))`      |

An errors document has no `data` at all (`None`); a request for a single resource that doesn't exist returns `"data": null` (`Some(Null)`).

`resources()` flattens the three data-bearing states into a slice with no allocation:

```rust
match document.data {
    Some(PrimaryData::Null)      => &[],
    Some(PrimaryData::One(ref r)) => std::slice::from_ref(r),
    Some(PrimaryData::Many(ref v)) => v,
    None => &[],
}
// ...which is what `document.primary_resources()` does for you.
```

## Resources versus identifiers

A primary-data endpoint (`/articles/1`) returns full resource objects. A relationship endpoint (`/articles/1/relationships/author`) returns bare **resource identifiers**.

The JSON alone cannot tell them apart — a resource identifier object is a structural subset of a resource object, so `{"type":"people","id":"9"}` is a valid instance of both. Both therefore parse into `PrimaryData`, and you ask which one you got:

```rust
let data = document.data.as_ref().unwrap();

data.is_identifier_shaped();   // true when nothing carries attributes/relationships/links
data.as_identifiers();         // Some(Vec<ResourceIdentifier>) only when identifier-shaped
data.identifiers();            // identifiers for every primary resource, whatever the shape
```

Building the identifier form:

```rust
Document::builder()
    .identifiers([
        ResourceIdentifier::new("comments", "5"),
        ResourceIdentifier::new("comments", "12"),
    ])
    .build()?;
// -> {"data":[{"type":"comments","id":"5"},{"type":"comments","id":"12"}]}
```

## Constructors

Infallible, for the cases that cannot fail:

```rust
Document::from_resource(resource)     // data: one resource
Document::from_resources(resources)   // data: an array
Document::empty()                     // data: null
Document::from_errors(errors)         // an errors document
Document::from_meta(meta)             // a meta-only document
Document::default()                   // everything absent — not valid on its own
```

For anything more, use `Document::builder()` — see [building.md](./building.md).

## Reading a document

```rust
document.primary_resources()   // &[Resource] — empty when `data` is absent or null
document.included_resources()  // &[Resource] — empty when `included` is absent
document.resources()           // iterator over both, primary first
document.is_error()            // true when `errors` is present and non-empty
document.index()               // a ResourceIndex over both
```

## Extension members

Top-level members the base specification does not define are captured in `unknown` and round-trip unchanged, which is what makes extension documents usable:

```rust
let document = Document::parse(
    r#"{"data":null,"atomic:operations":[{"op":"add"}]}"#
)?;

assert!(document.unknown.contains_key("atomic:operations"));
assert_eq!(document.to_json()?, r#"{"data":null,"atomic:operations":[{"op":"add"}]}"#);
```

`validate()` accepts any member with an extension namespace prefix (`name:member`) and reports anything else as `UnknownMember`.

Note the asymmetry: `Resource` and `Relationship` do **not** capture undefined members, and drop them on round-trip. See [architecture.md](./architecture.md#unknown-members-an-asymmetry).

## Related

- [relationships.md](./relationships.md) — the same four-state model, one level down
- [validation.md](./validation.md) — the document-level rules
- [building.md](./building.md) — `DocumentBuilder`
