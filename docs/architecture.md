# Architecture

Two rules govern everything in this crate.

## 1. Parsing is permissive; validation is strict

`Document::parse` enforces JSON syntax and member _shape_ only. It will happily give you a document with `data` and `errors` both present, a resource with neither `id` nor `lid`, and an orphaned `included` entry.

Every rule the specification states with MUST belongs to `Document::validate`.

This split is deliberate. Rejecting at parse time would mean:

- you cannot inspect a malformed document to work out what a client meant;
- the failure arrives as a serde error string rather than a structured problem;
- and, decisively, you lose the location — serde reports "line 4, column 12", not "the `type` member of the second included resource".

So parsing answers _"is this JSON in the right shape?"_ and validation answers _"is this a legal JSON:API document?"_, and the second one is where the useful diagnostics live.

`validate()` **collects** rather than failing fast. JSON:API's own error model is an `errors` array; a client posting a malformed document wants every problem in one response, not a game of whack-a-mole. Returning a single error would throw away most of the value of putting pointers in the errors at all.

## 2. Every location-bearing error carries a JSON Pointer

`JsonApiError` variants that refer to somewhere in a document carry a `Pointer` — RFC 6901, the same representation the specification itself uses for `error.source.pointer`. A `ValidationReport` therefore converts directly into a wire-ready errors document:

```rust
let response = document.validate().unwrap_err().into_document();
```

Pointers are **threaded down the recursion**, not accumulated in a mutable path stack:

```
Validator::document(doc)
  -> resource(r,   &root.child("data").index(i))
    -> relationship(rel, &at.child("relationships").child(name))
      -> identifier(id,  &at.child("data").index(j))
```

So a fault inside `/data/relationships/author/data/0/type` is reported at exactly that pointer, because the pointer was assembled by the same recursion that reached the value. There is no way for the pointer and the value to disagree, and no ambiguity about what a numeric segment means.

Cost: one `String` allocation per nesting level, paid only on the validation pass. Parsing never builds a pointer.

## Module layout

The crate is a **facade** — every module is private, and the whole public API is re-exported flat from `lib.rs`. The file split reflects size, not the user's mental model; nobody thinks `jsonapi::linkage::Linkage`, they think `Linkage`.

| Module         | Role                                                                     |
| -------------- | ------------------------------------------------------------------------ |
| `pointer`      | `Pointer` — RFC 6901 construction and escaping                           |
| `error`        | `JsonApiError` and the three reason enums                                |
| `meta`         | `Meta` and `Attributes`, transparent newtypes over `serde_json::Map`     |
| `ordered_map`  | `OrderedMap<V>` — order-preserving string map, no dependency             |
| `identifier`   | `ResourceIdentifier`, `ResourceKey`, `IdKind`                            |
| `link`         | `Link`, `LinkObject`, `HrefLang`, `Links`                                |
| `jsonapi`      | `JsonApiObject`                                                          |
| `error_object` | `ErrorObject`, `ErrorSource`                                             |
| **`de`**       | The shared null/one/many visitor — every four-state guarantee rests here |
| `linkage`      | `Linkage` and its hand-written `Serialize`                               |
| `relationship` | `Relationship`, `Relationships`                                          |
| `resource`     | `Resource`                                                               |
| **`document`** | `Document`, `PrimaryData`, parse/serialize entry points                  |
| **`validate`** | The pointer-carrying walk, member names, compound-document checks        |
| `index`        | `ResourceIndex` — borrowed `(type, id)` lookup                           |
| `builder`      | `DocumentBuilder`, `ResourceBuilder`, `ErrorObjectBuilder`               |
| `query`        | `IncludePaths`, `Fieldsets`, `Sort`, `Page`, `Filter`, `Query`           |
| `atomic`       | The Atomic Operations extension                                          |
| `lossless`     | A second model that keeps any JSON whole ([lossless.md](./lossless.md))  |

## Ordering, in three layers

1. **Typed maps** (`links`, `relationships`) use `OrderedMap<V>`, a `Vec<(String, V)>` with hand-written map serde. Order is preserved unconditionally, with no feature and no dependency. A linear scan over a contiguous `Vec` beats a `BTreeMap`'s pointer chasing at the single-digit sizes these maps actually reach. Equality is order-sensitive — that is the point.
2. **Free-form maps** (`meta`, `attributes`, `Document::unknown`) are `serde_json::Map`, whose ordering is `serde_json`'s business.
3. The non-default **`preserve-order`** feature covers case 2 only, and carries a build-wide blast radius. See the [README](../README.md#cargo-features).

## Unknown members: an asymmetry

`Document` captures undefined top-level members via `#[serde(flatten)]`, so extension documents (`atomic:operations`) round-trip unchanged. `Resource` and `Relationship` deliberately do **not** — the `Content` buffering cost is then paid once per document rather than once per resource, and top-level extension members are the real-world case. A member the specification does not define inside a resource is dropped on round-trip.

## Deviations from workspace convention

- **A `[features]` section**, where most crates have none. Non-default, so `cargo build` is unchanged.
- **A `proptest` dev-dependency**. It guards the hand-written linkage serde, the one mechanism where wire form and Rust form can silently diverge across a state space too large to enumerate.
- **`JsonApiError` does not implement `source()`** for its wrapped `serde_json::Error`. `serde_json::Error` is neither `Clone` nor `PartialEq`, and `ValidationReport` must collect these into a `Vec` and compare them. `message` + `line` + `column` preserve what the chain would have told you.
- **Derive-based serde**, which no other `src/` file in the workspace uses. Unavoidable — JSON:API _is_ a serialization format — but worth knowing before you open the source.

## Related

- [relationships.md](./relationships.md) — the four-state model in detail
- [validation.md](./validation.md) — every rule, and the options that tune them
