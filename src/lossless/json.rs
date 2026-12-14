//! A JSON reader and writer that keep what `serde_json` does not.
//!
//! `serde_json` turns a number into an `f64` or an integer, so `1.10` is
//! written back as `1.1`, and a number with more digits than an `f64` holds
//! comes back as a different number.
//! This reader keeps every number as the text it was written with, and keeps
//! every member of an object in order, repeated names included.

use crate::error::JsonApiError;

use super::value::{Number, Object, Value};

/// How deeply arrays and objects may nest. `serde_json` has the same limit.
const MAX_DEPTH: usize = 128;

/// Parse JSON text.
pub(crate) fn parse(text: &str) -> Result<Value, JsonApiError> {
    let mut reader = Reader {
        text,
        bytes: text.as_bytes(),
        at: 0,
        depth: 0,
    };
    reader.skip_whitespace();
    let value = reader.value()?;
    reader.skip_whitespace();
    if reader.at < reader.bytes.len() {
        return Err(reader.error("trailing characters"));
    }
    Ok(value)
}

/// Parse JSON bytes, which must be UTF-8.
pub(crate) fn parse_slice(bytes: &[u8]) -> Result<Value, JsonApiError> {
    match std::str::from_utf8(bytes) {
        Ok(text) => parse(text),
        Err(error) => {
            let (line, column) = position(&bytes[..error.valid_up_to()]);
            Err(JsonApiError::Json {
                message: format!("invalid UTF-8 at line {line} column {column}"),
                line,
                column,
            })
        }
    }
}

/// The one-based line and column that follow `before`.
fn position(before: &[u8]) -> (usize, usize) {
    let line = before.iter().filter(|&&byte| byte == b'\n').count() + 1;
    let line_start = before
        .iter()
        .rposition(|&byte| byte == b'\n')
        .map_or(0, |index| index + 1);
    (line, before.len() - line_start + 1)
}

struct Reader<'a> {
    text: &'a str,
    bytes: &'a [u8],
    at: usize,
    depth: usize,
}

