//! Built-in functions callable from `.weft` expressions (see `weft_schema::FUNCTIONS`).

use crate::paint::{DrawCmd, canvas_cmd};
use crate::value::Value;

fn rgb(r: i64, g: i64, b: i64, a: f64) -> Value {
    let c = |v: i64| v.clamp(0, 255) as u32;
    Value::Color((c(r) << 24) | (c(g) << 16) | (c(b) << 8) | ((a.clamp(0.0, 1.0) * 255.0).round() as u32))
}

/// Blend each RGB channel of `col` toward `target` (0 for darken, 255 for lighten) by `amt` (0..1),
/// keeping the original alpha.
fn shade(col: u32, target: f32, amt: f32) -> Value {
    let amt = amt.clamp(0.0, 1.0);
    let ch = |sh: u32| {
        let v = ((col >> sh) & 0xff) as f32;
        ((v + (target - v) * amt).round().clamp(0.0, 255.0) as u32) << sh
    };
    Value::Color(ch(24) | ch(16) | ch(8) | (col & 0xff))
}

/// Interpolate two colors channel-wise (RGB and alpha) by `t` (0..1).
fn mix(a: u32, b: u32, t: f32) -> Value {
    let t = t.clamp(0.0, 1.0);
    let ch = |sh: u32| {
        let fa = ((a >> sh) & 0xff) as f32;
        let fb = ((b >> sh) & 0xff) as f32;
        ((fa + (fb - fa) * t).round().clamp(0.0, 255.0) as u32) << sh
    };
    Value::Color(ch(24) | ch(16) | ch(8) | ch(0))
}

/// The most bytes that `repeat` makes.
const LONGEST_REPEAT: usize = 16 << 20;

