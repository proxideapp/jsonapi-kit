use serde::{Deserialize, Serialize};

use crate::error::JsonApiError;
use crate::link::Links;
use crate::meta::Meta;
use crate::ordered_map::OrderedMap;
use crate::pointer::Pointer;

/// An error object: one problem encountered while processing a request.
///
/// A document's `errors` member is an array of these. Every member is
/// optional, so the type also serves as the target of
/// [`ValidationReport::into_document`](crate::ValidationReport::into_document).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ErrorObject {
    /// A unique identifier for this particular occurrence of the problem.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Links relating to the error; `about` and `type` are the defined ones.
    #[serde(default, skip_serializing_if = "OrderedMap::is_empty")]
    pub links: Links,
    /// The HTTP status code applicable to this problem, as a string.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// An application-specific error code, as a string.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// A short summary of the problem, invariant across occurrences.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// A human-readable explanation specific to this occurrence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// References to the part of the request that caused the problem.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<ErrorSource>,
    /// Non-standard meta-information about the error.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meta: Option<Meta>,
}

/// What in the request an [`ErrorObject`] refers to.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ErrorSource {
    /// A JSON Pointer to the offending value in the request document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pointer: Option<Pointer>,
    /// The query parameter that caused the problem.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameter: Option<String>,
    /// The request header that caused the problem.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header: Option<String>,
}

impl ErrorObject {
    /// An error object with nothing set.
    pub fn new() -> Self {
        Self::default()
    }

    /// An error object carrying only a title.
    pub fn titled(title: impl Into<String>) -> Self {
        Self {
            title: Some(title.into()),
            ..Self::default()
        }
    }

    /// The JSON Pointer this error refers to, if any.
    pub fn pointer(&self) -> Option<&Pointer> {
        self.source.as_ref()?.pointer.as_ref()
    }
}

impl ErrorObject {
    /// The `about` link: a page about this occurrence of the problem.
    pub fn about(&self) -> Option<&crate::link::Link> {
        self.links.about()
    }

    /// The `type` link: a page about this kind of problem.
    pub fn type_link(&self) -> Option<&crate::link::Link> {
        self.links.type_link()
    }
}

impl ErrorSource {
    /// A source referring to a location in the request document.
    pub fn pointer(pointer: Pointer) -> Self {
        Self {
            pointer: Some(pointer),
            ..Self::default()
        }
    }

    /// A source referring to a query parameter.
    pub fn parameter(parameter: impl Into<String>) -> Self {
        Self {
            parameter: Some(parameter.into()),
            ..Self::default()
        }
    }

    /// A source referring to a request header.
    pub fn header(header: impl Into<String>) -> Self {
        Self {
            header: Some(header.into()),
            ..Self::default()
        }
    }
}

impl From<&JsonApiError> for ErrorObject {
    /// Convert a validation failure into a wire-ready error object.
    ///
    /// `title` is the invariant category of the problem, `detail` is this
    /// occurrence's full message, and `source` carries the pointer — or the
    /// parameter name, for query-parameter failures.
    fn from(error: &JsonApiError) -> Self {
        let source = match error {
            JsonApiError::InvalidQuery { parameter, .. } => {
                Some(ErrorSource::parameter(parameter.clone()))
            }
            _ => error.pointer().cloned().map(ErrorSource::pointer),
        };

        Self {
            status: Some(status_for(error).to_owned()),
            title: Some(title_for(error).to_owned()),
            detail: Some(error.to_string()),
            source,
            ..Self::default()
        }
    }
}

impl From<JsonApiError> for ErrorObject {
    fn from(error: JsonApiError) -> Self {
        Self::from(&error)
    }
}

/// The invariant summary for a class of problem.
fn title_for(error: &JsonApiError) -> &'static str {
    match error {
        JsonApiError::Json { .. } => "Malformed JSON",
        JsonApiError::UnexpectedType { .. } => "Unexpected value type",
        JsonApiError::MissingMember { .. } => "Missing required member",
        JsonApiError::MutuallyExclusive { .. } => "Mutually exclusive members",
        JsonApiError::MissingOneOf { .. } => "Missing required member",
        JsonApiError::InvalidMemberName { .. } => "Invalid member name",
        JsonApiError::ReservedMemberName { .. } => "Reserved member name",
        JsonApiError::InvalidIdentifier { .. } => "Invalid resource identifier",
        JsonApiError::UnknownMember { .. } => "Unknown member",
        JsonApiError::DuplicateResource { .. } => "Duplicate resource",
        JsonApiError::UnreferencedInclude { .. } => "Unreferenced included resource",
        JsonApiError::DanglingLinkage { .. } => "Unresolvable resource linkage",
        JsonApiError::DuplicateMember { .. } => "Duplicate member",
        JsonApiError::NotFound { .. } => "No such location",
        JsonApiError::Serialize { .. } => "Unserializable value",
        JsonApiError::InvalidQuery { .. } => "Invalid query parameter",
    }
}

/// The HTTP status a server would most plausibly return for a problem.
///
/// Malformed input is the client's fault (400); a value the server itself
/// could not serialize is the server's (500).
fn status_for(error: &JsonApiError) -> &'static str {
    match error {
        JsonApiError::Serialize { .. } => "500",
        _ => "400",
    }
}