impl Reader<'_> {
    fn error(&self, what: &str) -> JsonApiError {
        let (line, column) = position(&self.bytes[..self.at.min(self.bytes.len())]);
        JsonApiError::Json {
            message: format!("{what} at line {line} column {column}"),
            line,
            column,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }

    fn literal(&mut self, word: &str, value: Value) -> Result<Value, JsonApiError> {
        if self.bytes[self.at..].starts_with(word.as_bytes()) {
            self.at += word.len();
            Ok(value)
        } else {
            Err(self.error("expected a value"))
        }
    }

    fn value(&mut self) -> Result<Value, JsonApiError> {
        match self.peek() {
            None => Err(self.error("unexpected end of input")),
            Some(b'n') => self.literal("null", Value::Null),
            Some(b't') => self.literal("true", Value::Bool(true)),
            Some(b'f') => self.literal("false", Value::Bool(false)),
            Some(b'"') => self.string().map(Value::String),
            Some(b'[') => self.array(),
            Some(b'{') => self.object(),
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(_) => Err(self.error("expected a value")),
        }
    }

    fn enter(&mut self) -> Result<(), JsonApiError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(self.error("recursion limit exceeded"));
        }
        // Step over the `[` or `{`.
        self.at += 1;
        self.skip_whitespace();
        Ok(())
    }

    fn array(&mut self) -> Result<Value, JsonApiError> {
        self.enter()?;
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.at += 1;
            self.depth -= 1;
            return Ok(Value::Array(items));
        }
        loop {
            items.push(self.value()?);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => {
                    self.at += 1;
                    self.skip_whitespace();
                }
                Some(b']') => {
                    self.at += 1;
                    self.depth -= 1;
                    return Ok(Value::Array(items));
                }
                Some(_) => return Err(self.error("expected `,` or `]`")),
                None => return Err(self.error("unexpected end of input")),
            }
        }
    }

    fn object(&mut self) -> Result<Value, JsonApiError> {
        self.enter()?;
        let mut object = Object::new();
        if self.peek() == Some(b'}') {
            self.at += 1;
            self.depth -= 1;
            return Ok(Value::Object(object));
        }
        loop {
            if self.peek() != Some(b'"') {
                return Err(self.error("expected a member name"));
            }
            let name = self.string()?;
            self.skip_whitespace();
            if self.peek() != Some(b':') {
                return Err(self.error("expected `:`"));
            }
            self.at += 1;
            self.skip_whitespace();
            let value = self.value()?;
            object.push(name, value);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => {
                    self.at += 1;
                    self.skip_whitespace();
                }
                Some(b'}') => {
                    self.at += 1;
                    self.depth -= 1;
                    return Ok(Value::Object(object));
                }
                Some(_) => return Err(self.error("expected `,` or `}`")),
                None => return Err(self.error("unexpected end of input")),
            }
        }
    }

    fn digits(&mut self) -> usize {
        let start = self.at;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.at += 1;
        }
        self.at - start
    }

    fn number(&mut self) -> Result<Value, JsonApiError> {
        let start = self.at;
        if self.peek() == Some(b'-') {
            self.at += 1;
        }
        match self.peek() {
            Some(b'0') => self.at += 1,
            Some(b'1'..=b'9') => {
                self.digits();
            }
            _ => return Err(self.error("expected a digit")),
        }
        if matches!(self.peek(), Some(b'0'..=b'9')) {
            return Err(self.error("a number may not have a leading zero"));
        }
        if self.peek() == Some(b'.') {
            self.at += 1;
            if self.digits() == 0 {
                return Err(self.error("expected a digit after `.`"));
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.at += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.at += 1;
            }
            if self.digits() == 0 {
                return Err(self.error("expected a digit in the exponent"));
            }
        }
        Ok(Value::Number(Number::from_lexeme(
            self.text[start..self.at].to_owned(),
        )))
    }

    fn hex4(&mut self) -> Result<u32, JsonApiError> {
        let Some(digits) = self.bytes.get(self.at..self.at + 4) else {
            return Err(self.error("unexpected end of input in `\\u` escape"));
        };
        let mut code = 0;
        for &digit in digits {
            let Some(value) = (digit as char).to_digit(16) else {
                return Err(self.error("expected four hex digits after `\\u`"));
            };
            code = code * 16 + value;
        }
        self.at += 4;
        Ok(code)
    }

    fn string(&mut self) -> Result<String, JsonApiError> {
        // Step over the opening quote.
        self.at += 1;
        let mut out = String::new();
        let mut run = self.at;
        loop {
            match self.peek() {
                None => return Err(self.error("unterminated string")),
                Some(b'"') => {
                    out.push_str(&self.text[run..self.at]);
                    self.at += 1;
                    return Ok(out);
                }
                Some(b'\\') => {
                    out.push_str(&self.text[run..self.at]);
                    self.at += 1;
                    let Some(escape) = self.peek() else {
                        return Err(self.error("unterminated string"));
                    };
                    self.at += 1;
                    match escape {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => out.push(self.unicode_escape()?),
                        _ => {
                            self.at -= 1;
                            return Err(self.error("invalid escape"));
                        }
                    }
                    run = self.at;
                }
                Some(byte) if byte < 0x20 => {
                    return Err(self.error("control character in a string"));
                }
                Some(_) => self.at += 1,
            }
        }
    }

    /// The character of a `\uXXXX` escape, whose `\u` has been read.
    ///
    /// A character outside the Basic Multilingual Plane is written as two
    /// escapes, a surrogate pair.
    /// Half a pair is not a character and cannot be kept in a string, so it
    /// is an error, as it is in `serde_json`.
    fn unicode_escape(&mut self) -> Result<char, JsonApiError> {
        let first = self.hex4()?;
        let code = match first {
            0xD800..=0xDBFF => {
                if !self.bytes[self.at..].starts_with(b"\\u") {
                    return Err(self.error("lone surrogate in a `\\u` escape"));
                }
                self.at += 2;
                let second = self.hex4()?;
                if !(0xDC00..=0xDFFF).contains(&second) {
                    return Err(self.error("lone surrogate in a `\\u` escape"));
                }
                0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00)
            }
            0xDC00..=0xDFFF => return Err(self.error("lone surrogate in a `\\u` escape")),
            code => code,
        };
        char::from_u32(code).ok_or_else(|| self.error("invalid `\\u` escape"))
    }
}

