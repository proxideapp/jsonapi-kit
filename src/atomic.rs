//! The [Atomic Operations](https://jsonapi.org/ext/atomic/) extension.
//!
//! A request of this extension carries `atomic:operations`, and its response
//! carries `atomic:results`.
//! [`Document`] keeps both in [`Document::unknown`], so a document with them
//! always round-trips; the functions here read and write them as typed values.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::document::{Document, PrimaryData};
use crate::error::{IdentifierError, JsonApiError};
use crate::identifier::ResourceIdentifier;
use crate::meta::Meta;
use crate::pointer::Pointer;
use crate::resource::Resource;

/// The URI that names the extension in `jsonapi.ext` and in the media type.
pub const ATOMIC_EXT_URI: &str = "https://jsonapi.org/ext/atomic";

/// The member that holds the operations of a request.
pub const OPERATIONS_MEMBER: &str = "atomic:operations";

/// The member that holds the results of a response.
pub const RESULTS_MEMBER: &str = "atomic:results";

/// What an operation does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OperationCode {
    /// Create a resource, or add members to a to-many relationship.
    Add,
    /// Update a resource, or replace a relationship.
    Update,
    /// Delete a resource, or remove members from a to-many relationship.
    Remove,
}

/// The target of an operation: a resource, or one of its relationships.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperationRef {
    /// The resource type.
    #[serde(rename = "type")]
    pub resource_type: String,
    /// The server-assigned id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The local id of a resource created earlier in the same request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lid: Option<String>,
    /// The relationship the operation targets, when it targets one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relationship: Option<String>,
}

impl OperationRef {
    /// A reference to a resource by `id`.
    pub fn new(resource_type: impl Into<String>, id: impl Into<String>) -> Self {
        Self {
            resource_type: resource_type.into(),
            id: Some(id.into()),
            lid: None,
            relationship: None,
        }
    }

    /// A reference to a resource created earlier in the request, by `lid`.
    pub fn local(resource_type: impl Into<String>, lid: impl Into<String>) -> Self {
        Self {
            resource_type: resource_type.into(),
            id: None,
            lid: Some(lid.into()),
            relationship: None,
        }
    }

    /// Target a relationship of the resource.
    pub fn with_relationship(mut self, relationship: impl Into<String>) -> Self {
        self.relationship = Some(relationship.into());
        self
    }
}

/// One operation of `atomic:operations`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Operation {
    /// What the operation does.
    pub op: OperationCode,
    /// The target, given as a reference. Must not coexist with `href`.
    #[serde(rename = "ref", default, skip_serializing_if = "Option::is_none")]
    pub target: Option<OperationRef>,
    /// The target, given as a URI. Must not coexist with `ref`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub href: Option<String>,
    /// The operation's primary data: resources, or resource identifiers when
    /// the target is a relationship.
    #[serde(
        default,
        deserialize_with = "crate::de::primary_data",
        skip_serializing_if = "Option::is_none"
    )]
    pub data: Option<PrimaryData>,
    /// Non-standard meta-information about the operation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meta: Option<Meta>,
}

impl Operation {
    fn new(op: OperationCode) -> Self {
        Self {
            op,
            target: None,
            href: None,
            data: None,
            meta: None,
        }
    }

    /// Create a resource.
    pub fn add(resource: Resource) -> Self {
        Self {
            data: Some(PrimaryData::one(resource)),
            ..Self::new(OperationCode::Add)
        }
    }

    /// Update a resource. The resource's own type and id name the target.
    pub fn update(resource: Resource) -> Self {
        Self {
            data: Some(PrimaryData::one(resource)),
            ..Self::new(OperationCode::Update)
        }
    }

    /// Delete a resource.
    pub fn remove(target: OperationRef) -> Self {
        Self {
            target: Some(target),
            ..Self::new(OperationCode::Remove)
        }
    }

    /// Add members to a to-many relationship.
    pub fn add_to_relationship(
        target: OperationRef,
        members: impl IntoIterator<Item = ResourceIdentifier>,
    ) -> Self {
        Self {
            target: Some(target),
            data: Some(PrimaryData::identifiers_of(members)),
            ..Self::new(OperationCode::Add)
        }
    }

    /// Replace a to-one relationship, or empty it with `None`.
    pub fn update_to_one(target: OperationRef, member: Option<ResourceIdentifier>) -> Self {
        Self {
            target: Some(target),
            data: Some(member.map_or(PrimaryData::Null, PrimaryData::identifier)),
            ..Self::new(OperationCode::Update)
        }
    }

    /// Replace every member of a to-many relationship.
    pub fn update_to_many(
        target: OperationRef,
        members: impl IntoIterator<Item = ResourceIdentifier>,
    ) -> Self {
        Self {
            target: Some(target),
            data: Some(PrimaryData::identifiers_of(members)),
            ..Self::new(OperationCode::Update)
        }
    }

    /// Remove members from a to-many relationship.
    pub fn remove_from_relationship(
        target: OperationRef,
        members: impl IntoIterator<Item = ResourceIdentifier>,
    ) -> Self {
        Self {
            target: Some(target),
            data: Some(PrimaryData::identifiers_of(members)),
            ..Self::new(OperationCode::Remove)
        }
    }

