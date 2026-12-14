use jsonapi_kit::{Document, Fieldsets, IncludePaths, JsonApiError, Query, Sort};

#[test]
fn flat_include_list() {
    let paths = IncludePaths::parse("author,comments").unwrap();

    assert_eq!(paths.names().collect::<Vec<_>>(), ["author", "comments"]);
    assert_eq!(paths.len(), 2);
}

#[test]
fn dotted_paths() {
    let paths = IncludePaths::parse("comments.author.employer").unwrap();

    assert!(paths.contains("comments"));
    assert!(paths.contains("comments.author"));
    assert!(paths.contains("comments.author.employer"));
    assert!(!paths.contains("comments.author.employer.owner"));

    let comments = paths.children("comments").unwrap();
    assert_eq!(comments.names().collect::<Vec<_>>(), ["author"]);
}

#[test]
fn overlapping_paths() {
    let paths = IncludePaths::parse("comments.author,comments.tags").unwrap();

    assert_eq!(paths.names().collect::<Vec<_>>(), ["comments"]);
    assert_eq!(
        paths
            .children("comments")
            .unwrap()
            .names()
            .collect::<Vec<_>>(),
        ["author", "tags"]
    );
}

#[test]
fn empty_include() {
    let paths = IncludePaths::parse("").unwrap();

    assert!(paths.is_empty());
    assert_eq!(paths.len(), 0);
}

#[test]
fn blank_include_path() {
    let error = IncludePaths::parse("author,,comments").unwrap_err();

    assert!(
        matches!(error, JsonApiError::InvalidQuery { ref parameter, .. } if parameter == "include")
    );
}

#[test]
fn illegal_include_segment() {
    let error = IncludePaths::parse("comments.bad+name").unwrap_err();

    let JsonApiError::InvalidQuery { parameter, message } = error else {
        panic!("expected an InvalidQuery error")
    };
    assert_eq!(parameter, "include");
    assert!(message.contains("bad+name"), "got: {message}");
    assert!(message.contains("comments.bad+name"), "got: {message}");
}

#[test]
fn surrounding_whitespace() {
    let paths = IncludePaths::parse(" author , comments ").unwrap();

    assert_eq!(paths.names().collect::<Vec<_>>(), ["author", "comments"]);
}

#[test]
fn fieldset_type_scope() {
    let fields = Fieldsets::parse([("articles", "title,author")]).unwrap();

    assert!(fields.allows("articles", "title"));
    assert!(fields.allows("articles", "author"));
    assert!(!fields.allows("articles", "body"));
    // An unnamed type is unconstrained.
    assert!(fields.allows("people", "anything"));
}

#[test]
fn empty_fieldset() {
    let fields = Fieldsets::parse([("articles", "")]).unwrap();

    assert_eq!(fields.fields("articles").unwrap().len(), 0);
    assert!(!fields.allows("articles", "title"));
    assert!(fields.allows("people", "name"));
}

#[test]
fn illegal_field_name() {
    let error = Fieldsets::parse([("articles", "title,bad+name")]).unwrap_err();

    assert!(
        matches!(error, JsonApiError::InvalidQuery { ref parameter, .. } if parameter == "fields[articles]")
    );
}

#[test]
fn illegal_type_name() {
    assert!(Fieldsets::parse([("bad+type", "title")]).is_err());
}

#[test]
fn fieldset_pruning() {
    let mut document = Document::parse(
        r#"{
            "data": {
                "type": "articles",
                "id": "1",
                "attributes": { "title": "Rust", "body": "..." },
                "relationships": {
                    "author":   { "data": { "type": "people", "id": "9" } },
                    "comments": { "data": [] }
                },
                "links": { "self": "s" }
            }
        }"#,
    )
    .unwrap();

    let fields = Fieldsets::parse([("articles", "title,author")]).unwrap();
    document.apply_fieldsets(&fields);

    let article = &document.primary_resources()[0];
    assert_eq!(article.attributes.keys().collect::<Vec<_>>(), ["title"]);
    assert_eq!(article.relationships.keys().collect::<Vec<_>>(), ["author"]);
    // Identity and links are not fields, so they survive.
    assert_eq!(article.id.as_deref(), Some("1"));
    assert!(article.links.self_link().is_some());
}

#[test]
fn fieldsets_on_included() {
    let mut document = Document::parse(
        r#"{
            "data": { "type": "articles", "id": "1" },
            "included": [
                { "type": "people", "id": "9", "attributes": { "name": "Dan", "age": 40 } }
            ]
        }"#,
    )
    .unwrap();

    document.apply_fieldsets(&Fieldsets::parse([("people", "name")]).unwrap());

    let author = &document.included_resources()[0];
    assert_eq!(author.attributes.keys().collect::<Vec<_>>(), ["name"]);
}

#[test]
fn no_fieldsets() {
    let json = r#"{"data":{"type":"articles","id":"1","attributes":{"title":"Rust"}}}"#;
    let mut document = Document::parse(json).unwrap();

    document.apply_fieldsets(&Fieldsets::new());

    assert_eq!(document.to_json().unwrap(), json);
}

#[test]
fn fieldset_set() {
    let mut fields = Fieldsets::new();
    fields.set("articles", ["title"]);

    assert!(fields.allows("articles", "title"));
    assert!(!fields.allows("articles", "body"));
    assert_eq!(fields.len(), 1);
}

