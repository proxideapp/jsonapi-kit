# Building documents

Two rules hold throughout the builder API:

> **Every `build()` returns a `Result`. Every plain constructor is infallible.**

Chained setters cannot return errors without wrecking ergonomics, and the interesting invariants — `data` xor `errors`, full linkage, member-name legality — are only decidable once everything has been set. So validation happens at `build()`, and the plain constructors cover the cases that genuinely cannot fail.

## ResourceBuilder

```rust
let article = Resource::builder("articles", "1")
    .attr("title", "JSON:API paints my bikeshed!")
    .attr("wordCount", 1_200)
    .to_one("author", ResourceIdentifier::new("people", "9"))
    .to_one_empty("editor")
    .to_many("comments", [ResourceIdentifier::new("comments", "5")])
    .link("self", "http://example.com/articles/1")
    .meta("draft", false)
    .build()?;
```

Type and id are taken up front, so the common case cannot omit them. `Resource::local_builder("articles", "tmp-1")` does the same with a client-generated `lid`.

The four linkage states are a **method choice**, not a data choice — there is no way to write the ambiguous thing:

| Method                    | Wire form       |
| ------------------------- | --------------- |
| `.to_one(name, target)`   | `"data": {…}`   |
| `.to_one_empty(name)`     | `"data": null`  |
| `.to_many(name, [])`      | `"data": []`    |
| `.to_many(name, targets)` | `"data": [{…}]` |

For a relationship with links or meta and no linkage, build it directly and pass it through `.relationship(name, …)`:

```rust
.relationship(
    "author",
    Relationship::links_only(links).with_meta(Meta::of("count", 1)),
)
```

## Poisoning

`attr` serializes its value, which can fail — a map with non-string keys cannot become a JSON object. Rather than break the chain, the failure **poisons** the builder and surfaces at `build()`:

```rust
let report = Resource::builder("articles", "1")
    .attr("broken", HashMap::from([(vec![1u8, 2], "value")]))
    .build()
    .unwrap_err();

assert!(matches!(report.errors()[0], JsonApiError::Serialize { .. }));
assert_eq!(report.errors()[0].pointer().unwrap().as_str(), "/attributes/broken");
```

Only the first serialization failure is retained, and the pointer names the attribute that caused it.

## DocumentBuilder

```rust
let document = Document::builder()
    .jsonapi(JsonApiObject::v1_1())
    .resource(article)
    .include(author)
    .link("self", "http://example.com/articles")
    .meta("total", 1)
    .build()?;
```

| Method                          | Sets                                     |
| ------------------------------- | ---------------------------------------- |
| `.resource(r)`                  | `data` to one resource                   |
| `.resources(rs)`                | `data` to an array                       |
| `.identifier(id)`               | `data` to one resource identifier        |
| `.identifiers(ids)`             | `data` to an array of identifiers        |
| `.no_data()`                    | `data` to `null`                         |
| `.data(x)`                      | `data` from anything `Into<PrimaryData>` |
| `.error(e)` / `.errors(es)`     | appends to `errors`                      |
| `.include(r)` / `.includes(rs)` | appends to `included`                    |
| `.link` / `.meta` / `.jsonapi`  | the corresponding top-level members      |
| `.extension(name, value)`       | a top-level member outside the base spec |

`build()` runs the full document validation, so an orphaned include is caught here rather than by the client:

```rust
Document::builder()
    .resource(Resource::new("articles", "1"))
    .include(Resource::new("people", "9"))   // referenced by nothing
    .build()
    .unwrap_err();
```

## Escaping validation

Two ways, both explicit:

```rust
.validation(ValidationOptions::permissive())  // tune which rules apply
.build_unchecked()                            // skip validation entirely
```

`build_unchecked` returns the value directly rather than a `Result`. It is the right tool for tests and for deliberately constructing an invalid document to check error handling.

## ErrorObjectBuilder

Infallible — every member is optional and nothing is serialized, so `build()` returns the value directly:

```rust
let error = ErrorObject::builder()
    .status("422")
    .code("invalid-title")
    .title("Invalid Attribute")
    .detail("Title must contain at least one character.")
    .pointer("/data/attributes/title")
    .build();

let document = Document::builder().error(error).build()?;
```

`.pointer()`, `.parameter()`, and `.header()` all write into the same `source` object and compose freely.

## Infallible constructors

When nothing can fail, skip the builder:

```rust
Resource::new("articles", "1")
Resource::local("articles", "tmp-1")
Relationship::to_one(identifier)
Relationship::to_one_empty()
Relationship::to_many(identifiers)
Document::from_resource(resource)
Document::from_errors(errors)
Document::from_meta(meta)
Document::empty()
Meta::of("key", value)
```

## Related

- [relationships.md](./relationships.md) — what the linkage methods produce
- [validation.md](./validation.md) — what `build()` checks
- [errors.md](./errors.md) — reading a `ValidationReport`
