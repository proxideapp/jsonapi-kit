# Validation

`Document::validate` checks every rule the specification states with MUST, and **collects all of them** rather than stopping at the first.

```rust
match document.validate() {
    Ok(())      => { /* spec-conformant */ }
    Err(report) => {
        for error in report.errors() {
            println!("{} at {}", error, error.pointer().unwrap());
        }
        // Or hand the whole thing back to the client:
        let response = report.into_document();
    }
}
```

## Why collect rather than fail fast

JSON:API's own error model is an `errors` **array**. A client that posts a malformed document wants every problem in one response, not a round trip per fault. Failing fast would also waste most of the value of attaching pointers in the first place.

`ValidationReport::into_document()` closes the loop: the report becomes a spec-conformant errors document, with each `JsonApiError` mapped to an `ErrorObject` carrying `status`, `title`, `detail`, and `source.pointer`.

## The rules checked

**Document structure**

| Rule                                                 | Error                                                |
| ---------------------------------------------------- | ---------------------------------------------------- |
| `data` and `errors` must not coexist                 | `MutuallyExclusive { first: "data", … }`             |
| At least one of `data`, `errors`, `meta` is required | `MissingOneOf { members: ["data","errors","meta"] }` |
| `included` must not appear without `data`            | `MissingMember { member: "data" }` at `/included`    |
| `errors` and `included` must not coexist             | `MutuallyExclusive { first: "errors", … }`           |
| Undefined top-level members                          | `UnknownMember` (extension members are allowed)      |

A document of the [Atomic Operations](./atomic.md) extension has `atomic:operations` or `atomic:results` in place of the three, and its operations are checked too.

**Identity**

| Rule                                  | Error                                           |
| ------------------------------------- | ----------------------------------------------- |
| Exactly one of `id` and `lid`         | `InvalidIdentifier { reason: NoId \| BothIds }` |
| `type` must be present                | `MissingMember { member: "type" }`              |
| No two resources share a `(type, id)` | `DuplicateResource`                             |

`allow_missing_id` lets a primary resource go without both, for the document of a request that creates a resource.

**Relationships**

| Rule                                    | Error                                               |
| --------------------------------------- | --------------------------------------------------- |
| At least one of `links`, `data`, `meta` | `MissingOneOf { members: ["links","data","meta"] }` |

**Member names**

| Rule                                                             | Error                                                       |
| ---------------------------------------------------------------- | ----------------------------------------------------------- |
| Non-empty, permitted characters only                             | `InvalidMemberName { reason: Empty \| ForbiddenCharacter }` |
| `-`, `_`, and space may not start or end a name                  | `InvalidMemberName { reason: BadBoundary }`                 |
| `type` and `id` are reserved inside `attributes`/`relationships` | `ReservedMemberName { reason: ReservedByResource }`         |
| A name may not appear in both `attributes` and `relationships`   | `ReservedMemberName { reason: SharedNamespaceCollision }`   |

The character rules apply to **all** member names in a document, so the walk recurses into nested `attributes` and `meta` objects — and through arrays — extending the pointer as it descends:

```
/data/attributes/config/items/1/bad+name
```

A member whose name starts with `@` is an [@-member](https://jsonapi.org/format/1.1/#document-member-names-at-members), such as `@context` of JSON-LD.
The specification has processors ignore them, so no rule applies to one or to anything inside it.

**Compound documents**

| Rule                                                  | Error                 | Default |
| ----------------------------------------------------- | --------------------- | ------- |
| Every `included` resource reachable from primary data | `UnreferencedInclude` | on      |
| Every linkage target present in the document          | `DanglingLinkage`     | **off** |

## Full linkage is a traversal, not a set check

Reachability is computed by breadth-first search: seed from the primary data's own identifiers and their linkage, then follow each included resource's linkage in turn.

This is **stricter than the specification's literal wording**. The spec requires every included resource to be "identified by at least one resource identifier object in the same document" — which a mutually-referencing island satisfies:

```
data:     articles/1  (links to nothing)
included: things/b -> things/c
          things/c -> things/b
```

Each of `b` and `c` _is_ identified by an identifier object in the document, so a set-membership check passes it. But neither is reachable from the primary data, which makes them exactly the orphans the full-linkage requirement exists to forbid. The BFS reports both. The behaviour is locked down by `cycle_island_is_not_fully_linked` in `tests/validate_tests.rs`.

Note the two checks run in opposite directions:

- **Full linkage** (on by default) — nothing in `included` may be unreachable. This is a MUST.
- **Resolvable linkage** (off by default) — nothing may be referenced without being included. This is _not_ a rule; referencing `comments:5` without including it is a legal **sparse compound document**.

## Tuning

```rust
pub struct ValidationOptions {
    pub full_linkage: bool,               // default true
    pub require_resolvable_linkage: bool, // default false
    pub member_names: bool,               // default true
    pub reserved_names: bool,             // default true
    pub unknown_members: bool,            // default true
    pub allow_missing_id: bool,           // default false
}
```

```rust
document.validate_with(ValidationOptions::strict())?;      // everything, incl. resolvable linkage
document.validate_with(ValidationOptions::permissive())?;  // nothing
document.validate_with(ValidationOptions {
    require_resolvable_linkage: true,
    ..ValidationOptions::default()
})?;
```

## Validating a resource alone

Document-level rules need a whole document, but a resource's own rules do not:

```rust
resource.validate()?;
resource.validate_with(options)?;
```

Pointers are then relative to the resource — `/type`, not `/data/type`. This is what `ResourceBuilder::build()` calls.

## Documents that do not parse

A document with a member of the wrong type, such as `"id": 1`, does not parse as a typed `Document`, so it never reaches `validate`.
`lossless::Document` parses it, and its validator reports the same rules plus `UnexpectedType`, `MissingMember` and `DuplicateMember` for the problems of shape.
See [lossless.md](./lossless.md).

## Related

- [lossless.md](./lossless.md) — diagnostics for documents that do not parse

- [errors.md](./errors.md) — `JsonApiError` and `ValidationReport` in detail
- [linkage-resolution.md](./linkage-resolution.md) — compound documents
- [architecture.md](./architecture.md) — why pointers are threaded rather than stacked
