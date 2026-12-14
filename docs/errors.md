# Errors

Three types, at three levels:

| Type               | Is                                                            |
| ------------------ | ------------------------------------------------------------- |
| `JsonApiError`     | One problem this crate found                                  |
| `ValidationReport` | Every problem found in one document                           |
| `ErrorObject`      | The **wire format** — a member of a document's `errors` array |

The first two are the crate talking to you; the third is your server talking to a client. `From<&JsonApiError> for ErrorObject` bridges them.

## JsonApiError

```rust
pub enum JsonApiError {
    Json { message, line, column },              // not well-formed JSON
    UnexpectedType { pointer, expected, found },
    MissingMember { pointer, member },
    MutuallyExclusive { pointer, first, second },
    MissingOneOf { pointer, members },
    InvalidMemberName { pointer, name, reason },
    ReservedMemberName { pointer, name, reason },
    InvalidIdentifier { pointer, reason },
    UnknownMember { pointer, name },
    DuplicateResource { pointer, resource_type, id },
    UnreferencedInclude { pointer, resource_type, id },
    DanglingLinkage { pointer, resource_type, id },
    DuplicateMember { pointer, name },           // lossless: a name given twice
    NotFound { pointer },                        // lossless: an edit found no target
    Serialize { pointer, message },
    InvalidQuery { parameter, message },
}
```

Every variant that refers to a place in a document carries a `Pointer`:

```rust
error.pointer()   // Option<&Pointer> — None for Json and InvalidQuery
```

`Json` describes input that never became a document (so it reports line and column instead), and `InvalidQuery` describes a query parameter rather than a body.

Three reason enums explain the "why" without multiplying variants:

```rust
enum MemberNameError    { Empty, ForbiddenCharacter(char), BadBoundary(char) }
enum ReservedNameError  { ReservedByResource, SharedNamespaceCollision }
enum IdentifierError    { NoId, BothIds }
```

### No `source()` chain

`JsonApiError` does not implement `Error::source()` for the `serde_json::Error` it wraps. The reason: `serde_json::Error` is neither `Clone` nor `PartialEq`, and `ValidationReport` has to collect these into a `Vec` and compare them in tests. Keeping `Clone + PartialEq + Eq` on the error type is worth more than the chain, and `message` + `line` + `column` preserve everything the source would have reported.

`From<serde_json::Error>` is still implemented, so `?` works.

## ValidationReport

```rust
report.is_empty();       // bool
report.len();            // usize
report.errors();         // &[JsonApiError]
report.first();          // Option<&JsonApiError>
report.into_errors();    // Vec<JsonApiError>
report.into_document();  // Document — a spec-conformant errors response
```

It implements `Display` and `std::error::Error`, so `?` works on a `Result<_, ValidationReport>`, and `From<JsonApiError>` promotes a single error into a report.

## The round trip that makes pointers worth carrying

```rust
let response = document.validate().unwrap_err().into_document();
```

Each `JsonApiError` becomes an `ErrorObject` with:

| Field              | From                                                     |
| ------------------ | -------------------------------------------------------- |
| `status`           | `"500"` for `Serialize`, `"400"` otherwise               |
| `title`            | The invariant category — `"Invalid resource identifier"` |
| `detail`           | This occurrence's full `Display` message                 |
| `source.pointer`   | The error's `Pointer`                                    |
| `source.parameter` | For `InvalidQuery`, the parameter name instead           |

The result is itself a valid JSON:API document, so it validates and serializes like any other:

```rust
response.validate()?;
let json = response.to_json()?;
```

## ErrorObject

The wire type. Every member is optional:

```rust
pub struct ErrorObject {
    pub id: Option<String>,
    pub links: Links,
    pub status: Option<String>,   // HTTP status, as a string
    pub code: Option<String>,     // application-specific
    pub title: Option<String>,    // invariant across occurrences
    pub detail: Option<String>,   // specific to this occurrence
    pub source: Option<ErrorSource>,
    pub meta: Option<Meta>,
}

pub struct ErrorSource {
    pub pointer: Option<Pointer>,
    pub parameter: Option<String>,
    pub header: Option<String>,
}
```

Build them with `ErrorObject::builder()` (see [building.md](./building.md#errorobjectbuilder)), or `ErrorObject::titled("…")` for the minimal case.

## Pointers

`Pointer` implements RFC 6901, including the escaping that trips people up:

```rust
Pointer::root()                        // ""
Pointer::root().child("data").index(0) // "/data/0"
Pointer::root().child("a/b")           // "/a~1b"
Pointer::root().child("a~b")           // "/a~0b"
```

Escape order is load-bearing: `~` becomes `~0` **before** `/` becomes `~1`, and unescaping reverses that. Otherwise a literal `~1` in a member name would decode back to a slash. `tokens()` gives the unescaped segments back:

```rust
assert_eq!(
    Pointer::root().child("a/b").tokens().collect::<Vec<_>>(),
    ["a/b"]
);
```

A `Pointer` serializes as a bare string, so it drops straight into `error.source.pointer`.

## Related

- [validation.md](./validation.md) — which rule produces which error
- [building.md](./building.md) — `ErrorObjectBuilder`
