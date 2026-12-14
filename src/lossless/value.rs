use std::fmt;

use crate::pointer::Pointer;

/// A JSON number, kept as the text it was written with.
///
/// `1.10`, `1e5` and a number of forty digits all stay as they are, so a
/// document is written back with the numbers it was read with.
/// Two numbers are equal when their text is equal: `1.0` is not `1`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Number(String);

impl Number {
    /// A number from text the reader has already checked.
    pub(super) fn from_lexeme(lexeme: String) -> Self {
        Self(lexeme)
    }

    /// Read a number from its JSON text, such as `-12.5e3`.
    ///
    /// `None` when the text is not a JSON number.
    pub fn parse(text: &str) -> Option<Self> {
        match super::json::parse(text) {
            Ok(Value::Number(number)) if number.0 == text => Some(number),
            _ => None,
        }
    }

    /// A number from a float. `None` for NaN and the infinities, which JSON
    /// cannot express.
    pub fn from_f64(value: f64) -> Option<Self> {
        // The `Debug` form of a finite float is a JSON number that reads back
        // as the same float.
        value.is_finite().then(|| Self(format!("{value:?}")))
    }

    /// The number as it is written.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// True when the number is written without a fraction and an exponent.
    pub fn is_integer(&self) -> bool {
        !self.0.contains(['.', 'e', 'E'])
    }

    /// The number as an `i64`, when it is an integer that fits.
    pub fn as_i64(&self) -> Option<i64> {
        self.is_integer().then(|| self.0.parse().ok()).flatten()
    }

    /// The number as a `u64`, when it is an integer that fits.
    pub fn as_u64(&self) -> Option<u64> {
        self.is_integer().then(|| self.0.parse().ok()).flatten()
    }

    /// The nearest `f64`. A number too large for one gives an infinity.
    pub fn as_f64(&self) -> f64 {
        self.0.parse().unwrap_or(f64::NAN)
    }
}

impl fmt::Display for Number {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

macro_rules! number_from_integer {
    ($($integer:ty),*) => {$(
        impl From<$integer> for Number {
            fn from(value: $integer) -> Self {
                Self(value.to_string())
            }
        }

        impl From<$integer> for Value {
            fn from(value: $integer) -> Self {
                Self::Number(value.into())
            }
        }
    )*};
}

number_from_integer!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);

/// Any JSON value, with object members kept in document order.
///
/// This is the crate's own value type rather than `serde_json::Value`, so that
/// member order, repeated member names and the text of numbers survive, and
/// do so whether or not the `preserve-order` feature is on.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Value {
    /// `null`.
    #[default]
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// A number.
    Number(Number),
    /// A string.
    String(String),
    /// An array.
    Array(Vec<Value>),
    /// An object.
    Object(Object),
}

impl Value {
    /// The name of this value's JSON type, as used in diagnostics.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::Bool(_) => "boolean",
            Self::Number(_) => "number",
            Self::String(_) => "string",
            Self::Array(_) => "array",
            Self::Object(_) => "object",
        }
    }

    /// True for `null`.
    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    /// The boolean, if this is one.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(value) => Some(*value),
            _ => None,
        }
    }

    /// The number, if this is one.
    pub fn as_number(&self) -> Option<&Number> {
        match self {
            Self::Number(number) => Some(number),
            _ => None,
        }
    }

    /// The string, if this is one.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(text) => Some(text),
            _ => None,
        }
    }

    /// The elements, if this is an array.
    pub fn as_array(&self) -> Option<&[Value]> {
        match self {
            Self::Array(items) => Some(items),
            _ => None,
        }
    }

    /// The elements, if this is an array.
    pub fn as_array_mut(&mut self) -> Option<&mut Vec<Value>> {
        match self {
            Self::Array(items) => Some(items),
            _ => None,
        }
    }

    /// The members, if this is an object.
    pub fn as_object(&self) -> Option<&Object> {
        match self {
            Self::Object(object) => Some(object),
            _ => None,
        }
    }

    /// The members, if this is an object.
    pub fn as_object_mut(&mut self) -> Option<&mut Object> {
        match self {
            Self::Object(object) => Some(object),
            _ => None,
        }
    }

    /// The value a pointer leads to, starting from this one.
    pub fn pointer(&self, pointer: &Pointer) -> Option<&Value> {
        let mut value = self;
        for token in pointer.tokens() {
            value = match value {
                Self::Object(object) => object.get(&token)?,
                Self::Array(items) => items.get(array_index(&token)?)?,
                _ => return None,
            };
        }
        Some(value)
    }

    /// The value a pointer leads to, starting from this one.
    pub fn pointer_mut(&mut self, pointer: &Pointer) -> Option<&mut Value> {
        let mut value = self;
        for token in pointer.tokens() {
            value = match value {
                Self::Object(object) => object.get_mut(&token)?,
                Self::Array(items) => items.get_mut(array_index(&token)?)?,
                _ => return None,
            };
        }
        Some(value)
    }
}

