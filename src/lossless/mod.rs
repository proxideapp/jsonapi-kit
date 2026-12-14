//! A document model that changes nothing it reads.
//!
//! The typed [`crate::Document`] is for code that builds and consumes
//! well-formed documents: it rejects members of the wrong shape and drops the
//! ones it does not know.
//! This module is for tools that have to work with whatever arrives: an
//! inspector, a proxy, a mock editor.
//!
//! - [`Document::parse`] accepts any JSON text.
//! - Member order, unknown members, repeated member names and the text of
//!   every number are kept, and written back by [`Document::to_json`].
//! - [`Document::validate`] reports every problem with a
//!   [`Pointer`](crate::Pointer), the problems of shape included.
//! - [`Document::index`] follows relationships to the resources they name.
//! - The editing methods, such as [`Document::set_attribute`] and
//!   [`Document::remove_resource`], keep the document consistent.
//!
//! Two things are not kept: white space, and the way a string is escaped
//! (`"\u00e9"` is written back as `"é"`).
//!
//! # Example
//!
//! ```
//! use jsonapi_kit::lossless::Document;
//!
//! let mut document = Document::parse(r#"{
//!   "data": {
//!     "type": "articles", "id": "1",
//!     "relationships": { "author": { "data": { "type": "people", "id": "9" } } }
//!   },
//!   "included": [
//!     { "type": "people", "id": "9", "attributes": { "name": "Dan" } }
//!   ]
//! }"#).unwrap();
//! assert!(document.validate().is_ok());
//!
//! // Follow the relationship.
//! let index = document.index();
//! let article = &document.primary()[0];
//! let author = &index.related_by_name(article, "author").unwrap()[0];
//! let name = author.resource.as_ref().unwrap().attribute("name");
//! assert_eq!(name.and_then(|value| value.as_str()), Some("Dan"));
//!
//! // Edit it for a mock response.
//! let author_at = author.resource.as_ref().unwrap().pointer().clone();
//! document.set_attribute(&author_at, "name", "Yehuda").unwrap();
//! assert!(document.to_json().contains("Yehuda"));
//! ```

mod document;
mod edit;
mod json;
mod validate;
mod value;

pub use document::{
    Document, IdentifierRef, Index, LinkageRef, Related, RelationshipRef, ResourceRef,
};
pub use edit::Removed;
pub use value::{Number, Object, Value};
