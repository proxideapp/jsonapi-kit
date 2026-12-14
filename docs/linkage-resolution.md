# Linkage resolution

A compound document carries related resources in `included`, so a client can walk `article → author → employer` without further requests. `ResourceIndex` is what does the walking.

## Building an index

```rust
let document = Document::parse(json)?;
let index = document.index();   // or ResourceIndex::new(&document)
```

The index **borrows** the document. A document is parsed once and read many times; forcing `Rc` or clones on every lookup to dodge a lifetime the caller already holds would be a poor trade. Consequently the index cannot outlive the document.

Primary data is indexed alongside `included`, so a self-referential relationship (`article.relationships.canonical -> articles/1`) resolves too.

## Looking things up

```rust
index.get("people", "9");                    // by type + server id
index.get_local("people", "tmp-1");          // by type + client-generated lid
index.resolve(&identifier);                  // follows the identifier's id kind
index.related(relationship);                 // every target, in linkage order
index.try_related(relationship)?;            // same, but errors on the first miss
index.related_by_name(&resource, "author");  // Option<Vec<&Resource>>
index.related_one(&resource, "author");      // Option<&Resource>, to-one only
```

`related` **skips** identifiers the document does not contain, because a sparse compound document is legal. When a missing target should be an error, use `try_related`, which fails on the first unresolvable identifier with a `DanglingLinkage` error.

```rust
let article = &document.primary_resources()[0];

// Two comments referenced, only one included.
let comments = index.related_by_name(article, "comments").unwrap();
assert_eq!(comments.len(), 1);

assert!(index.try_related(article.relationship("comments").unwrap()).is_err());
```

## Ids and lids never collide

`id: "1"` and `lid: "1"` denote different resources — `lid` is a client-generated local id used to reference a resource before the server assigns one. The index keeps two separate maps, so the two can coexist:

```rust
index.get("people", "1");        // the server-identified one
index.get_local("people", "1");  // the client-identified one
```

`ResourceIdentifier` equality agrees: `ResourceIdentifier::new("people", "9") != ResourceIdentifier::local("people", "9")`. Equality also **ignores `meta`** — two identifiers with the same type and id denote the same resource regardless of what meta rides along.

## Why the index is shaped the way it is

```rust
ids:  HashMap<&'doc str, HashMap<&'doc str, &'doc Resource>>,
lids: HashMap<&'doc str, HashMap<&'doc str, &'doc Resource>>,
```

The two levels are not stylistic. A flat `HashMap<(String, String), _>` or `HashMap<ResourceKey<'doc>, _>` cannot be queried with a shorter-lived `&str`, because `Borrow` is not implemented for tuples or for lifetime-shortened keys. `HashMap<&'doc str, _>::get(&str)` works because `&'doc str: Borrow<str>`, which is what makes lookup allocation-free from ordinary string arguments.

## Full linkage

Whether a compound document is _complete_ — every included resource reachable from the primary data — is a validation question, not an index one. See [validation.md](./validation.md#full-linkage-is-a-traversal-not-a-set-check).

## Related

- [relationships.md](./relationships.md) — the linkage being resolved
- [validation.md](./validation.md) — compound-document rules
- [query.md](./query.md) — deciding what to include in the first place
