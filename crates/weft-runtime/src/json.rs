//! A compact JSON reader/writer over `Value`, for `toJson` / `fromJson`.
//!
//! Kept small and dependency-free: a model/map/list round-trips through text so a value can be
//! stored, sent over `http`, or read back as a typed `model`. Numbers without a fractional part
//! or exponent parse as `Int`, the rest as `Real`. A parse error yields `Void` (an empty value).

use crate::value::Value;
use std::rc::Rc;

/// Serialize a value to a JSON string.
pub fn to_json(v: &Value) -> String {
    let mut s = String::new();
    write(v, &mut s);
    s
}

fn write(v: &Value, out: &mut String) {
    match v {
        Value::Void => out.push_str("null"),
        Value::Int(n) => out.push_str(&n.to_string()),
        Value::Real(n) => {
            if n.is_finite() {
                out.push_str(&format!("{n}"));
            } else {
                out.push_str("null");
            }
        }
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Str(s) => write_str(s, out),
        Value::Enum(s) => write_str(s, out),
        Value::Color(c) => write_str(&format!("#{c:08x}"), out),
        Value::List(l) => {
            out.push('[');
            for (i, x) in l.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write(x, out);
            }
            out.push(']');
        }
        Value::Map(m) => {
            out.push('{');
            for (i, (k, x)) in m.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_str(k, out);
                out.push(':');
                write(x, out);
            }
            out.push('}');
        }
    }
}

fn write_str(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Parse a JSON string into a value. On any error, returns `Void`.
pub fn from_json(s: &str) -> Value {
    let mut p = Parser { b: s.as_bytes(), i: 0, depth: 0 };
    p.ws();
    match p.value() {
        Some(v) => {
            p.ws();
            if p.i == p.b.len() { v } else { Value::Void }
        }
        None => Value::Void,
    }
}

/// Deeper text would overflow the stack; no real data is.
const MAX_DEPTH: usize = 128;

struct Parser<'a> {
    b: &'a [u8],
    i: usize,
    /// How many lists and objects are open here.
    depth: usize,
}