/// Write a value as JSON text: compact, or indented by two spaces.
pub(crate) fn write(value: &Value, pretty: bool) -> String {
    let mut out = String::new();
    write_value(&mut out, value, pretty, 0);
    out
}

fn newline(out: &mut String, pretty: bool, depth: usize) {
    if pretty {
        out.push('\n');
        for _ in 0..depth {
            out.push_str("  ");
        }
    }
}

fn write_value(out: &mut String, value: &Value, pretty: bool, depth: usize) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Number(number) => out.push_str(number.as_str()),
        Value::String(text) => write_string(out, text),
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                newline(out, pretty, depth + 1);
                write_value(out, item, pretty, depth + 1);
            }
            if !items.is_empty() {
                newline(out, pretty, depth);
            }
            out.push(']');
        }
        Value::Object(object) => {
            out.push('{');
            for (i, (name, member)) in object.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                newline(out, pretty, depth + 1);
                write_string(out, name);
                out.push(':');
                if pretty {
                    out.push(' ');
                }
                write_value(out, member, pretty, depth + 1);
            }
            if !object.is_empty() {
                newline(out, pretty, depth);
            }
            out.push('}');
        }
    }
}

fn write_string(out: &mut String, text: &str) {
    out.push('"');
    let mut run = 0;
    for (i, byte) in text.bytes().enumerate() {
        let escape: &str = match byte {
            b'"' => "\\\"",
            b'\\' => "\\\\",
            b'\n' => "\\n",
            b'\r' => "\\r",
            b'\t' => "\\t",
            0x08 => "\\b",
            0x0c => "\\f",
            0x00..=0x1f => {
                out.push_str(&text[run..i]);
                out.push_str(&format!("\\u{byte:04x}"));
                run = i + 1;
                continue;
            }
            _ => continue,
        };
        out.push_str(&text[run..i]);
        out.push_str(escape);
        run = i + 1;
    }
    out.push_str(&text[run..]);
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip(json: &str) {
        assert_eq!(write(&parse(json).unwrap(), false), json);
    }

    fn column(json: &str) -> (usize, usize) {
        match parse(json).unwrap_err() {
            JsonApiError::Json { line, column, .. } => (line, column),
            other => panic!("unexpected error {other:?}"),
        }
    }

    #[test]
    fn scalars() {
        for json in ["null", "true", "false", "0", "\"\"", "[]", "{}"] {
            round_trip(json);
        }
    }

    #[test]
    fn number_text() {
        for json in [
            "1.10",
            "-0",
            "-0.0",
            "1E5",
            "1e+05",
            "2.50e-3",
            "123456789012345678901234567890",
            "98888888888888888888888888888888888888888888888888888888888888888",
            "0.1000000000000000055511151231257827",
            "1e400",
        ] {
            round_trip(json);
        }
    }

    #[test]
    fn malformed_numbers() {
        for json in [
            "01", "-", "1.", ".5", "1e", "1e+", "+1", "0x10", "1.e3", "--1", "NaN", "Infinity",
        ] {
            assert!(parse(json).is_err(), "{json}");
        }
    }

    #[test]
    fn string_escapes() {
        let value = parse(r#""a\"b\\c\/d\b\f\n\r\t\u00e9\ud83d\ude00\u0001""#).unwrap();
        assert_eq!(
            value.as_str(),
            Some("a\"b\\c/d\u{8}\u{c}\n\r\t\u{e9}\u{1f600}\u{1}")
        );
        // Written back with the shortest escapes.
        assert_eq!(
            write(&value, false),
            "\"a\\\"b\\\\c/d\\b\\f\\n\\r\\t\u{e9}\u{1f600}\\u0001\""
        );
        round_trip("\"\u{e9} \u{6f22} \u{1f600}\"");
    }

    #[test]
    fn malformed_strings() {
        for json in [
            "\"open",
            "\"bad \\x escape\"",
            "\"\\u12\"",
            "\"\\u12G4\"",
            "\"\\ud800\"",
            "\"\\ud800\\u0041\"",
            "\"\\udc00\"",
            "\"tab\there\"",
            "\"line\nbreak\"",
            "\"\\",
        ] {
            assert!(parse(json).is_err(), "{json:?}");
        }
    }

    #[test]
    fn white_space() {
        let value = parse(" \t\r\n{ \"a\" : [ 1 , 2 ] , \"b\" : { } } \n").unwrap();
        assert_eq!(write(&value, false), r#"{"a":[1,2],"b":{}}"#);
    }

    #[test]
    fn malformed_structure() {
        for json in [
            "",
            " ",
            "[",
            "{",
            "[1,]",
            "[1 2]",
            "{\"a\"}",
            "{\"a\":}",
            "{\"a\":1,}",
            "{a:1}",
            "{1:1}",
            "[1]]",
            "{}{}",
            "nul",
            "tru",
            "falsey",
            "\u{feff}{}",
            "'a'",
            "[,]",
            "{,}",
        ] {
            assert!(parse(json).is_err(), "{json:?}");
        }
    }

    #[test]
    fn error_position() {
        assert_eq!(column("{\"data\":"), (1, 9));
        assert_eq!(column("{\n  \"a\": tru\n}"), (2, 8));
        assert_eq!(column("[1,\n2,\n x]"), (3, 2));
        assert_eq!(column("[1] 2"), (1, 5));
    }

    #[test]
    fn invalid_utf8_position() {
        let error = parse_slice(b"{\"a\":\n\"\xff\"}").unwrap_err();
        assert!(matches!(
            error,
            JsonApiError::Json {
                line: 2,
                column: 2,
                ..
            }
        ));
    }

    #[test]
    fn nesting_limit() {
        let within = format!("{}{}", "[".repeat(MAX_DEPTH), "]".repeat(MAX_DEPTH));
        assert!(parse(&within).is_ok());
        let beyond = format!("{}{}", "[".repeat(MAX_DEPTH + 1), "]".repeat(MAX_DEPTH + 1));
        assert!(parse(&beyond).is_err());
        let objects = format!(
            "{}1{}",
            "{\"a\":".repeat(MAX_DEPTH + 1),
            "}".repeat(MAX_DEPTH + 1)
        );
        assert!(parse(&objects).is_err());
    }

    #[test]
    fn pretty_output() {
        let value = parse(r#"{"a":[1,{"b":null}],"c":[],"d":{},"e":"x"}"#).unwrap();
        let expected = "{\n  \"a\": [\n    1,\n    {\n      \"b\": null\n    }\n  ],\n  \"c\": [],\n  \"d\": {},\n  \"e\": \"x\"\n}";
        assert_eq!(write(&value, true), expected);
        assert_eq!(parse(expected).unwrap(), value);
    }

    #[test]
    fn agreement_with_serde_json() {
        // Text that both readers accept has the same meaning in both.
        for json in [
            r#"{"a":[1,2.5,-3,"x",null,true,false],"b":{"c":"\u00e9\n"},"d":[]}"#,
            r#"[{"k":"v"},[[]],{},"",0]"#,
        ] {
            let ours = serde_json::Value::from(parse(json).unwrap());
            let theirs: serde_json::Value = serde_json::from_str(json).unwrap();
            assert_eq!(ours, theirs);
            let written = write(&parse(json).unwrap(), true);
            assert_eq!(written, serde_json::to_string_pretty(&theirs).unwrap());
        }
    }
}
