use crate::pointer::Pointer;

/// Errors produced when parsing, validating, or building JSON:API documents.
///
/// Every variant that refers to a location inside a document carries a
/// [`Pointer`] to the offending member. This is the representation the
/// specification itself uses for `error.source.pointer`, so a validation
/// failure converts straight into a wire-ready
/// [`ErrorObject`](crate::ErrorObject).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonApiError {
    /// The input was not well-formed JSON.
    Json {
        /// The underlying parser message.
        message: String,
        /// One-based line at which the failure occurred.
        line: usize,
        /// One-based column at which the failure occurred.
        column: usize,
    },
    /// A member held a JSON value of the wrong type.
    UnexpectedType {
        /// Location of the offending member.
        pointer: Pointer,
        /// The kind of value the specification requires.
        expected: &'static str,
        /// The kind of value that was found.
        found: &'static str,
    },
    /// A member required by the specification was absent.
    MissingMember {
        /// Location of the object that should have carried the member.
        pointer: Pointer,
        /// Name of the missing member.
        member: &'static str,
    },
    /// Two members the specification forbids from coexisting were both present.
    MutuallyExclusive {
        /// Location of the object carrying both members.
        pointer: Pointer,
        /// The first of the two conflicting members.
        first: &'static str,
        /// The second of the two conflicting members.
        second: &'static str,
    },
    /// None of a set of members was present, but at least one is required.
    MissingOneOf {
        /// Location of the object missing all of them.
        pointer: Pointer,
        /// The members of which at least one is required.
        members: &'static [&'static str],
    },
    /// A member name violated the specification's member-name character rules.
    InvalidMemberName {
        /// Location of the offending member.
        pointer: Pointer,
        /// The rejected name.
        name: String,
        /// Which rule the name broke.
        reason: MemberNameError,
    },
    /// A member name is reserved, or collides across a shared namespace.
    ReservedMemberName {
        /// Location of the offending member.
        pointer: Pointer,
        /// The rejected name.
        name: String,
        /// Which rule the name broke.
        reason: ReservedNameError,
    },
    /// A resource identifier supplied neither `id` nor `lid`, or supplied both.
    InvalidIdentifier {
        /// Location of the offending identifier.
        pointer: Pointer,
        /// Which rule the identifier broke.
        reason: IdentifierError,
    },
    /// A top-level member is not defined by the base specification.
    UnknownMember {
        /// Location of the offending member.
        pointer: Pointer,
        /// The undefined member name.
        name: String,
    },
    /// Two resource objects in one document share the same type and id.
    DuplicateResource {
        /// Location of the later of the two resources.
        pointer: Pointer,
        /// The shared resource type.
        resource_type: String,
        /// The shared id.
        id: String,
    },
    /// An `included` resource is not reachable from the primary data.
    UnreferencedInclude {
        /// Location of the unreachable resource.
        pointer: Pointer,
        /// The unreachable resource's type.
        resource_type: String,
        /// The unreachable resource's id.
        id: String,
    },
    /// Resource linkage points at a resource the document does not contain.
    DanglingLinkage {
        /// Location of the offending identifier.
        pointer: Pointer,
        /// The unresolvable resource type.
        resource_type: String,
        /// The unresolvable id.
        id: String,
    },
    /// A member name occurs more than once in one object.
    DuplicateMember {
        /// Location of the member.
        pointer: Pointer,
        /// The repeated name.
        name: String,
    },
    /// An edit named a location the document does not have.
    NotFound {
        /// The location that does not exist.
        pointer: Pointer,
    },
    /// A value could not be serialized into a document member.
    Serialize {
        /// Location the value was destined for.
        pointer: Pointer,
        /// The underlying serializer message.
        message: String,
    },
    /// An include path or fieldset query parameter was malformed.
    InvalidQuery {
        /// The parameter that could not be parsed.
        parameter: String,
        /// What was wrong with it.
        message: String,
    },
}

/// Why a member name is not a legal JSON:API member name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberNameError {
    /// The name was empty; names must contain at least one character.
    Empty,
    /// The name contained a character outside the permitted set.
    ForbiddenCharacter(char),
    /// The name began or ended with `-`, `_`, or a space.
    BadBoundary(char),
}

/// Why a member name is reserved or conflicting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReservedNameError {
    /// `attributes` and `relationships` must not contain `type` or `id`.
    ReservedByResource,
    /// The same name appears in both `attributes` and `relationships`.
    SharedNamespaceCollision,
}

/// Why a resource identifier is not usable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdentifierError {
    /// Neither `id` nor `lid` was present.
    NoId,
    /// Both `id` and `lid` were present.
    BothIds,
}

