use serde::{Deserialize, Serialize};

use crate::meta::Meta;

/// The top-level `jsonapi` member: the server's implementation description.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct JsonApiObject {
    /// The highest JSON:API version the server supports.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// URIs of the extensions the document was produced with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ext: Option<Vec<String>>,
    /// URIs of the profiles the document was produced with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<Vec<String>>,
    /// Non-standard meta-information about the implementation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meta: Option<Meta>,
}

impl JsonApiObject {
    /// An object declaring JSON:API version 1.1.
    pub fn v1_1() -> Self {
        Self {
            version: Some("1.1".to_owned()),
            ..Self::default()
        }
    }

    /// An object declaring JSON:API version 1.0.
    pub fn v1_0() -> Self {
        Self {
            version: Some("1.0".to_owned()),
            ..Self::default()
        }
    }

    /// Declare an applied extension URI.
    pub fn with_ext(mut self, uri: impl Into<String>) -> Self {
        self.ext.get_or_insert_default().push(uri.into());
        self
    }

    /// Declare an applied profile URI.
    pub fn with_profile(mut self, uri: impl Into<String>) -> Self {
        self.profile.get_or_insert_default().push(uri.into());
        self
    }
}
