//! Deserialize JSON:API `data` (absent / null / one / many).
//!
//! Not `#[serde(untagged)]`: that loses line/column and cannot tell `null` from absent.

use std::marker::PhantomData;

use serde::de::value::{MapAccessDeserializer, SeqAccessDeserializer};
use serde::de::{MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};

use crate::document::PrimaryData;
use crate::linkage::Linkage;

/// A JSON value that is `null`, one `T`, or an array of `T`.
pub(crate) enum NullOneMany<T> {
    /// The member was present and `null`.
    Null,
    /// The member held a single object.
    One(T),
    /// The member held an array, possibly empty.
    Many(Vec<T>),
}

struct NullOneManyVisitor<T>(PhantomData<T>);

impl<'de, T: Deserialize<'de>> Visitor<'de> for NullOneManyVisitor<T> {
    type Value = NullOneMany<T>;

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("null, an object, or an array of objects")
    }

    fn visit_unit<E: serde::de::Error>(self) -> Result<Self::Value, E> {
        Ok(NullOneMany::Null)
    }

    // A self-describing format may route null through `Option`'s hooks rather
    // than `visit_unit`. `Document`'s `#[serde(flatten)]` in particular routes
    // sibling members through serde's `ContentDeserializer`, so both paths must
    // land on the same value.
    fn visit_none<E: serde::de::Error>(self) -> Result<Self::Value, E> {
        Ok(NullOneMany::Null)
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_any(self)
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
        T::deserialize(MapAccessDeserializer::new(map)).map(NullOneMany::One)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
        Vec::<T>::deserialize(SeqAccessDeserializer::new(seq)).map(NullOneMany::Many)
    }
}

/// Read a null/one/many member, discriminating purely on JSON shape.
pub(crate) fn null_one_many<'de, D, T>(deserializer: D) -> Result<NullOneMany<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    deserializer.deserialize_any(NullOneManyVisitor(PhantomData))
}

/// Deserialize a relationship's `data`, keeping absent distinct from `null`.
///
/// This always returns `Some`: `#[serde(default)]` supplies `None` when the
/// member is absent, so reaching this function at all proves it was present.
pub(crate) fn linkage<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Linkage>, D::Error> {
    Ok(Some(match null_one_many(deserializer)? {
        NullOneMany::Null => Linkage::ToOneEmpty,
        NullOneMany::One(identifier) => Linkage::ToOne(identifier),
        NullOneMany::Many(identifiers) => Linkage::ToMany(identifiers),
    }))
}

/// Deserialize a document's top-level `data`, keeping absent distinct from
/// `null`.
///
/// Always returns `Some`, for the same reason [`linkage`] does.
pub(crate) fn primary_data<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<PrimaryData>, D::Error> {
    Ok(Some(match null_one_many(deserializer)? {
        NullOneMany::Null => PrimaryData::Null,
        NullOneMany::One(resource) => PrimaryData::One(Box::new(resource)),
        NullOneMany::Many(resources) => PrimaryData::Many(resources),
    }))
}

#[cfg(test)]
mod tests {
    use crate::linkage::Linkage;
    use crate::relationship::Relationship;

    /// Parse a relationship and return just its linkage state.
    fn data_of(json: &str) -> Option<Linkage> {
        serde_json::from_str::<Relationship>(json).unwrap().data
    }

    #[test]
    fn four_states() {
        assert_eq!(data_of(r#"{"meta":{}}"#), None);
        assert_eq!(data_of(r#"{"data":null}"#), Some(Linkage::ToOneEmpty));
        assert_eq!(
            data_of(r#"{"data":{"type":"people","id":"9"}}"#),
            Some(Linkage::ToOne(crate::ResourceIdentifier::new(
                "people", "9"
            )))
        );
        assert_eq!(data_of(r#"{"data":[]}"#), Some(Linkage::ToMany(Vec::new())));
        assert_eq!(
            data_of(r#"{"data":[{"type":"tags","id":"1"}]}"#),
            Some(Linkage::ToMany(vec![crate::ResourceIdentifier::new(
                "tags", "1"
            )]))
        );
    }

    #[test]
    fn scalar_linkage() {
        assert!(serde_json::from_str::<Relationship>(r#"{"data":42}"#).is_err());
        assert!(serde_json::from_str::<Relationship>(r#"{"data":"nope"}"#).is_err());
    }
}