impl Parser<'_> {
    fn ws(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\t' | b'\n' | b'\r') {
            self.i += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    fn value(&mut self) -> Option<Value> {
        self.ws();
        match self.peek()? {
            b'{' => self.nested(Self::object),
            b'[' => self.nested(Self::array),
            b'"' => self.string().map(Value::str),
            b't' => self.lit(b"true", Value::Bool(true)),
            b'f' => self.lit(b"false", Value::Bool(false)),
            b'n' => self.lit(b"null", Value::Void),
            b'-' | b'0'..=b'9' => self.number(),
            _ => None,
        }
    }

    fn nested(&mut self, parse: fn(&mut Self) -> Option<Value>) -> Option<Value> {
        self.depth += 1;
        let v = if self.depth > MAX_DEPTH { None } else { parse(self) };
        self.depth -= 1;
        v
    }

    fn lit(&mut self, word: &[u8], v: Value) -> Option<Value> {
        if self.b[self.i..].starts_with(word) {
            self.i += word.len();
            Some(v)
        } else {
            None
        }
    }

    fn object(&mut self) -> Option<Value> {
        self.i += 1; // {
        let mut pairs: Vec<(Rc<str>, Value)> = Vec::new();
        self.ws();
        if self.peek()? == b'}' {
            self.i += 1;
            return Some(Value::Map(Rc::new(pairs)));
        }
        loop {
            self.ws();
            if self.peek()? != b'"' {
                return None;
            }
            let key = self.string()?;
            self.ws();
            if self.peek()? != b':' {
                return None;
            }
            self.i += 1;
            let val = self.value()?;
            pairs.push((Rc::from(key.as_str()), val));
            self.ws();
            match self.peek()? {
                b',' => self.i += 1,
                b'}' => {
                    self.i += 1;
                    return Some(Value::Map(Rc::new(pairs)));
                }
                _ => return None,
            }
        }
    }

    fn array(&mut self) -> Option<Value> {
        self.i += 1; // [
        let mut items = Vec::new();
        self.ws();
        if self.peek()? == b']' {
            self.i += 1;
            return Some(Value::List(Rc::new(items)));
        }
        loop {
            let val = self.value()?;
            items.push(val);
            self.ws();
            match self.peek()? {
                b',' => self.i += 1,
                b']' => {
                    self.i += 1;
                    return Some(Value::List(Rc::new(items)));
                }
                _ => return None,
            }
        }
    }

    fn string(&mut self) -> Option<String> {
        self.i += 1; // opening quote
        let mut out = String::new();
        loop {
            let c = *self.b.get(self.i)?;
            self.i += 1;
            match c {
                b'"' => return Some(out),
                b'\\' => {
                    let e = *self.b.get(self.i)?;
                    self.i += 1;
                    match e {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'u' => {
                            let hex = self.b.get(self.i..self.i + 4)?;
                            let code = u32::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()?;
                            self.i += 4;
                            out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                        }
                        _ => return None,
                    }
                }
                // A UTF-8 continuation byte or any other byte: copy it through. We collect bytes
                // of a multi-byte char one at a time; rebuild via from_utf8 below is avoided by
                // pushing the byte's char only for ASCII, else buffering.
                _ => {
                    if c < 0x80 {
                        out.push(c as char);
                    } else {
                        // Gather the full UTF-8 sequence starting at the byte we just consumed.
                        let start = self.i - 1;
                        let len = utf8_len(c);
                        let end = start + len;
                        let bytes = self.b.get(start..end)?;
                        out.push_str(std::str::from_utf8(bytes).ok()?);
                        self.i = end;
                    }
                }
            }
        }
    }

    fn number(&mut self) -> Option<Value> {
        let start = self.i;
        if self.peek() == Some(b'-') {
            self.i += 1;
        }
        let mut float = false;
        while let Some(c) = self.peek() {
            match c {
                b'0'..=b'9' => self.i += 1,
                b'.' | b'e' | b'E' | b'+' | b'-' => {
                    float = true;
                    self.i += 1;
                }
                _ => break,
            }
        }
        let text = std::str::from_utf8(&self.b[start..self.i]).ok()?;
        if float {
            text.parse::<f64>().ok().map(Value::Real)
        } else {
            match text.parse::<i64>() {
                Ok(n) => Some(Value::Int(n)),
                Err(_) => text.parse::<f64>().ok().map(Value::Real),
            }
        }
    }
}

fn utf8_len(first: u8) -> usize {
    if first >= 0xf0 {
        4
    } else if first >= 0xe0 {
        3
    } else if first >= 0xc0 {
        2
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_object() {
        let v = from_json(r#"{"name":"Ann","age":30,"admin":true,"tags":["a","b"]}"#);
        assert_eq!(v.get_key("name"), Value::str("Ann"));
        assert_eq!(v.get_key("age"), Value::Int(30));
        assert_eq!(v.get_key("admin"), Value::Bool(true));
        assert_eq!(v.get_key("tags").as_list().len(), 2);
        // re-serialize preserves the data (key order follows input)
        assert_eq!(to_json(&v), r#"{"name":"Ann","age":30,"admin":true,"tags":["a","b"]}"#);
    }

    #[test]
    fn numbers_and_floats() {
        assert_eq!(from_json("30"), Value::Int(30));
        assert_eq!(from_json("3.5"), Value::Real(3.5));
        assert_eq!(from_json("-2"), Value::Int(-2));
    }

    #[test]
    fn escapes_and_unicode() {
        let v = from_json(r#""a\n\"b\" A""#);
        assert_eq!(v.as_str(), "a\n\"b\" A");
    }

    #[test]
    fn deep_input_is_void() {
        let deep = |n: usize| format!("{}{}", "[".repeat(n), "]".repeat(n));
        assert!(matches!(from_json(&deep(100)), Value::List(_)));
        assert_eq!(from_json(&deep(100_000)), Value::Void);
    }

    #[test]
    fn bad_input_is_void() {
        assert_eq!(from_json("{bad}"), Value::Void);
        assert_eq!(from_json(""), Value::Void);
        assert_eq!(from_json("[1,2"), Value::Void);
    }
}
