# The lossless layer

`jsonapi_kit::lossless` is a second model of a document, for tools that must work with whatever a server sent: an inspector, a debugging proxy, a mock editor.

The typed `Document` is for code that builds and consumes well-formed documents.
It refuses a member of the wrong shape, and drops members it does not know.
The lossless `Document` refuses nothing but broken JSON, and keeps everything.

|                              | Typed `Document`                 | `lossless::Document`           |
| ---------------------------- | -------------------------------- | ------------------------------ |
| `"id": 1` (a number)         | Parse error                      | Parses, and is a diagnostic    |
| Unknown member in a resource | Dropped                          | Kept                           |
| Member order                 | Partly, fully with a feature     | Always kept                    |
| A member name given twice    | The last value wins              | Both kept, and is a diagnostic |
| `1.10`, or a 40-digit number | Becomes `1.1`, or a nearby float | Kept digit for digit           |
| Access                       | Typed fields                     | Views and JSON pointers        |

## Parsing and writing

```rust
use jsonapi_kit::lossless::Document;

let document = Document::parse(text)?;          // or parse_slice(bytes)
let compact = document.to_json();
let pretty = document.to_json_pretty();
```

Parsing fails only when the input is not JSON, or nests more than 128 levels deep.
The error is `JsonApiError::Json`, with the line and column.

Writing cannot fail.
What is written back has the same members in the same order, with the same numbers.
Two things are not kept: white space, and the way a string was escaped (`"é"` is written as `"é"`).

The layer has its own JSON reader and writer for this, because `serde_json` turns every number into an integer or a float.

## Values

`lossless::Value` is the crate's own JSON value: `Null`, `Bool`, `Number`, `String`, `Array`, `Object`.

- `Object` keeps its members in a list, in document order, with repeated names.
  `get` returns the last member of a name, as JSON parsers do, and `duplicate_keys` lists the names given more than once.
- `Number` keeps the text of the number.
  `as_i64`, `as_u64` and `as_f64` convert it, and `as_str` gives it as written.
  Two numbers are equal when their text is equal, so `1.0` is not `1`.

`Value` converts to and from `serde_json::Value`.
The conversion to `serde_json::Value` is the lossy direction: repeated names collapse and numbers become integers or floats.

## Reading a document

```rust
for resource in document.resources() {          // primary data, then included
    resource.pointer();                         // /data/0, /included/3
    resource.resource_type();                   // Option<&str>
    resource.id();                              // None when absent or not a string
    resource.attribute("title");                // Option<&Value>
    for relationship in resource.relationships() {
        relationship.name();
        relationship.linkage();                 // Absent | Null | ToOne | ToMany | Malformed
    }
}

document.get(&Pointer::from("/data/0/attributes/title"));
```

Every accessor returns `Option` or an empty list where the typed model would have failed.
`LinkageRef::Malformed` is linkage that is neither `null`, an object nor an array.

`primary()`, `included()`, `resource_at(pointer)` and `errors()` narrow the view.

## Following relationships

```rust
let index = document.index();

let article = index.get("articles", "1").unwrap();
for related in index.related_by_name(article, "comments").unwrap() {
    related.identifier;                         // what the linkage names
    related.resource;                           // Some when it is in the document
}

index.referrers(author.key().unwrap());         // every relationship that names it
```

A target that is not in the document gives `resource: None`.
That is not an error: a document may name a resource without including it.

Of two resources with the same type and id, the index finds the first.

## Diagnostics

```rust
for problem in document.diagnostics() {
    println!("{problem}");                      // each has a pointer
}

document.validate()?;                           // the same, as a Result
document.diagnostics_with(ValidationOptions::strict());
```

The lossless validator reports every rule the [typed one](./validation.md) does, with the same `ValidationOptions`.
It also reports what the typed parser would have refused, each with a pointer instead of one parse error:

- a member of the wrong type, as `UnexpectedType`, such as `"id": 1` or `"attributes": []`;
- a missing `type`, as `MissingMember`;
- a member name given twice in one object, as `DuplicateMember`.

A document with no diagnostics converts to the typed model with `to_typed()`, and `Document::from_typed` goes the other way.

## Editing

Each editing method changes the document in place and keeps it consistent.
A resource is addressed by its pointer, which `ResourceRef::pointer` and `add_included` give.

```rust
let article = Pointer::from("/data");

document.set_attribute(&article, "title", "Published")?;
document.remove_attribute(&article, "draft");

document.set_to_one(&article, "author", Some(("people", "42")))?;
document.set_to_one(&article, "editor", None)?;             // "data": null
document.set_to_many(&article, "tags", [("tags", "1"), ("tags", "2")])?;
document.add_to_many(&article, "tags", ("tags", "3"))?;     // no effect if present
document.remove_from_to_many(&article, "tags", ("tags", "1"))?;

let at = document.add_included(resource)?;                  // creates `included`
document.add_primary(resource)?;

document.remove_resource("tags", "2");      // and every linkage that names it
document.rename_resource("people", "9", "10");  // and every linkage that names it
document.prune_included();                  // drop what primary data cannot reach
```

- `remove_resource` returns the resources it removed and the number of references it unlinked.
  A to-one relationship that named the resource becomes `null`, and a to-many relationship loses that member.
- `prune_included` restores full linkage after an edit, and returns how many resources it dropped.
- `set` and `remove` work on any pointer, for edits these methods do not cover.

A method that cannot find its target returns `JsonApiError::NotFound`, and one that finds a value of the wrong type returns `UnexpectedType`.
Members that are not touched keep their place and their content, so an edited mock differs from the captured response only where it was edited.

## Related

- [validation.md](./validation.md) — the rules and options both validators share
- [linkage-resolution.md](./linkage-resolution.md) — the typed index
- [errors.md](./errors.md) — `JsonApiError`
- `examples/inspect.rs` and `examples/mock.rs`