pub fn call(name: &str, a: &[Value]) -> Value {
    let r = |i: usize| a.get(i).map_or(0.0, |v| v.as_real());
    let f = |i: usize| r(i) as f32;
    let px = |i: usize| a.get(i).map_or(0.0, Value::as_px);
    let color = |i: usize| crate::theme::watch_color(a[i].as_color());
    match name {
        "min" => Value::Real(r(0).min(r(1))),
        "max" => Value::Real(r(0).max(r(1))),
        "abs" => Value::Real(r(0).abs()),
        "round" => Value::Int(r(0).round() as i64),
        "floor" => Value::Int(r(0).floor() as i64),
        "sqrt" => Value::Real(r(0).sqrt()),
        "sin" => Value::Real(r(0).sin()),
        "cos" => Value::Real(r(0).cos()),
        "tan" => Value::Real(r(0).tan()),
        "pow" => Value::Real(r(0).powf(r(1))),
        "atan2" => Value::Real(r(0).atan2(r(1))),
        "sign" => Value::Real(r(0).signum()),
        "clamp" => Value::Real(r(0).max(r(1)).min(r(2))),
        "lerp" => Value::Real(r(0) + (r(1) - r(0)) * r(2)),
        "upper" => Value::str(a.first().map(|v| v.as_str().to_uppercase()).unwrap_or_default()),
        "lower" => Value::str(a.first().map(|v| v.as_str().to_lowercase()).unwrap_or_default()),
        "trim" => Value::str(a.first().map(|v| v.as_str().trim().to_string()).unwrap_or_default()),
        "append" => {
            let mut v: Vec<Value> = a.first().map(|x| x.as_list().to_vec()).unwrap_or_default();
            if let Some(x) = a.get(1) {
                v.push(x.clone());
            }
            Value::List(std::rc::Rc::new(v))
        }
        "without" => {
            let v: Vec<Value> = match (a.first(), a.get(1)) {
                (Some(l), Some(x)) => l.as_list().iter().filter(|e| *e != x).cloned().collect(),
                (Some(l), None) => l.as_list().to_vec(),
                _ => Vec::new(),
            };
            Value::List(std::rc::Rc::new(v))
        }
        "contains" => Value::Bool(match (a.first(), a.get(1)) {
            (Some(Value::List(l)), Some(n)) => l.iter().any(|e| e == n),
            (Some(h), Some(n)) => h.as_str().contains(n.as_str()),
            _ => false,
        }),
        "fixed" => {
            let n = a.get(1).map(|v| v.as_int()).unwrap_or(0).clamp(0, 20) as usize;
            Value::str(format!("{:.*}", n, r(0)))
        }
        "ceil" => Value::Int(r(0).ceil() as i64),
        "replace" => {
            let s = a.first().map(|v| v.as_str()).unwrap_or("");
            let from = a.get(1).map(|v| v.as_str()).unwrap_or("");
            let to = a.get(2).map(|v| v.as_str()).unwrap_or("");
            Value::str(if from.is_empty() { s.to_string() } else { s.replace(from, to) })
        }
        "startsWith" => Value::Bool(match (a.first(), a.get(1)) {
            (Some(h), Some(n)) => h.as_str().starts_with(n.as_str()),
            _ => false,
        }),
        "endsWith" => Value::Bool(match (a.first(), a.get(1)) {
            (Some(h), Some(n)) => h.as_str().ends_with(n.as_str()),
            _ => false,
        }),
        "indexOf" => {
            if let Some(Value::List(l)) = a.first() {
                let needle = a.get(1);
                Value::Int(needle.and_then(|n| l.iter().position(|e| e == n)).map(|i| i as i64).unwrap_or(-1))
            } else {
                let h = a.first().map(|v| v.as_str()).unwrap_or("");
                let n = a.get(1).map(|v| v.as_str()).unwrap_or("");
                Value::Int(h.find(n).map(|b| h[..b].chars().count() as i64).unwrap_or(-1))
            }
        }
        "repeat" => {
            let s = a.first().map(|v| v.as_str()).unwrap_or("");
            let n = a.get(1).map(|v| v.as_int()).unwrap_or(0).max(0) as usize;
            let most = LONGEST_REPEAT / s.len().max(1);
            if n > most && !s.is_empty() {
                eprintln!("weft: `repeat` {n} times is cut to {most}");
            }
            Value::str(s.repeat(n.min(most)))
        }
        "substring" => {
            let s = a.first().map(|v| v.as_str()).unwrap_or("");
            let chars: Vec<char> = s.chars().collect();
            let len = chars.len() as i64;
            let clamp = |i: i64| i.clamp(0, len) as usize;
            let start = clamp(a.get(1).map(|v| v.as_int()).unwrap_or(0));
            let end = clamp(a.get(2).map(|v| v.as_int()).unwrap_or(len));
            Value::str(if start < end { chars[start..end].iter().collect::<String>() } else { String::new() })
        }
        "split" => {
            let s = a.first().map(|v| v.as_str()).unwrap_or("");
            let sep = a.get(1).map(|v| v.as_str()).unwrap_or("");
            let parts: Vec<Value> = if sep.is_empty() {
                s.chars().map(|c| Value::str(c.to_string())).collect()
            } else {
                s.split(sep).map(Value::str).collect()
            };
            crate::ops::list(parts)
        }
        // `range(end)` / `range(start, end)` / `range(start, end, step)` → a list of ints.
        "range" => {
            let (start, end, step) = match a.len() {
                1 => (0, a[0].as_int(), 1),
                2 => (a[0].as_int(), a[1].as_int(), 1),
                _ => (a[0].as_int(), a[1].as_int(), a.get(2).map(|v| v.as_int()).unwrap_or(1)),
            };
            crate::ops::list(crate::ops::range(start, end, step))
        }
        // List helpers. `sum` keeps integers integral; the rest work over the list's elements.
        "sum" => {
            let xs = a.first().map(|v| v.as_list()).unwrap_or_default();
            if !xs.is_empty() && xs.iter().all(|v| matches!(v, Value::Int(_))) {
                Value::Int(xs.iter().fold(0, |sum, v| sum.wrapping_add(v.as_int())))
            } else {
                Value::Real(xs.iter().map(|v| v.as_real()).sum())
            }
        }
        "avg" => {
            let xs = a.first().map(|v| v.as_list()).unwrap_or_default();
            if xs.is_empty() {
                Value::Real(0.0)
            } else {
                Value::Real(xs.iter().map(|v| v.as_real()).sum::<f64>() / xs.len() as f64)
            }
        }
        "len" => Value::Int(match a.first() {
            Some(Value::List(xs)) => xs.len() as i64,
            Some(v) => v.as_str().chars().count() as i64,
            None => 0,
        }),
        "first" => a.first().and_then(|v| v.as_list().first().cloned()).unwrap_or(Value::Void),
        "last" => a.first().and_then(|v| v.as_list().last().cloned()).unwrap_or(Value::Void),
        "sorted" => {
            let mut xs = a.first().map(|v| v.as_list().to_vec()).unwrap_or_default();
            // Numbers sort numerically; anything else (strings) sorts lexically.
            let numeric = xs.first().map(|v| matches!(v, Value::Int(_) | Value::Real(_))).unwrap_or(true);
            if numeric {
                xs.sort_by(|a, b| a.as_real().partial_cmp(&b.as_real()).unwrap_or(std::cmp::Ordering::Equal));
            } else {
                xs.sort_by(|a, b| a.as_str().cmp(b.as_str()));
            }
            crate::ops::list(xs)
        }
        "reversed" => {
            let mut xs = a.first().map(|v| v.as_list().to_vec()).unwrap_or_default();
            xs.reverse();
            crate::ops::list(xs)
        }
        "join" => {
            let xs = a.first().map(|v| v.as_list()).unwrap_or_default();
            let sep = a.get(1).map(|v| v.as_str()).unwrap_or("");
            // Display each element (numbers, strings, …), not just string values.
            Value::str(xs.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(sep))
        }
        // `toJson(x)` serializes any value to a JSON string; `fromJson(s)` parses one back
        // (an invalid string yields an empty value). Together they round-trip a `model`/`map`/`list`.
        "print" => {
            println!("{}", a.first().map(|v| v.to_string()).unwrap_or_default());
            Value::Void
        }
        "copyText" => {
            crate::clipboard::set(&a.first().map(|v| v.to_string()).unwrap_or_default());
            Value::Void
        }
        "log" => {
            eprintln!("[log] {}", a.first().map(|v| v.to_string()).unwrap_or_default());
            Value::Void
        }
        // `dbg(x)` prints the value and returns it unchanged.
        "dbg" => {
            let v = a.first().cloned().unwrap_or(Value::Void);
            eprintln!("[dbg] {v}");
            v
        }
        "toJson" => Value::str(crate::json::to_json(a.first().unwrap_or(&Value::Void))),
        "fromJson" => crate::json::from_json(a.first().map(|v| v.as_str()).unwrap_or("")),
        "rgb" => rgb(a[0].as_int(), a[1].as_int(), a[2].as_int(), 1.0),
        "rgba" => rgb(a[0].as_int(), a[1].as_int(), a[2].as_int(), r(3)),
        // Color manipulation: amounts are 0..1.
        "lighten" => shade(color(0), 255.0, f(1)),
        "darken" => shade(color(0), 0.0, f(1)),
        "alpha" => Value::Color((color(0) & 0xffffff00) | ((r(1).clamp(0.0, 1.0) * 255.0).round() as u32)),
        "mix" => mix(color(0), color(1), f(2)),
        // `Debug { … }` lowers to `if __debug { … }`. In the interpreter (preview/hot reload)
        // debug content is always on; a native release build replaces this with `false`.
        "__debug" => Value::Bool(true),
        // `Assert { cond[, msg] }` lowers to `if assert(cond, msg) { }`: check `cond`, complain
        // when it is false, and always return `false` so the block renders nothing.
        "assert" => {
            if !a.first().map(|v| v.as_bool()).unwrap_or(false) {
                eprintln!("[assert] failed: {}", a.get(1).map(|v| v.to_string()).unwrap_or_default());
            }
            Value::Bool(false)
        }
        "line" => {
            canvas_cmd(DrawCmd::Line(px(0), px(1), px(2), px(3)));
            Value::Void
        }
        "polyline" => {
            let values = a[0].as_list().iter().map(|v| v.as_real() as f32).collect();
            canvas_cmd(DrawCmd::Polyline(values, f(1), f(2)));
            Value::Void
        }
        "rect" => {
            canvas_cmd(DrawCmd::Rect(px(0), px(1), px(2), px(3)));
            Value::Void
        }
        "circle" => {
            canvas_cmd(DrawCmd::Circle(px(0), px(1), px(2)));
            Value::Void
        }
        "fill" => {
            canvas_cmd(DrawCmd::Fill(a[0].as_color()));
            Value::Void
        }
        "stroke" => {
            canvas_cmd(DrawCmd::Stroke(a[0].as_color(), px(1)));
            Value::Void
        }
        _ => Value::Void,
    }
}

