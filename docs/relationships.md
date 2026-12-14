# Relationships

A relationship object is one named connection from a resource to others. The specification gives it three optional members — `links`, `data`, `meta` — and requires **at least one** to be present.

```rust
pub struct Relationship {
    pub links: Links,            // empty when absent
    pub data:  Option<Linkage>,  // see below
    pub meta:  Option<Meta>,
}
```

## The four states of `data`

This is the part a naive model gets wrong. JSON:API distinguishes four states where a plain `Option<T>` has only two:

| JSON            | Rust                            | Means                                          |
| --------------- | ------------------------------- | ---------------------------------------------- |
| member absent   | `None`                          | "I'm not telling you about this relationship"  |
| `"data": null`  | `Some(Linkage::ToOneEmpty)`     | "This singular relationship points at nothing" |
| `"data": {…}`   | `Some(Linkage::ToOne(_))`       | "This points at exactly that resource"         |
| `"data": []`    | `Some(Linkage::ToMany(vec![]))` | "This collection has no members"               |
| `"data": [{…}]` | `Some(Linkage::ToMany(_))`      | "This collection has these members"            |

Two distinctions matter and are both preserved at the type level:

**Absent is not null.** A response that omits `data` is saying nothing about the relationship — the client must follow the `related` link to find out. A response with `"data": null` is asserting the relationship is empty. Collapsing these turns "unknown" into "known to be empty", which is a correctness bug in any client that caches.

**An empty to-many is not an empty to-one.** `[]` and `null` are different values with different meanings, and `Linkage::ToMany(vec![])` and `Linkage::ToOneEmpty` are different variants. No downstream code can confuse them.

```rust
assert_ne!(Linkage::ToMany(vec![]), Linkage::ToOneEmpty);
```

## Building relationships

The four states are a **method choice**, not a data choice — there is no way to spell the ambiguous thing:

```rust
Relationship::to_one(ResourceIdentifier::new("people", "9"))  // "data": {…}
Relationship::to_one_empty()                                  // "data": null
Relationship::to_many([])                                     // "data": []
Relationship::to_many([ResourceIdentifier::new("tags", "1")]) // "data": [{…}]
Relationship::links_only(links)                               // no "data" at all
Relationship::meta_only(meta)                                 // no "data" at all
```

Every one of those satisfies the at-least-one-of rule. `Relationship::default()` does not — `is_empty()` reports it, and `validate()` rejects it.

Links and meta compose onto any of them:

```rust
let relationship = Relationship::to_one(ResourceIdentifier::new("people", "9"))
    .with_link("self", "http://example.com/articles/1/relationships/author")
    .with_link("related", "http://example.com/articles/1/author")
    .with_meta(Meta::of("updated", "2026-08-16"));
```

Or through `ResourceBuilder`, which is usually what you want:

```rust
Resource::builder("articles", "1")
    .to_one("author", ResourceIdentifier::new("people", "9"))
    .to_one_empty("editor")
    .to_many("comments", [ResourceIdentifier::new("comments", "5")])
    .build()?;
```

## Reading them back

`Linkage::identifiers()` is the single traversal point — it yields none, one, or many, so the three states cannot drift apart in downstream code:

```rust
for identifier in relationship.identifiers() {
    println!("{}:{}", identifier.resource_type, identifier.any_id().unwrap_or(""));
}
```

Shape-specific accessors answer only for their own shape:

```rust
linkage.is_to_one();     // true for ToOneEmpty and ToOne
linkage.is_to_many();    // true for ToMany, including the empty case
linkage.as_to_one();     // Some only for ToOne
linkage.as_to_many();    // Some only for ToMany
linkage.is_empty();      // true for ToOneEmpty and an empty ToMany
```

To go from linkage to the actual resources, see [linkage-resolution.md](./linkage-resolution.md).

## How the four states survive serde

Derive alone cannot do this, and `#[serde(untagged)]` actively cannot: it buffers the subtree into serde's private `Content` type, loses `serde_json`'s line/column reporting, and resolves `Option` _before_ the enum sees the value — so `null` and absent become indistinguishable.

Instead `src/de.rs` holds one hand-written visitor, shared by `Linkage` and `PrimaryData`:

- `#[serde(default)]` supplies `None` when the member is absent.
- `deserialize_with` runs only when the key exists, and unconditionally wraps in `Some` — so reaching it at all proves the member was present. JSON `null` lands on `visit_unit`, giving `Some(ToOneEmpty)`.
- To-one versus to-many is decided purely structurally, by `visit_map` versus `visit_seq`. Never by a name, a schema, or a hint.
- Serialization mirrors it exactly: `skip_serializing_if = "Option::is_none"` drops the absent case, and a hand-written `Serialize` emits `serialize_none()` for `ToOneEmpty`.

The visitor implements `visit_none` and `visit_some` alongside `visit_unit`, because `Document`'s `#[serde(flatten)]` routes sibling members through serde's `ContentDeserializer`, which represents JSON null on a different path. Both paths must land on the same value, and `tests/document_tests.rs` locks that down.

## Relationship names

Relationship names are member names, so they follow the specification's character rules, and they **share a namespace with attributes** — the same name cannot appear in both. Neither may be `type` or `id`. All three rules are checked by `validate()`, not at parse time, so a malformed document can still be inspected and reported on. See [validation.md](./validation.md).

## Related

- [linkage-resolution.md](./linkage-resolution.md) — turning identifiers into resources
- [document.md](./document.md) — the same four-state model at the top level
- [validation.md](./validation.md) — the rules relationships must satisfy
