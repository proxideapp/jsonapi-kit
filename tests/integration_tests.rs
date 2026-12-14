//! End-to-end: the canonical example document from the JSON:API homepage,
//! taken through parse -> validate -> index -> walk -> rebuild -> serialize ->
//! reparse.

use jsonapi_kit::prelude::*;

/// The example compound document from <https://jsonapi.org>, trimmed to the
/// members this crate models.
const CANONICAL: &str = r#"{
  "links": {
    "self": "http://example.com/articles",
    "next": "http://example.com/articles?page[offset]=2"
  },
  "data": [{
    "type": "articles",
    "id": "1",
    "attributes": {
      "title": "JSON:API paints my bikeshed!"
    },
    "relationships": {
      "author": {
        "links": {
          "self": "http://example.com/articles/1/relationships/author",
          "related": "http://example.com/articles/1/author"
        },
        "data": { "type": "people", "id": "9" }
      },
      "comments": {
        "links": {
          "self": "http://example.com/articles/1/relationships/comments",
          "related": "http://example.com/articles/1/comments"
        },
        "data": [
          { "type": "comments", "id": "5" },
          { "type": "comments", "id": "12" }
        ]
      }
    },
    "links": {
      "self": "http://example.com/articles/1"
    }
  }],
  "included": [{
    "type": "people",
    "id": "9",
    "attributes": {
      "firstName": "Dan",
      "lastName": "Gebhardt",
      "twitter": "dgeb"
    },
    "links": {
      "self": "http://example.com/people/9"
    }
  }, {
    "type": "comments",
    "id": "5",
    "attributes": {
      "body": "First!"
    },
    "relationships": {
      "author": {
        "data": { "type": "people", "id": "2" }
      }
    },
    "links": {
      "self": "http://example.com/comments/5"
    }
  }, {
    "type": "comments",
    "id": "12",
    "attributes": {
      "body": "I like XML better"
    },
    "relationships": {
      "author": {
        "data": { "type": "people", "id": "9" }
      }
    },
    "links": {
      "self": "http://example.com/comments/12"
    }
  }]
}"#;

#[test]
fn canonical_document_validity() {
    let document = Document::parse(CANONICAL).unwrap();

    assert_eq!(document.primary_resources().len(), 1);
    assert_eq!(document.included_resources().len(), 3);
    document.validate().unwrap();
}

#[test]
fn relationship_walk() {
    let document = Document::parse(CANONICAL).unwrap();
    let index = document.index();
    let article = &document.primary_resources()[0];

    let author = index.related_one(article, "author").unwrap();
    assert_eq!(
        author.attributes.get_as::<String>("firstName").unwrap(),
        "Dan"
    );

    let comments = index.related_by_name(article, "comments").unwrap();
    assert_eq!(comments.len(), 2);
    assert_eq!(
        comments[0].attributes.get_as::<String>("body").unwrap(),
        "First!"
    );

    // `comments/5` names `people:2`, which the document does not include —
    // a legal sparse compound document, so the walk yields nothing there.
    assert!(index.related_one(comments[0], "author").is_none());
    // `comments/12` names `people:9`, which it does include.
    assert_eq!(
        index
            .related_one(comments[1], "author")
            .unwrap()
            .attributes
            .get_as::<String>("twitter")
            .unwrap(),
        "dgeb"
    );
}

#[test]
fn serialize_reparse_cycle() {
    let document = Document::parse(CANONICAL).unwrap();
    let reparsed = Document::parse(&document.to_json().unwrap()).unwrap();

    assert_eq!(document, reparsed);
    // And again, to prove the cycle is stable rather than merely reversible.
    assert_eq!(reparsed.to_json().unwrap(), document.to_json().unwrap());
}

#[test]
fn builder_rebuild() {
    let parsed = Document::parse(CANONICAL).unwrap();

    let author = Resource::builder("people", "9")
        .attr("firstName", "Dan")
        .attr("lastName", "Gebhardt")
        .attr("twitter", "dgeb")
        .link("self", "http://example.com/people/9")
        .build()
        .unwrap();

    let comment_5 = Resource::builder("comments", "5")
        .attr("body", "First!")
        .to_one("author", ResourceIdentifier::new("people", "2"))
        .link("self", "http://example.com/comments/5")
        .build()
        .unwrap();

    let comment_12 = Resource::builder("comments", "12")
        .attr("body", "I like XML better")
        .to_one("author", ResourceIdentifier::new("people", "9"))
        .link("self", "http://example.com/comments/12")
        .build()
        .unwrap();

    let article = Resource::builder("articles", "1")
        .attr("title", "JSON:API paints my bikeshed!")
        .relationship(
            "author",
            Relationship::to_one(ResourceIdentifier::new("people", "9"))
                .with_link("self", "http://example.com/articles/1/relationships/author")
                .with_link("related", "http://example.com/articles/1/author"),
        )
        .relationship(
            "comments",
            Relationship::to_many([
                ResourceIdentifier::new("comments", "5"),
                ResourceIdentifier::new("comments", "12"),
            ])
            .with_link(
                "self",
                "http://example.com/articles/1/relationships/comments",
            )
            .with_link("related", "http://example.com/articles/1/comments"),
        )
        .link("self", "http://example.com/articles/1")
        .build()
        .unwrap();

    let built = Document::builder()
        .link("self", "http://example.com/articles")
        .link("next", "http://example.com/articles?page[offset]=2")
        .resources([article])
        .includes([author, comment_5, comment_12])
        .build()
        .unwrap();

    assert_eq!(built, parsed);
    assert_eq!(built.to_json().unwrap(), parsed.to_json().unwrap());
}

#[test]
fn sparse_fieldsets() {
    let mut document = Document::parse(CANONICAL).unwrap();
    let fields =
        jsonapi_kit::Fieldsets::parse([("articles", "title"), ("people", "firstName")]).unwrap();

    document.apply_fieldsets(&fields);

    let article = &document.primary_resources()[0];
    assert_eq!(article.attributes.keys().collect::<Vec<_>>(), ["title"]);
    assert!(article.relationships.is_empty());

    let author = &document.included_resources()[0];
    assert_eq!(author.attributes.keys().collect::<Vec<_>>(), ["firstName"]);
    // Comments were not named, so they are untouched.
    assert!(!document.included_resources()[1].attributes.is_empty());
}

#[test]
fn include_tree() {
    let paths = IncludePaths::parse("author,comments.author").unwrap();
    let document = Document::parse(CANONICAL).unwrap();
    let index = document.index();
    let article = &document.primary_resources()[0];

    for name in paths.names() {
        assert!(
            index.related_by_name(article, name).is_some(),
            "{name} should be a relationship of the article"
        );
    }
}

#[test]
fn errors_response() {
    // Take the canonical document and break it: an orphaned include.
    let mut document = Document::parse(CANONICAL).unwrap();
    document.include(Resource::new("tags", "99"));

    let response = document.validate().unwrap_err().into_document();

    assert!(response.is_error());
    response.validate().unwrap();
    assert_eq!(
        response.errors.as_ref().unwrap()[0]
            .pointer()
            .unwrap()
            .as_str(),
        "/included/3"
    );
}
