# Atomic operations

The [Atomic Operations](https://jsonapi.org/ext/atomic/) extension sends several operations in one request, which the server applies all or none of.
`jsonapi_kit::atomic` has its types.

A request document carries `atomic:operations` and a response carries `atomic:results`, in place of `data`.
The typed `Document` keeps both in `Document::unknown`, like every extension member, so they round-trip whether or not this module is used.

## Building a request

```rust
use jsonapi_kit::atomic::{ATOMIC_EXT_URI, Operation, OperationRef};

let operations = [
    Operation::add(Resource::local("people", "new")),
    Operation::update_to_one(
        OperationRef::new("articles", "1").with_relationship("author"),
        Some(ResourceIdentifier::local("people", "new")),
    ),
    Operation::remove(OperationRef::new("comments", "5")),
];

let mut request = Document::from_atomic_operations(&operations)?;
request.jsonapi = Some(JsonApiObject::v1_1().with_ext(ATOMIC_EXT_URI));
```

| Constructor                                | `op`     | Target         |
| ------------------------------------------ | -------- | -------------- |
| `Operation::add(resource)`                 | `add`    | A new resource |
| `Operation::update(resource)`              | `update` | A resource     |
| `Operation::remove(ref)`                   | `remove` | A resource     |
| `Operation::add_to_relationship(ref, ids)` | `add`    | A to-many      |
| `Operation::update_to_one(ref, id)`        | `update` | A to-one       |
| `Operation::update_to_many(ref, ids)`      | `update` | A to-many      |
| `Operation::remove_from_relationship(…)`   | `remove` | A to-many      |

The fields of `Operation` are public, for an operation that targets an `href` or carries `meta`.

## Reading

```rust
if let Some(operations) = document.atomic_operations() {
    for operation in operations? {
        operation.op;        // OperationCode::Add | Update | Remove
        operation.target;    // Option<OperationRef>, the `ref` member
        operation.href;
        operation.data;      // Option<PrimaryData>
    }
}

document.atomic_results();   // Option<Result<Vec<OperationResult>, _>>
```

Both return `None` when the member is absent, and an error when it does not have the shape the extension gives it.
The error points at the operation, such as `/atomic:operations/1`.

## Validation

`validate` on either model accepts a document whose only content is `atomic:operations` or `atomic:results`, and checks each operation:

| Rule                                                | Error                              |
| --------------------------------------------------- | ---------------------------------- |
| `ref` and `href` must not coexist                   | `MutuallyExclusive`                |
| A `remove` needs `ref` or `href`                    | `MissingOneOf`                     |
| An `add` or `update` needs `data`                   | `MissingMember { member: "data" }` |
| A `ref` has a `type`                                | `MissingMember { member: "type" }` |
| A `ref` has at most one of `id` and `lid`           | `InvalidIdentifier { BothIds }`    |
| A `ref` to a relationship has one of `id` and `lid` | `InvalidIdentifier { NoId }`       |
| The member is an array of operations                | `UnexpectedType`, or `Serialize`   |

The crate does not apply operations, and does not check that a `lid` is created before it is used.

Without the `preserve-order` feature, the members of an operation are written in alphabetical order, because extension members are kept as `serde_json` values.

## Related

- [document.md](./document.md) — extension members
- `examples/atomic.rs`