#[test]
fn sort_fields() {
    let sort = Sort::parse("-created, title,author.name").unwrap();
    let fields: Vec<_> = sort
        .fields()
        .iter()
        .map(|field| (field.path.as_str(), field.descending))
        .collect();
    assert_eq!(
        fields,
        [("created", true), ("title", false), ("author.name", false)]
    );
    assert_eq!(sort.len(), 3);
    assert!(Sort::parse("").unwrap().is_empty());
}

#[test]
fn illegal_sort_fields() {
    for sort in ["title,,created", "-", "a..b", "bad+name", "--title"] {
        assert!(
            matches!(Sort::parse(sort), Err(JsonApiError::InvalidQuery { ref parameter, .. }) if parameter == "sort"),
            "{sort}"
        );
    }
}

#[test]
fn query_families() {
    let query = Query::parse(
        "?include=author,comments.author&fields[articles]=title,body&fields[people]=&sort=-created&page[number]=3&page[size]=10&filter[tag]=rust&filter=free&filter[author][name]=Dan&utm_source=x&flag",
    )
    .unwrap();

    assert!(query.include.as_ref().unwrap().contains("comments.author"));
    assert!(query.fields.allows("articles", "body"));
    assert!(!query.fields.allows("people", "name"));
    assert_eq!(query.sort.as_ref().unwrap().fields()[0].path, "created");
    assert_eq!(
        (query.page.number(), query.page.size()),
        (Some(3), Some(10))
    );
    assert_eq!(query.page.len(), 2);
    assert_eq!(query.filter.len(), 3);
    assert_eq!(query.filter.get(&["tag"]), Some("rust"));
    assert_eq!(query.filter.get(&[]), Some("free"));
    assert_eq!(query.filter.get(&["author", "name"]), Some("Dan"));
    assert_eq!(query.filter.get(&["author"]), None);
    assert_eq!(
        query.other,
        [
            ("utm_source".to_owned(), "x".to_owned()),
            ("flag".to_owned(), String::new())
        ]
    );
}

#[test]
fn empty_query() {
    for query in ["", "?", "&&"] {
        let parsed = Query::parse(query).unwrap();
        assert_eq!(parsed, Query::default());
        assert!(parsed.include.is_none() && parsed.sort.is_none());
    }
    // Present and empty is not the same as absent.
    let parsed = Query::parse("include=").unwrap();
    assert!(parsed.include.unwrap().is_empty());
}

#[test]
fn percent_decoding() {
    let query = Query::parse(
        "fields%5Barticles%5D=title%2Cbody&filter%5Bname%5D=Dan+Gebhardt%20%C3%A9&page%5Bcursor%5D=a%3D%3D",
    )
    .unwrap();
    assert_eq!(query.fields.fields("articles").unwrap(), ["title", "body"]);
    assert_eq!(query.filter.get(&["name"]), Some("Dan Gebhardt é"));
    assert_eq!(query.page.cursor(), Some("a=="));
}

#[test]
fn bad_percent_encoding() {
    for query in ["filter=%", "filter=%2", "filter=%zz", "filter=%ff", "%e9=1"] {
        assert!(
            matches!(Query::parse(query), Err(JsonApiError::InvalidQuery { .. })),
            "{query}"
        );
    }
}

#[test]
fn page_strategies() {
    let offset = Query::parse("page[offset]=20&page[limit]=5").unwrap().page;
    assert_eq!((offset.offset(), offset.limit()), (Some(20), Some(5)));
    assert_eq!(offset.number(), None);

    let odd = Query::parse("page[size]=many&page[after]=x").unwrap().page;
    assert_eq!(odd.size(), None);
    assert_eq!(odd.get("size"), Some("many"));
    assert_eq!(
        odd.iter().collect::<Vec<_>>(),
        [("size", "many"), ("after", "x")]
    );
}

#[test]
fn malformed_families() {
    for query in [
        "fields=title",
        "fields[a][b]=x",
        "page=2",
        "page[a][b]=1",
        "page[size=1",
        "filter[a=1",
        "filter[a]b=1",
        "filter[a[b]]=1",
        "fields[bad%2Btype]=x",
        "include=a,,b",
    ] {
        assert!(
            matches!(Query::parse(query), Err(JsonApiError::InvalidQuery { .. })),
            "{query}"
        );
    }
}

#[test]
fn repeated_parameters() {
    for query in [
        "include=a&include=b",
        "sort=a&sort=b",
        "fields[t]=a&fields[t]=b",
        "page[size]=1&page[size]=2",
    ] {
        assert!(Query::parse(query).is_err(), "{query}");
    }
    // The meaning of `filter` belongs to the server, so repeats are kept.
    let filter = Query::parse("filter[a]=1&filter[a]=2").unwrap().filter;
    assert_eq!(filter.len(), 2);
    assert_eq!(filter.get(&["a"]), Some("1"));
}

#[test]
fn reserved_unknown_parameters() {
    let query =
        Query::parse("limit=5&camelCase=1&with_underscore=1&q[x]=1&stats[total]=count").unwrap();
    assert_eq!(query.reserved_unknown(), ["limit", "q", "stats"]);
}