impl JsonApiError {
    /// The location this error refers to, when it refers to one.
    ///
    /// [`JsonApiError::Json`] and [`JsonApiError::InvalidQuery`] describe
    /// input that never became a document, so they have no pointer.
    pub fn pointer(&self) -> Option<&Pointer> {
        match self {
            Self::Json { .. } | Self::InvalidQuery { .. } => None,
            Self::UnexpectedType { pointer, .. }
            | Self::MissingMember { pointer, .. }
            | Self::MutuallyExclusive { pointer, .. }
            | Self::MissingOneOf { pointer, .. }
            | Self::InvalidMemberName { pointer, .. }
            | Self::ReservedMemberName { pointer, .. }
            | Self::InvalidIdentifier { pointer, .. }
            | Self::UnknownMember { pointer, .. }
            | Self::DuplicateResource { pointer, .. }
            | Self::UnreferencedInclude { pointer, .. }
            | Self::DanglingLinkage { pointer, .. }
            | Self::DuplicateMember { pointer, .. }
            | Self::NotFound { pointer }
            | Self::Serialize { pointer, .. } => Some(pointer),
        }
    }
}

impl std::fmt::Display for JsonApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Json { message, .. } => write!(f, "invalid json: {message}"),
            Self::UnexpectedType {
                pointer,
                expected,
                found,
            } => {
                write!(f, "expected {expected} at {}, found {found}", at(pointer))
            }
            Self::MissingMember { pointer, member } => {
                write!(f, "missing required member `{member}` at {}", at(pointer))
            }
            Self::MutuallyExclusive {
                pointer,
                first,
                second,
            } => {
                write!(
                    f,
                    "`{first}` and `{second}` must not coexist at {}",
                    at(pointer)
                )
            }
            Self::MissingOneOf { pointer, members } => {
                write!(
                    f,
                    "at least one of `{}` is required at {}",
                    members.join("`, `"),
                    at(pointer)
                )
            }
            Self::InvalidMemberName {
                pointer,
                name,
                reason,
            } => {
                write!(
                    f,
                    "invalid member name `{name}` at {}: {reason}",
                    at(pointer)
                )
            }
            Self::ReservedMemberName {
                pointer,
                name,
                reason,
            } => {
                write!(
                    f,
                    "reserved member name `{name}` at {}: {reason}",
                    at(pointer)
                )
            }
            Self::InvalidIdentifier { pointer, reason } => {
                write!(
                    f,
                    "invalid resource identifier at {}: {reason}",
                    at(pointer)
                )
            }
            Self::UnknownMember { pointer, name } => {
                write!(f, "unknown top-level member `{name}` at {}", at(pointer))
            }
            Self::DuplicateResource {
                pointer,
                resource_type,
                id,
            } => {
                write!(
                    f,
                    "duplicate resource `{resource_type}:{id}` at {}",
                    at(pointer)
                )
            }
            Self::UnreferencedInclude {
                pointer,
                resource_type,
                id,
            } => {
                write!(
                    f,
                    "included resource `{resource_type}:{id}` at {} is not referenced by any linkage",
                    at(pointer)
                )
            }
            Self::DanglingLinkage {
                pointer,
                resource_type,
                id,
            } => {
                write!(
                    f,
                    "linkage at {} refers to `{resource_type}:{id}`, which the document does not contain",
                    at(pointer)
                )
            }
            Self::DuplicateMember { pointer, name } => {
                write!(
                    f,
                    "member `{name}` occurs more than once at {}",
                    at(pointer)
                )
            }
            Self::NotFound { pointer } => {
                write!(f, "the document has nothing at {}", at(pointer))
            }
            Self::Serialize { pointer, message } => {
                write!(f, "cannot serialize value at {}: {message}", at(pointer))
            }
            Self::InvalidQuery { parameter, message } => {
                write!(f, "invalid query parameter `{parameter}`: {message}")
            }
        }
    }
}

impl std::fmt::Display for MemberNameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => write!(f, "member names must not be empty"),
            Self::ForbiddenCharacter(ch) => write!(f, "`{ch}` is not permitted in a member name"),
            Self::BadBoundary(ch) => {
                write!(f, "`{ch}` may not be the first or last character")
            }
        }
    }
}

impl std::fmt::Display for ReservedNameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ReservedByResource => {
                write!(f, "`type` and `id` are reserved by the resource object")
            }
            Self::SharedNamespaceCollision => {
                write!(f, "attributes and relationships share a namespace")
            }
        }
    }
}

impl std::fmt::Display for IdentifierError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoId => write!(f, "one of `id` or `lid` is required"),
            Self::BothIds => write!(f, "`id` and `lid` must not both be present"),
        }
    }
}

// `source()` is deliberately not implemented for the wrapped `serde_json`
// errors: `serde_json::Error` is neither `Clone` nor `PartialEq`, and
// `ValidationReport` needs to collect and compare these. `message`, `line`,
// and `column` preserve everything the source chain would have reported.
impl std::error::Error for JsonApiError {}
impl std::error::Error for MemberNameError {}
impl std::error::Error for ReservedNameError {}
impl std::error::Error for IdentifierError {}

impl From<serde_json::Error> for JsonApiError {
    fn from(e: serde_json::Error) -> Self {
        Self::Json {
            line: e.line(),
            column: e.column(),
            message: e.to_string(),
        }
    }
}

/// Render a pointer for a human-readable message.
fn at(pointer: &Pointer) -> &str {
    if pointer.is_root() {
        "the document root"
    } else {
        pointer.as_str()
    }
}
