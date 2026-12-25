//! Value operations shared by the interpreter and generated code, so both behave the same.

use std::rc::Rc;

use crate::value::Value;

/// Arithmetic. `op` is one of `+ - * / %`; `int` selects integer arithmetic.
#[inline]
pub fn num(op: char, int: bool, a: &Value, b: &Value) -> Value {
    if int {
        let (x, y) = (a.as_int(), b.as_int());
        return Value::Int(match op {
            '+' => x.wrapping_add(y),
            '-' => x.wrapping_sub(y),
            '*' => x.wrapping_mul(y),
            '%' if y != 0 => x % y,
            _ => 0,
        });
    }
    let (x, y) = (a.as_real(), b.as_real());
    Value::Real(match op {
        '+' => x + y,
        '-' => x - y,
        '*' => x * y,
        '/' => x / y,
        '%' => x % y,
        _ => 0.0,
    })
}

/// Ordering comparison: `op` is one of `< > <= >=`.
#[inline]
pub fn cmp(op: &str, string: bool, a: &Value, b: &Value) -> bool {
    let ord = if string { a.as_str().partial_cmp(b.as_str()) } else { a.as_real().partial_cmp(&b.as_real()) };
    let Some(o) = ord else { return false };
    match op {
        "<" => o.is_lt(),
        ">" => o.is_gt(),
        "<=" => o.is_le(),
        _ => o.is_ge(),
    }
}

#[inline]
pub fn eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Int(_) | Value::Real(_), Value::Int(_) | Value::Real(_)) => a.as_real() == b.as_real(),
        _ => a == b,
    }
}

#[inline]
pub fn neg(v: Value) -> Value {
    match v {
        Value::Int(v) => Value::Int(-v),
        v => Value::Real(-v.as_real()),
    }
}

#[inline]
pub fn len(v: &Value) -> Value {
    match v {
        Value::List(l) => Value::Int(l.len() as i64),
        Value::Map(m) => Value::Int(m.len() as i64),
        v => Value::Int(v.as_str().chars().count() as i64),
    }
}

#[inline]
pub fn index(l: &Value, i: &Value) -> Value {
    match l {
        // `map[key]` / `record[key]`: look up by string key.
        Value::Map(_) => l.get_key(i.as_str()),
        _ => usize::try_from(i.as_int()).ok().and_then(|i| l.as_list().get(i).cloned()).unwrap_or_default(),
    }
}

pub fn map(pairs: Vec<(Rc<str>, Value)>) -> Value {
    Value::Map(Rc::new(pairs))
}

/// Items of a `for` model: a list, or `0..n` for a number.
pub fn items(m: &Value) -> Vec<Value> {
    match m {
        Value::List(l) => l.as_ref().clone(),
        Value::Int(n) => (0..*n).map(Value::Int).collect(),
        _ => Vec::new(),
    }
}

pub fn list(v: Vec<Value>) -> Value {
    Value::List(Rc::new(v))
}
