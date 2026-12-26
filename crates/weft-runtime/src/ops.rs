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
            '%' if y != 0 => x.wrapping_rem(y),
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
        Value::Int(v) => Value::Int(v.wrapping_neg()),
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

/// The longest list that `for x in n` and `range` make: a larger number is a mistake, and would take
/// all the memory.
const MOST_ITEMS: usize = 1_000_000;

/// `p = v` in a handler. A handler of its own change that doubles the value has no end.
pub fn assign(p: &crate::reactive::Prop<Value>, v: Value) {
    let size = match &v {
        Value::Str(s) => s.len() / 64,
        Value::List(l) => l.len() / 4,
        _ => 0,
    };
    if size > MOST_ITEMS {
        eprintln!("weft: a value of more than 60 MB is not set");
        return;
    }
    p.set(v);
}

/// The numbers from `start` to before `end`.
pub(crate) fn range(start: i64, end: i64, step: i64) -> Vec<Value> {
    let inside = |i: &i64| if step > 0 { *i < end } else { step < 0 && *i > end };
    let all = std::iter::successors(Some(start), |i| i.checked_add(step)).take_while(inside);
    let list: Vec<Value> = all.take(MOST_ITEMS).map(Value::Int).collect();
    if list.len() == MOST_ITEMS {
        eprintln!("weft: a list of numbers from {start} to {end} is cut to {MOST_ITEMS} items");
    }
    list
}

/// Items of a `for` model: a list, or `0..n` for a number.
pub fn items(m: &Value) -> Vec<Value> {
    match m {
        Value::List(l) => l.as_ref().clone(),
        Value::Int(n) => range(0, *n, 1),
        _ => Vec::new(),
    }
}

pub fn list(v: Vec<Value>) -> Value {
    Value::List(Rc::new(v))
}