/// Read a pointer token as an array index: digits only, with no leading zero.
pub(crate) fn array_index(token: &str) -> Option<usize> {
    if token.is_empty() || (token.len() > 1 && token.starts_with('0')) {
        return None;
    }
    if !token.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    token.parse().ok()
}

/// A JSON object whose members stay in document order.
///
/// A member name that occurs more than once is kept each time, so that such a
/// document is written back as it was read.
/// Lookups return the last occurrence, which is what JSON parsers commonly do.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Object {
    entries: Vec<(String, Value)>,
}

impl Object {
    /// An empty object.
    pub fn new() -> Self {
        Self::default()
    }

    /// How many members there are, counting repeated names each time.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when there are no members.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn position(&self, name: &str) -> Option<usize> {
        self.entries.iter().rposition(|(key, _)| key == name)
    }

    /// The value of a member.
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.position(name).map(|index| &self.entries[index].1)
    }

    /// The value of a member.
    pub fn get_mut(&mut self, name: &str) -> Option<&mut Value> {
        self.position(name).map(|index| &mut self.entries[index].1)
    }

    /// True when a member with this name exists.
    pub fn contains_key(&self, name: &str) -> bool {
        self.position(name).is_some()
    }

    /// Set a member, and return the value it had.
    ///
    /// An existing member keeps its position; a new one goes at the end.
    pub fn insert(&mut self, name: impl Into<String>, value: impl Into<Value>) -> Option<Value> {
        let name = name.into();
        let value = value.into();
        match self.position(&name) {
            Some(index) => Some(std::mem::replace(&mut self.entries[index].1, value)),
            None => {
                self.entries.push((name, value));
                None
            }
        }
    }

    /// Add a member at the end, even if one with this name exists already.
    pub fn push(&mut self, name: impl Into<String>, value: impl Into<Value>) {
        self.entries.push((name.into(), value.into()));
    }

    /// The value of a member, which is added with `default` if it is absent.
    pub fn get_or_insert_with(
        &mut self,
        name: &str,
        default: impl FnOnce() -> Value,
    ) -> &mut Value {
        let index = match self.position(name) {
            Some(index) => index,
            None => {
                self.entries.push((name.to_owned(), default()));
                self.entries.len() - 1
            }
        };
        &mut self.entries[index].1
    }

    /// Remove every member with this name, and return the last one's value.
    pub fn remove(&mut self, name: &str) -> Option<Value> {
        let mut removed = None;
        let mut index = 0;
        while index < self.entries.len() {
            if self.entries[index].0 == name {
                removed = Some(self.entries.remove(index).1);
            } else {
                index += 1;
            }
        }
        removed
    }

    /// Keep only the members the predicate accepts.
    pub fn retain(&mut self, mut keep: impl FnMut(&str, &Value) -> bool) {
        self.entries.retain(|(name, value)| keep(name, value));
    }

    /// The members in document order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.entries
            .iter()
            .map(|(name, value)| (name.as_str(), value))
    }

    /// The members in document order, with values that can be changed.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&str, &mut Value)> {
        self.entries
            .iter_mut()
            .map(|(name, value)| (name.as_str(), value))
    }

    /// The member names in document order.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|(name, _)| name.as_str())
    }

    /// The names that occur more than once, each reported once.
    pub fn duplicate_keys(&self) -> Vec<&str> {
        let mut seen = std::collections::HashSet::new();
        let mut duplicates = Vec::new();
        for name in self.keys() {
            if !seen.insert(name) && !duplicates.contains(&name) {
                duplicates.push(name);
            }
        }
        duplicates
    }
}

