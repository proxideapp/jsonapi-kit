# Query parameters

The query parameter families the specification defines: `include`, `fields[type]`, `sort`, `page[…]` and `filter`.
`include`, `fields` and `sort` are comma-separated lists whose members must be legal member names, so they reuse `check_member_name`.

This crate parses them, and applies sparse fieldsets.
It does not fetch anything: what to include, how to sort and what a filter means are for the application.

## A whole query string

```rust
let query = Query::parse("?include=author&fields[articles]=title&sort=-created&page[size]=10&filter[tag]=rust&debug=1")?;

query.include;              // Option<IncludePaths>
query.fields;               // Fieldsets
query.sort;                 // Option<Sort>
query.page;                 // Page
query.filter;               // Filter
query.other;                // [("debug", "1")], every parameter of no family
query.reserved_unknown();   // ["debug"]
```

- A leading `?` is allowed.
  Names and values are percent-decoded, and `+` is a space.
- `include` and `sort` are `None` when absent, and present but empty for `include=`, which asks for nothing to be included.
- A family parameter that is malformed (`fields=title`, `page[size`) or given twice is `JsonApiError::InvalidQuery`.
  `filter` is the exception: its repeats are kept, since their meaning is the server's.
- `reserved_unknown` lists the other parameters whose base name is only `a`–`z`.
  The specification reserves such names, and a server must answer `400 Bad Request` to one it does not know.

## sort

```rust
let sort = Sort::parse("-created,title,author.name")?;

for field in sort.fields() {
    field.path;         // "created", "title", "author.name"
    field.descending;   // true, false, false
}
```

A leading `-` sorts descending.
A field may be a dotted path through relationships, and each segment must be a legal member name.

## page

The specification reserves `page` and leaves its members to the server, so `Page` keeps whatever was sent:

```rust
let page = Query::parse("page[number]=2&page[size]=10")?.page;

page.get("number");     // Some("2")
page.number();          // Some(2), None when absent or not a number
page.size();
page.offset();          // page[offset]
page.limit();           // page[limit]
page.cursor();          // page[cursor]
page.iter();            // every member, in order
```

## filter

`filter` is reserved in the same way.
`Filter` keeps each parameter with the keys of its brackets:

```rust
let filter = Query::parse("filter[tag]=rust&filter[author][name]=Dan&filter=free")?.filter;

filter.get(&["tag"]);               // Some("rust")
filter.get(&["author", "name"]);    // Some("Dan")
filter.get(&[]);                    // Some("free"), the bare `filter=`
filter.params();                    // every one, in order, repeats included
```

## include

`include=author,comments.author` parses into a tree:

```rust
let paths = IncludePaths::parse("author,comments.author")?;

paths.names().collect::<Vec<_>>();   // ["author", "comments"]
paths.contains("comments.author");   // true
paths.contains("comments.tags");     // false
paths.children("comments");          // Some(&IncludePaths) with ["author"]
```

Overlapping paths merge, and the order they were given is preserved:

```rust
let paths = IncludePaths::parse("comments.author,comments.tags")?;

paths.names().collect::<Vec<_>>();                          // ["comments"]
paths.children("comments").unwrap().names().collect::<Vec<_>>(); // ["author", "tags"]
```

An empty parameter is a valid request to include nothing:

```rust
assert!(IncludePaths::parse("")?.is_empty());
```

Malformed input yields `JsonApiError::InvalidQuery` naming the parameter, with a message that quotes both the bad segment and the path it came from:

```rust
IncludePaths::parse("author,,comments")?;      // Err — blank path
IncludePaths::parse("comments.bad+name")?;     // Err — `+` is not a member-name character
```

Walking the tree to drive your own loader:

```rust
fn load(paths: &IncludePaths, resource: &Resource) {
    for name in paths.names() {
        // fetch `resource.relationship(name)`'s targets…
        if let Some(nested) = paths.children(name) {
            // …then recurse for `comments.author`-style paths
            let _ = nested;
        }
    }
}
```

## Sparse fieldsets

`fields[articles]=title,author` constrains which fields a resource type exposes:

```rust
let fields = Fieldsets::parse([("articles", "title,author")])?;

fields.allows("articles", "title");  // true
fields.allows("articles", "body");   // false
fields.allows("people", "anything"); // true — an unnamed type is unconstrained
fields.fields("articles");           // Some(["title", "author"])
```

Two cases worth separating:

- A type with **no entry** is unconstrained — every field is allowed.
- A type with an **empty entry** (`fields[articles]=`) exposes nothing, which the specification permits.

```rust
let fields = Fieldsets::parse([("articles", "")])?;
assert!(!fields.allows("articles", "title"));
```

Or set them directly, without parsing:

```rust
let mut fields = Fieldsets::new();
fields.set("articles", ["title"]);
```

## Applying fieldsets

Pruning happens in place, across primary data and `included` alike:

```rust
let mut document = Document::parse(json)?;
document.apply_fieldsets(&Fieldsets::parse([
    ("articles", "title"),
    ("people", "firstName"),
])?);
```

Attributes and relationships not in the fieldset are dropped. **Identity, links, and meta are untouched** — `type` and `id` are not fields, and the specification's sparse fieldsets apply to fields only.

A single resource can be pruned on its own:

```rust
resource.apply_fieldsets(&fields);
```

Empty fieldsets are a no-op, so it is safe to call unconditionally.

## Related

- [linkage-resolution.md](./linkage-resolution.md) — walking what `include` brought back
- [errors.md](./errors.md) — `InvalidQuery` and how it becomes an `ErrorObject`
- [validation.md](./validation.md) — the member-name rules both parameters reuse
