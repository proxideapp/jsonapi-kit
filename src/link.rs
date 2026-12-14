use serde::{Deserialize, Serialize};

use crate::meta::Meta;
use crate::ordered_map::OrderedMap;

/// A link: a bare URL string, a link object, or `null`.
///
/// The variants are disjoint JSON types — string, object and null — so
/// `#[serde(untagged)]` discriminates them unambiguously. Variant order
/// matters: `Url` must come first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Link {
    /// `"self": "http://example.com/articles/1"`.
    Url(String),
    /// `"self": { "href": "…", "title": "…" }` — the v1.1 link object.
    Object(Box<LinkObject>),
    /// `"next": null` — the link is named, but there is nothing to link to.
    ///
    /// Pagination links use this on the first and the last page.
    Null,
}

/// A JSON:API v1.1 link object.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LinkObject {
    /// The link's target URI.
    pub href: String,
    /// The link relation type (RFC 8288).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rel: Option<String>,
    /// A link to a description document for the destination.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub describedby: Option<Link>,
    /// A human-readable label for the destination.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The media type of the destination.
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub media_type: Option<String>,
    /// The language or languages of the destination.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hreflang: Option<HrefLang>,
    /// Non-standard meta-information about the link.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meta: Option<Meta>,
}

/// A link object's `hreflang`: one language tag or several.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum HrefLang {
    /// A single language tag.
    One(String),
    /// Multiple language tags.
    Many(Vec<String>),
}

/// A `links` object, keyed by link relation name, in document order.
pub type Links = OrderedMap<Link>;

impl Link {
    /// A link object with only an `href` set.
    pub fn object(href: impl Into<String>) -> LinkObject {
        LinkObject {
            href: href.into(),
            ..LinkObject::default()
        }
    }

    /// The target URI, whichever form the link takes; `None` for a null link.
    pub fn href(&self) -> Option<&str> {
        match self {
            Self::Url(url) => Some(url),
            Self::Object(object) => Some(&object.href),
            Self::Null => None,
        }
    }

    /// True for a null link.
    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    /// The link's meta-information, if it is a link object carrying any.
    pub fn meta(&self) -> Option<&Meta> {
        match self {
            Self::Url(_) | Self::Null => None,
            Self::Object(object) => object.meta.as_ref(),
        }
    }
}

impl LinkObject {
    /// Set the human-readable label.
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Set the link relation type.
    pub fn with_rel(mut self, rel: impl Into<String>) -> Self {
        self.rel = Some(rel.into());
        self
    }

    /// Set the destination's media type.
    pub fn with_media_type(mut self, media_type: impl Into<String>) -> Self {
        self.media_type = Some(media_type.into());
        self
    }

    /// Set meta-information about the link.
    pub fn with_meta(mut self, meta: Meta) -> Self {
        self.meta = Some(meta);
        self
    }
}

impl Links {
    /// The `self` link, if present.
    pub fn self_link(&self) -> Option<&Link> {
        self.get("self")
    }

    /// The `related` link, if present.
    pub fn related(&self) -> Option<&Link> {
        self.get("related")
    }

    /// The `describedby` link, if present.
    pub fn described_by(&self) -> Option<&Link> {
        self.get("describedby")
    }

    /// The `first` pagination link, if present.
    pub fn first(&self) -> Option<&Link> {
        self.get("first")
    }

    /// The `last` pagination link, if present.
    pub fn last(&self) -> Option<&Link> {
        self.get("last")
    }

    /// The `prev` pagination link, if present.
    pub fn prev(&self) -> Option<&Link> {
        self.get("prev")
    }

    /// The `next` pagination link, if present.
    pub fn next(&self) -> Option<&Link> {
        self.get("next")
    }

    /// The `about` link of an error object: a page about this occurrence.
    pub fn about(&self) -> Option<&Link> {
        self.get("about")
    }

    /// The `type` link of an error object: a page about this kind of error.
    pub fn type_link(&self) -> Option<&Link> {
        self.get("type")
    }
}

impl From<&str> for Link {
    fn from(url: &str) -> Self {
        Self::Url(url.to_owned())
    }
}

impl From<String> for Link {
    fn from(url: String) -> Self {
        Self::Url(url)
    }
}

impl From<LinkObject> for Link {
    fn from(object: LinkObject) -> Self {
        Self::Object(Box::new(object))
    }
}
