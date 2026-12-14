use serde::{Deserialize, Serialize};

/// RFC 6901 pointer (`error.source.pointer`). [`child`](Pointer::child) escapes `~`/`/`.
///
/// # Example
///
/// ```
/// use jsonapi_kit::Pointer;
///
/// let at = Pointer::root().child("data").index(0).child("relationships");
/// assert_eq!(at.as_str(), "/data/0/relationships");
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Pointer(String);

impl Pointer {
    /// The document-root pointer (the empty string).
    pub fn root() -> Self {
        Self(String::new())
    }

    /// Append an object member name, escaping `~` as `~0` and `/` as `~1`.
    pub fn child(&self, token: &str) -> Self {
        let mut out = String::with_capacity(self.0.len() + token.len() + 1);
        out.push_str(&self.0);
        out.push('/');
        push_escaped(&mut out, token);
        Self(out)
    }

    /// Append an array index.
    pub fn index(&self, index: usize) -> Self {
        Self(format!("{}/{index}", self.0))
    }

    /// True when this pointer refers to the document root.
    pub fn is_root(&self) -> bool {
        self.0.is_empty()
    }

    /// The pointer in RFC 6901 string form.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The unescaped reference tokens, outermost first.
    ///
    /// Yields nothing for the root pointer.
    pub fn tokens(&self) -> impl Iterator<Item = String> + '_ {
        // Splitting the root pointer yields a single empty segment, which the
        // skip discards, so the root correctly produces no tokens.
        self.0.split('/').skip(1).map(unescape)
    }
}

/// Append `token` to `out`, escaping the two characters RFC 6901 reserves.
///
/// `~` must be escaped before `/`, otherwise the `~1` produced by a literal
/// slash would itself be rewritten into `~01`.
fn push_escaped(out: &mut String, token: &str) {
    for ch in token.chars() {
        match ch {
            '~' => out.push_str("~0"),
            '/' => out.push_str("~1"),
            _ => out.push(ch),
        }
    }
}

/// Reverse [`push_escaped`] for a single reference token.
///
/// `~1` must be unescaped before `~0`, otherwise a literal `~1` in the source
/// (encoded as `~01`) would decode to a slash.
fn unescape(token: &str) -> String {
    token.replace("~1", "/").replace("~0", "~")
}

impl std::fmt::Display for Pointer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<String> for Pointer {
    fn from(pointer: String) -> Self {
        Self(pointer)
    }
}

impl From<&str> for Pointer {
    fn from(pointer: &str) -> Self {
        Self(pointer.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_order() {
        let mut out = String::new();
        push_escaped(&mut out, "a/b");
        assert_eq!(out, "a~1b");

        let mut out = String::new();
        push_escaped(&mut out, "a~b");
        assert_eq!(out, "a~0b");

        // A literal `~1` must survive as `~01`, not collapse into a slash.
        let mut out = String::new();
        push_escaped(&mut out, "a~1b");
        assert_eq!(out, "a~01b");
    }

    #[test]
    fn unescape_order() {
        assert_eq!(unescape("a~1b"), "a/b");
        assert_eq!(unescape("a~0b"), "a~b");
        assert_eq!(unescape("a~01b"), "a~1b");
    }

    #[test]
    fn escape_round_trip() {
        for token in ["", "plain", "a/b", "a~b", "~0", "~1", "~01", "//~~"] {
            let mut escaped = String::new();
            push_escaped(&mut escaped, token);
            assert_eq!(unescape(&escaped), token, "failed for {token:?}");
        }
    }
}