impl<K: Into<String>, V: Into<Value>> FromIterator<(K, V)> for Object {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(iter: I) -> Self {
        Self {
            entries: iter
                .into_iter()
                .map(|(name, value)| (name.into(), value.into()))
                .collect(),
        }
    }
}

impl IntoIterator for Object {
    type Item = (String, Value);
    type IntoIter = std::vec::IntoIter<(String, Value)>;

    fn into_iter(self) -> Self::IntoIter {
        self.entries.into_iter()
    }
}

impl From<Object> for Value {
    fn from(object: Object) -> Self {
        Self::Object(object)
    }
}

impl From<Vec<Value>> for Value {
    fn from(items: Vec<Value>) -> Self {
        Self::Array(items)
    }
}

impl From<&str> for Value {
    fn from(text: &str) -> Self {
        Self::String(text.to_owned())
    }
}

impl From<String> for Value {
    fn from(text: String) -> Self {
        Self::String(text)
    }
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<f64> for Value {
    /// A number that JSON cannot express (NaN, infinity) becomes `null`.
    fn from(value: f64) -> Self {
        Number::from_f64(value).map_or(Self::Null, Self::Number)
    }
}

impl<T: Into<Value>> From<Option<T>> for Value {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::Null, Into::into)
    }
}

impl From<serde_json::Value> for Value {
    fn from(value: serde_json::Value) -> Self {
        match value {
            serde_json::Value::Null => Self::Null,
            serde_json::Value::Bool(value) => Self::Bool(value),
            serde_json::Value::Number(number) => {
                Self::Number(Number::from_lexeme(number.to_string()))
            }
            serde_json::Value::String(text) => Self::String(text),
            serde_json::Value::Array(items) => {
                Self::Array(items.into_iter().map(Self::from).collect())
            }
            serde_json::Value::Object(map) => Self::Object(map.into_iter().collect()),
        }
    }
}