#[cfg(test)]
mod list_builtin_tests {
    use super::*;

    fn ints(xs: &[i64]) -> Value {
        Value::List(std::rc::Rc::new(xs.iter().map(|x| Value::Int(*x)).collect()))
    }

    #[test]
    fn contains_on_list_and_string() {
        assert_eq!(call("contains", &[ints(&[1, 2, 3]), Value::Int(2)]), Value::Bool(true));
        assert_eq!(call("contains", &[ints(&[1, 2, 3]), Value::Int(9)]), Value::Bool(false));
        // String form still works.
        assert_eq!(call("contains", &[Value::str("weft"), Value::str("ef")]), Value::Bool(true));
    }

    #[test]
    fn index_of_on_list() {
        assert_eq!(call("indexOf", &[ints(&[5, 6, 7]), Value::Int(7)]), Value::Int(2));
        assert_eq!(call("indexOf", &[ints(&[5, 6, 7]), Value::Int(1)]), Value::Int(-1));
    }

    #[test]
    fn numbers_without_sense() {
        let most = i64::MAX;
        assert_eq!(call("clamp", &[Value::Int(1), Value::Int(5), Value::Int(2)]).as_real(), 2.0);
        assert_eq!(call("sum", &[ints(&[most, 1])]), Value::Int(i64::MIN));
        assert_eq!(call("range", &[Value::Int(most - 1), Value::Int(most), Value::Int(9)]), ints(&[most - 1]));
        assert!(call("repeat", &[Value::str("ab"), Value::Int(most)]).as_str().len() < 1 << 25);
    }

    #[test]
    fn append_and_without() {
        assert_eq!(call("append", &[ints(&[1, 2]), Value::Int(3)]), ints(&[1, 2, 3]));
        assert_eq!(call("without", &[ints(&[1, 2, 3]), Value::Int(2)]), ints(&[1, 3]));
        // without a match leaves the list unchanged.
        assert_eq!(call("without", &[ints(&[1, 2]), Value::Int(9)]), ints(&[1, 2]));
    }
}
