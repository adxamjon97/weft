use std::fmt;
use std::rc::Rc;

/// A dynamically typed value of a Weft property or expression.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Value {
    /// Nothing: no value, or an unset one.
    #[default]
    Void,
    /// `int`
    Int(i64),
    /// `real`
    Real(f64),
    /// `bool`
    Bool(bool),
    /// `string`
    Str(Rc<str>),
    /// `color`, as `0xRRGGBBAA`.
    Color(u32),
    /// One of the words of an enum property, such as `center`.
    Enum(&'static str),
    /// `list<...>`
    List(Rc<Vec<Value>>),
    /// A map / record: ordered key→value pairs (also how a `model` instance is held).
    Map(Rc<Vec<(Rc<str>, Value)>>),
}

/// Past every screen, and still few enough pixels for an `i32` at any scale.
const FAR: f64 = 1e8;

impl Value {
    /// A string value.
    pub fn str(s: impl AsRef<str>) -> Value {
        Value::Str(Rc::from(s.as_ref()))
    }
    /// As a whole number; 0 if it is not a number.
    pub fn as_int(&self) -> i64 {
        match self {
            Value::Int(v) => *v,
            Value::Real(v) => *v as i64,
            Value::Bool(b) => *b as i64,
            _ => 0,
        }
    }
    /// As a number; 0 if it is not one.
    pub fn as_real(&self) -> f64 {
        match self {
            Value::Int(v) => *v as f64,
            Value::Real(v) => *v,
            _ => 0.0,
        }
    }
    /// `None` for an unset ("auto") size.
    pub fn as_len(&self) -> Option<f32> {
        matches!(self, Value::Int(_) | Value::Real(_)).then(|| self.as_px())
    }
    /// As a length or a place in logical pixels: always a number, and never too far for whole pixels.
    pub fn as_px(&self) -> f32 {
        let v = crate::theme::resolve_real(self.as_real());
        if v.is_nan() { 0.0 } else { v.clamp(-FAR, FAR) as f32 }
    }
    /// `true` only for the value `true`.
    pub fn as_bool(&self) -> bool {
        matches!(self, Value::Bool(true))
    }
    /// The text of a string or an enum; else empty.
    pub fn as_str(&self) -> &str {
        match self {
            Value::Str(s) => s,
            Value::Enum(s) => s,
            _ => "",
        }
    }
    /// As `0xRRGGBBAA`; 0 if it is not a color.
    pub fn as_color(&self) -> u32 {
        match self {
            Value::Color(c) => *c,
            _ => 0,
        }
    }
    /// The items of a list; else none.
    pub fn as_list(&self) -> &[Value] {
        match self {
            Value::List(l) => l,
            _ => &[],
        }
    }
    /// The value stored under `key` in a map/record, or `Void` when absent (or not a map).
    pub fn get_key(&self, key: &str) -> Value {
        match self {
            Value::Map(m) => m.iter().find(|(k, _)| &**k == key).map(|(_, v)| v.clone()).unwrap_or_default(),
            _ => Value::Void,
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Void => Ok(()),
            Value::Int(v) => write!(f, "{v}"),
            Value::Real(v) => {
                if v.fract() == 0.0 && v.abs() < 1e15 {
                    write!(f, "{}", *v as i64)
                } else {
                    let s = format!("{v:.4}");
                    write!(f, "{}", s.trim_end_matches('0').trim_end_matches('.'))
                }
            }
            Value::Bool(b) => write!(f, "{b}"),
            Value::Str(s) => f.write_str(s),
            Value::Color(c) => write!(f, "#{c:08x}"),
            Value::Enum(s) => f.write_str(s),
            Value::List(l) => {
                f.write_str("[")?;
                for (i, v) in l.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{v}")?;
                }
                f.write_str("]")
            }
            Value::Map(m) => {
                f.write_str("{")?;
                for (i, (k, v)) in m.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{k}: {v}")?;
                }
                f.write_str("}")
            }
        }
    }
}

impl From<i64> for Value {
    fn from(v: i64) -> Self {
        Value::Int(v)
    }
}
impl From<i32> for Value {
    fn from(v: i32) -> Self {
        Value::Int(v as i64)
    }
}
impl From<f64> for Value {
    fn from(v: f64) -> Self {
        Value::Real(v)
    }
}
impl From<f32> for Value {
    fn from(v: f32) -> Self {
        Value::Real(v as f64)
    }
}
impl From<bool> for Value {
    fn from(v: bool) -> Self {
        Value::Bool(v)
    }
}
impl From<&str> for Value {
    fn from(v: &str) -> Self {
        Value::str(v)
    }
}
impl From<String> for Value {
    fn from(v: String) -> Self {
        Value::str(v)
    }
}

/// Parse "#rgb", "#rrggbb", "#rrggbbaa" or a few CSS names at runtime.
pub fn parse_color(s: &str) -> u32 {
    const NAMES: &[(&str, u32)] = &[
        ("transparent", 0x00000000),
        ("black", 0x000000ff),
        ("white", 0xffffffff),
        ("gray", 0x808080ff),
        ("red", 0xff0000ff),
        ("green", 0x008000ff),
        ("blue", 0x0000ffff),
        ("yellow", 0xffff00ff),
        ("orange", 0xffa500ff),
        ("purple", 0x800080ff),
        ("cyan", 0x00ffffff),
        ("magenta", 0xff00ffff),
    ];
    if let Some((_, c)) = NAMES.iter().find(|(n, _)| *n == s) {
        return *c;
    }
    let Some(hex) = s.strip_prefix('#') else { return 0 };
    let Ok(v) = u32::from_str_radix(hex, 16) else { return 0 };
    let nib = |v: u32, n: u32| (0..n).rev().fold(0, |acc, k| (acc << 8) | (((v >> (k * 4)) & 0xf) * 0x11));
    match hex.len() {
        3 => (nib(v, 3) << 8) | 0xff,
        4 => nib(v, 4),
        6 => (v << 8) | 0xff,
        8 => v,
        _ => 0,
    }
}