impl From<Value> for serde_json::Value {
    /// Of a member name that occurs more than once, the last value is kept.
    /// A number becomes an integer when it fits one and a float otherwise,
    /// and `null` when it is too large for a float.
    fn from(value: Value) -> Self {
        match value {
            Value::Null => Self::Null,
            Value::Bool(value) => Self::Bool(value),
            Value::Number(number) => {
                if let Some(value) = number.as_u64() {
                    Self::from(value)
                } else if let Some(value) = number.as_i64() {
                    Self::from(value)
                } else {
                    serde_json::Number::from_f64(number.as_f64()).map_or(Self::Null, Self::Number)
                }
            }
            Value::String(text) => Self::String(text),
            Value::Array(items) => Self::Array(items.into_iter().map(Self::from).collect()),
            Value::Object(object) => Self::Object(
                object
                    .into_iter()
                    .map(|(name, value)| (name, Self::from(value)))
                    .collect(),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(json: &str) -> Value {
        super::super::json::parse(json).unwrap()
    }

    fn write(value: &Value) -> String {
        super::super::json::write(value, false)
    }

    #[test]
    fn member_order() {
        let json = r#"{"zeta":1,"alpha":{"m":true,"b":null},"mid":[3,"x"]}"#;
        assert_eq!(write(&parse(json)), json);
    }

    #[test]
    fn repeated_member_names() {
        let json = r#"{"a":1,"b":2,"a":3}"#;
        let value = parse(json);
        let object = value.as_object().unwrap();

        assert_eq!(object.len(), 3);
        assert_eq!(object.get("a"), Some(&Value::from(3)));
        assert_eq!(object.duplicate_keys(), ["a"]);
        assert_eq!(write(&value), json);
    }

    #[test]
    fn insert_position() {
        let mut object: Object = [("first", 1), ("second", 2)].into_iter().collect();
        assert_eq!(object.insert("first", 10), Some(Value::from(1)));
        assert_eq!(object.insert("third", 3), None);
        assert_eq!(
            object.keys().collect::<Vec<_>>(),
            ["first", "second", "third"]
        );
    }

    #[test]
    fn remove_all_occurrences() {
        let mut value = parse(r#"{"a":1,"b":2,"a":3}"#);
        let object = value.as_object_mut().unwrap();
        assert_eq!(object.remove("a"), Some(Value::from(3)));
        assert_eq!(object.keys().collect::<Vec<_>>(), ["b"]);
        assert_eq!(object.remove("a"), None);
    }

    #[test]
    fn pointer_lookup() {
        let value = parse(r#"{"data":[{"a/b":{"~":7}}],"n":1}"#);
        let at = Pointer::root()
            .child("data")
            .index(0)
            .child("a/b")
            .child("~");
        assert_eq!(value.pointer(&at), Some(&Value::from(7)));
        assert_eq!(value.pointer(&Pointer::root()), Some(&value));
        assert_eq!(value.pointer(&Pointer::from("/data/1")), None);
        assert_eq!(value.pointer(&Pointer::from("/n/x")), None);
    }

    #[test]
    fn array_index_tokens() {
        assert_eq!(array_index("0"), Some(0));
        assert_eq!(array_index("12"), Some(12));
        assert_eq!(array_index("01"), None);
        assert_eq!(array_index("-1"), None);
        assert_eq!(array_index("+1"), None);
        assert_eq!(array_index(""), None);
    }

    #[test]
    fn serde_json_conversion() {
        let json = r#"{"a":[1,2.5,"x",null,true],"b":{}}"#;
        let ours = parse(json);
        let theirs: serde_json::Value = serde_json::from_str(json).unwrap();
        assert_eq!(serde_json::Value::from(ours.clone()), theirs);
        assert_eq!(serde_json::Value::from(Value::from(theirs.clone())), theirs);
    }

    #[test]
    fn number_accessors() {
        let integer = Number::parse("-42").unwrap();
        assert!(integer.is_integer());
        assert_eq!((integer.as_i64(), integer.as_u64()), (Some(-42), None));
        assert_eq!(integer.as_f64(), -42.0);

        let decimal = Number::parse("1.10").unwrap();
        assert!(!decimal.is_integer());
        assert_eq!((decimal.as_i64(), decimal.as_f64()), (None, 1.1));
        assert_eq!(decimal.to_string(), "1.10");

        let big = Number::parse("18446744073709551616").unwrap();
        assert_eq!(big.as_u64(), None);
        assert_eq!(big.as_f64(), 18446744073709551616.0);
        assert!(Number::parse("1e400").unwrap().as_f64().is_infinite());

        for text in ["", "1 ", " 1", "01", "abc", "\"1\"", "[1]", "1,2"] {
            assert_eq!(Number::parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn number_from_rust() {
        assert_eq!(Number::from(7u8).as_str(), "7");
        assert_eq!(Number::from(-7i64).as_str(), "-7");
        for float in [0.1, 1.0, -2.5e-8, 1e100, f64::MAX, f64::MIN_POSITIVE] {
            let number = Number::from_f64(float).unwrap();
            assert_eq!(Number::parse(number.as_str()), Some(number.clone()));
            assert_eq!(number.as_f64(), float);
        }
        assert_eq!(Number::from_f64(f64::INFINITY), None);
    }

    #[test]
    fn non_finite_float() {
        assert_eq!(Value::from(f64::NAN), Value::Null);
        assert_eq!(Value::from(1.5).kind(), "number");
    }
}