    /// Check the rules the extension states for one operation.
    ///
    /// `at` is where the operation is in its document, so that the problems
    /// point into the document.
    pub fn problems(&self, at: &Pointer) -> Vec<JsonApiError> {
        let mut problems = Vec::new();

        if self.target.is_some() && self.href.is_some() {
            problems.push(JsonApiError::MutuallyExclusive {
                pointer: at.clone(),
                first: "ref",
                second: "href",
            });
        }

        if let Some(target) = &self.target {
            let ref_at = at.child("ref");
            if target.resource_type.is_empty() {
                problems.push(JsonApiError::MissingMember {
                    pointer: ref_at.clone(),
                    member: "type",
                });
            }
            match (target.id.is_some(), target.lid.is_some()) {
                (true, true) => problems.push(JsonApiError::InvalidIdentifier {
                    pointer: ref_at,
                    reason: IdentifierError::BothIds,
                }),
                // Only a new resource can go without an id, and it has no
                // relationship to target yet.
                (false, false) if target.relationship.is_some() => {
                    problems.push(JsonApiError::InvalidIdentifier {
                        pointer: ref_at,
                        reason: IdentifierError::NoId,
                    });
                }
                _ => {}
            }
        }

        let has_target = self.target.is_some() || self.href.is_some();
        match self.op {
            OperationCode::Remove if !has_target => {
                problems.push(JsonApiError::MissingOneOf {
                    pointer: at.clone(),
                    members: &["ref", "href"],
                });
            }
            OperationCode::Add | OperationCode::Update if self.data.is_none() => {
                problems.push(JsonApiError::MissingMember {
                    pointer: at.clone(),
                    member: "data",
                });
            }
            _ => {}
        }

        problems
    }
}

/// One result of `atomic:results`.
///
/// An operation that returns nothing has an empty result object.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OperationResult {
    /// The resource the operation created or changed.
    #[serde(
        default,
        deserialize_with = "crate::de::primary_data",
        skip_serializing_if = "Option::is_none"
    )]
    pub data: Option<PrimaryData>,
    /// Non-standard meta-information about the result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meta: Option<Meta>,
}

impl OperationResult {
    /// A result that carries one resource.
    pub fn resource(resource: Resource) -> Self {
        Self {
            data: Some(PrimaryData::one(resource)),
            meta: None,
        }
    }

    /// The result of an operation that returns nothing.
    pub fn empty() -> Self {
        Self::default()
    }
}

/// Read a member that must be an array of `T`.
fn read<T: serde::de::DeserializeOwned>(
    value: &Value,
    member: &'static str,
) -> Result<Vec<T>, JsonApiError> {
    let at = Pointer::root().child(member);
    let Value::Array(items) = value else {
        return Err(JsonApiError::UnexpectedType {
            pointer: at,
            expected: "array",
            found: kind(value),
        });
    };
    items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            T::deserialize(item).map_err(|error| JsonApiError::Serialize {
                pointer: at.index(i),
                message: error.to_string(),
            })
        })
        .collect()
}

fn kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn write<T: Serialize>(items: &[T], member: &'static str) -> Result<Value, JsonApiError> {
    serde_json::to_value(items).map_err(|error| JsonApiError::Serialize {
        pointer: Pointer::root().child(member),
        message: error.to_string(),
    })
}

/// The problems of an `atomic:operations` value: its shape, and the rules of
/// each operation.
pub(crate) fn operations_problems(value: &Value) -> Vec<JsonApiError> {
    let at = Pointer::root().child(OPERATIONS_MEMBER);
    match read::<Operation>(value, OPERATIONS_MEMBER) {
        Ok(operations) => operations
            .iter()
            .enumerate()
            .flat_map(|(i, operation)| operation.problems(&at.index(i)))
            .collect(),
        Err(error) => vec![error],
    }
}

/// The problems of an `atomic:results` value.
pub(crate) fn results_problems(value: &Value) -> Vec<JsonApiError> {
    match read::<OperationResult>(value, RESULTS_MEMBER) {
        Ok(_) => Vec::new(),
        Err(error) => vec![error],
    }
}

impl Document {
    /// A request document that carries these operations.
    pub fn from_atomic_operations(operations: &[Operation]) -> Result<Self, JsonApiError> {
        let mut document = Self::default();
        document.set_atomic_operations(operations)?;
        Ok(document)
    }

    /// A response document that carries these results.
    pub fn from_atomic_results(results: &[OperationResult]) -> Result<Self, JsonApiError> {
        let mut document = Self::default();
        document.set_atomic_results(results)?;
        Ok(document)
    }

    /// The operations of `atomic:operations`.
    ///
    /// `None` when the document has no such member, and an error when the
    /// member does not have the shape the extension gives it.
    pub fn atomic_operations(&self) -> Option<Result<Vec<Operation>, JsonApiError>> {
        let value = self.unknown.get(OPERATIONS_MEMBER)?;
        Some(read(value, OPERATIONS_MEMBER))
    }

    /// The results of `atomic:results`.
    pub fn atomic_results(&self) -> Option<Result<Vec<OperationResult>, JsonApiError>> {
        let value = self.unknown.get(RESULTS_MEMBER)?;
        Some(read(value, RESULTS_MEMBER))
    }

    /// Set `atomic:operations`.
    pub fn set_atomic_operations(&mut self, operations: &[Operation]) -> Result<(), JsonApiError> {
        let value = write(operations, OPERATIONS_MEMBER)?;
        self.unknown.insert(OPERATIONS_MEMBER.to_owned(), value);
        Ok(())
    }

    /// Set `atomic:results`.
    pub fn set_atomic_results(&mut self, results: &[OperationResult]) -> Result<(), JsonApiError> {
        let value = write(results, RESULTS_MEMBER)?;
        self.unknown.insert(RESULTS_MEMBER.to_owned(), value);
        Ok(())
    }
}
