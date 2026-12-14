//! Build and parse [JSON:API](https://jsonapi.org) v1.1 documents.
//!
//! [`Document::parse`] checks JSON syntax and member shape only. Spec MUST rules
//! (`data` xor `errors`, full linkage, member names) belong to
//! [`Document::validate`], which reports every violation with a [`Pointer`].
//! [`Linkage`] keeps absent, `null`, to-one, and to-many as distinct states.
//!
//! # Example
//!
//! ```
//! use jsonapi_kit::prelude::*;
//!
//! let author = Resource::builder("people", "9")
//!     .attr("firstName", "Dan")
//!     .attr("lastName", "Gebhardt")
//!     .link("self", "http://example.com/people/9")
//!     .build()
//!     .unwrap();
//!
//! let article = Resource::builder("articles", "1")
//!     .attr("title", "JSON:API paints my bikeshed!")
//!     .to_one("author", author.identifier())
//!     .to_many("comments", [ResourceIdentifier::new("comments", "5")])
//!     .link("self", "http://example.com/articles/1")
//!     .build()
//!     .unwrap();
//!
//! let document = Document::builder()
//!     .jsonapi(JsonApiObject::v1_1())
//!     .resource(article)
//!     .include(author)
//!     .build()
//!     .unwrap();
//!
//! let parsed = Document::parse(&document.to_json().unwrap()).unwrap();
//! let index = parsed.index();
//! let article = &parsed.primary_resources()[0];
//! let author = index.related_one(article, "author").unwrap();
//!
//! assert_eq!(
//!     author.attributes.get_as::<String>("firstName").unwrap(),
//!     "Dan"
//! );
//! ```

pub mod atomic;
mod builder;
mod de;
mod document;
mod error;
mod error_object;
mod identifier;
mod index;
mod jsonapi;
mod link;
mod linkage;
pub mod lossless;
mod meta;
mod ordered_map;
mod pointer;
mod query;
mod relationship;
mod resource;
mod validate;

pub use builder::{DocumentBuilder, ErrorObjectBuilder, ResourceBuilder};
pub use document::{Document, PrimaryData};
pub use error::{IdentifierError, JsonApiError, MemberNameError, ReservedNameError};
pub use error_object::{ErrorObject, ErrorSource};
pub use identifier::{IdKind, ResourceIdentifier, ResourceKey};
pub use index::ResourceIndex;
pub use jsonapi::JsonApiObject;
pub use link::{HrefLang, Link, LinkObject, Links};
pub use linkage::Linkage;
pub use meta::{Attributes, Meta};
pub use ordered_map::OrderedMap;
pub use pointer::Pointer;
pub use query::{Fieldsets, Filter, FilterParam, IncludePaths, Page, Query, Sort, SortField};
pub use relationship::{Relationship, Relationships};
pub use resource::Resource;
pub use validate::{ValidationOptions, ValidationReport, check_member_name};

pub mod prelude {
    pub use crate::document::{Document, PrimaryData};
    pub use crate::error::JsonApiError;
    pub use crate::error_object::ErrorObject;
    pub use crate::identifier::ResourceIdentifier;
    pub use crate::index::ResourceIndex;
    pub use crate::jsonapi::JsonApiObject;
    pub use crate::link::{Link, LinkObject, Links};
    pub use crate::linkage::Linkage;
    pub use crate::meta::{Attributes, Meta};
    pub use crate::pointer::Pointer;
    pub use crate::query::{Fieldsets, IncludePaths, Query, Sort};
    pub use crate::relationship::{Relationship, Relationships};
    pub use crate::resource::Resource;
    pub use crate::validate::{ValidationOptions, ValidationReport};
}
