use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Free-form, non-standard members attached to almost any JSON:API object.
///
/// The specification places no restriction on `meta` contents beyond the
/// member-name rules, so this is a transparent newtype over
/// [`serde_json::Map`] and derefs to it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Meta(pub Map<String, Value>);

/// A resource object's `attributes`: its data, minus identity and linkage.
///
/// Attributes share a namespace with relationships and must not contain
/// members named `type` or `id`. Both rules are enforced by
/// [`Document::validate`](crate::Document::validate) rather than at parse time,
/// so a malformed document can still be inspected and reported on.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Attributes(pub Map<String, Value>);

/// Generate the shared surface of the two transparent `serde_json::Map`
/// newtypes. They differ only in documentation and in which spec rules apply.
macro_rules! json_object_newtype {
    ($name:ident) => {
        impl $name {
            /// An empty object.
            pub fn new() -> Self {
                Self(Map::new())
            }

            /// True when the object holds no members.
            ///
            /// Defined inherently rather than through the `Deref`, because
            /// serde's `skip_serializing_if` calls it by path.
            pub fn is_empty(&self) -> bool {
                self.0.is_empty()
            }

            /// Number of members.
            pub fn len(&self) -> usize {
                self.0.len()
            }

            /// Insert a member, returning the value it replaced.
            pub fn insert(
                &mut self,
                key: impl Into<String>,
                value: impl Into<Value>,
            ) -> Option<Value> {
                self.0.insert(key.into(), value.into())
            }

            /// Deserialize a member into a concrete type.
            ///
            /// Returns `None` when the member is absent or does not deserialize
            /// into `T`.
            pub fn get_as<T: serde::de::DeserializeOwned>(&self, name: &str) -> Option<T> {
                serde_json::from_value(self.0.get(name)?.clone()).ok()
            }

            /// The underlying map.
            pub fn as_map(&self) -> &Map<String, Value> {
                &self.0
            }

            /// Take ownership of the underlying map.
            pub fn into_map(self) -> Map<String, Value> {
                self.0
            }
        }

        impl std::ops::Deref for $name {
            type Target = Map<String, Value>;

            fn deref(&self) -> &Self::Target {
                &self.0
            }
        }

        impl std::ops::DerefMut for $name {
            fn deref_mut(&mut self) -> &mut Self::Target {
                &mut self.0
            }
        }

        impl From<Map<String, Value>> for $name {
            fn from(map: Map<String, Value>) -> Self {
                Self(map)
            }
        }

        impl<K: Into<String>, V: Into<Value>> FromIterator<(K, V)> for $name {
            fn from_iter<I: IntoIterator<Item = (K, V)>>(iter: I) -> Self {
                Self(
                    iter.into_iter()
                        .map(|(k, v)| (k.into(), v.into()))
                        .collect(),
                )
            }
        }
    };
}

json_object_newtype!(Meta);
json_object_newtype!(Attributes);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_as() {
        let attributes: Attributes = [("title", "Rust"), ("author", "Dan")].into_iter().collect();

        assert_eq!(attributes.get_as::<String>("title").unwrap(), "Rust");
        assert_eq!(attributes.get_as::<u32>("title"), None);
        assert_eq!(attributes.get_as::<String>("missing"), None);
    }

    #[test]
    fn deref() {
        let mut meta = Meta::new();
        meta.insert("count", 3);

        assert_eq!(meta.len(), 1);
        assert!(meta.contains_key("count"));
    }
}
