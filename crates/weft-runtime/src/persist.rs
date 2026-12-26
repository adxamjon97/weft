//! `@persist` properties: save marked properties to a small JSON file and restore them on the next
//! run. Values round-trip through the same JSON used by `toJson`/`fromJson`, so models, maps and
//! lists persist as naturally as numbers and strings.
//!
//! Called once, after the tree is built: `install` restores saved values, then registers a save on
//! every change. The store is `.weft-state.json` in the working directory; on a page, the
//! `localStorage` of the browser. (Live web builds have code of their own for it.)

use crate::node::NodeRc;
use crate::value::Value;
use std::rc::Rc;

#[cfg(not(browser))]
const STORE: &str = ".weft-state.json";

#[cfg(not(browser))]
fn read() -> Option<String> {
    std::fs::read_to_string(STORE).ok()
}
#[cfg(not(browser))]
fn write(text: &str) {
    let _ = std::fs::write(STORE, text);
}
#[cfg(browser)]
use crate::window::{keep as write, kept as read};

/// Restore any saved values, then save again whenever a persisted property changes.
pub fn install(root: &NodeRc) {
    load(root);
    let weak = Rc::downgrade(root);
    root.walk(&mut |n| {
        for name in n.persisted() {
            if let Some(p) = n.prop(&name) {
                let weak = weak.clone();
                p.on_change(move || {
                    if let Some(root) = weak.upgrade() {
                        save(&root);
                    }
                });
            }
        }
    });
}

fn load(root: &NodeRc) {
    let Some(text) = read() else {
        return;
    };
    let store = crate::json::from_json(&text);
    if !matches!(store, Value::Map(_)) {
        return;
    }
    root.walk(&mut |n| {
        for name in n.persisted() {
            // Absent, or damaged: keep the property's declared default.
            if let Some(v) = n.prop(&name).and_then(|p| fit(store.get_key(&name), &p.get_untracked())) {
                n.set(&name, v);
            }
        }
    });
}

/// `saved` as a value of the type of `default`: JSON has no colors, and the file may come from
/// another version of the program or be damaged.
fn fit(saved: Value, default: &Value) -> Option<Value> {
    Some(match (saved, default) {
        (Value::Int(v), Value::Real(_)) => Value::Real(v as f64),
        (Value::Str(s), Value::Color(_)) => Value::Color(color(&s)?),
        // The words of the program are static, this one lives as long: one for a property and a start.
        (Value::Str(s), Value::Enum(word)) => Value::Enum(if *s == **word { word } else { s.to_string().leak() }),
        (Value::Map(saved), Value::Map(default)) => {
            let mut out = Vec::new();
            for (k, v) in saved.iter() {
                match default.iter().find(|(name, _)| name == k) {
                    Some((_, d)) => out.push((k.clone(), fit(v.clone(), d).unwrap_or_else(|| d.clone()))),
                    None => out.push((k.clone(), v.clone())),
                }
            }
            Value::Map(Rc::new(out))
        }
        (Value::Void, _) => return None,
        (saved, Value::Void) => saved,
        (saved, default) if std::mem::discriminant(&saved) == std::mem::discriminant(default) => saved,
        _ => return None,
    })
}

/// The color that `to_json` wrote.
fn color(s: &str) -> Option<u32> {
    let hex = s.strip_prefix('#').filter(|h| h.len() == 8 && h.bytes().all(|b| b.is_ascii_hexdigit()))?;
    u32::from_str_radix(hex, 16).ok()
}

fn save(root: &NodeRc) {
    let mut pairs: Vec<(Rc<str>, Value)> = Vec::new();
    root.walk(&mut |n| {
        for name in n.persisted() {
            pairs.push((Rc::from(name.as_str()), n.get(&name)));
        }
    });
    let store = Value::Map(Rc::new(pairs));
    write(&crate::json::to_json(&store));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::Node;

    #[test]
    fn what_does_not_fit_is_not_restored() {
        let read = |text: &str, default: Value| fit(crate::json::from_json(text), &default);
        assert_eq!(read("\"many\"", Value::Int(3)), None);
        assert_eq!(read("null", Value::Int(3)), None);
        assert_eq!(read("[1]", Value::Str("a".into())), None);
        assert_eq!(read("2", Value::Real(0.5)), Some(Value::Real(2.0)));
        assert_eq!(read("\"#11223344\"", Value::Color(0)), Some(Value::Color(0x11223344)));
        assert_eq!(read("\"#ş\"", Value::Color(0)), None);
        assert_eq!(read("\"grid\"", Value::Enum("list")), Some(Value::Enum("grid")));
        let model = crate::json::from_json(r#"{"name": "Ann", "age": 5}"#);
        let saved = fit(crate::json::from_json(r#"{"name": 7, "age": 6, "x": true}"#), &model).unwrap();
        assert_eq!(crate::json::to_json(&saved), r#"{"name":"Ann","age":6,"x":true}"#);
    }

    #[test]
    fn round_trips_through_the_store() {
        // Clean slate.
        let _ = std::fs::remove_file(STORE);

        // A node with a persisted `count` set to 7, saved.
        let a = Node::new(weft_schema::element("Window").unwrap(), "Window");
        a.add_prop("count", Value::Int(0));
        a.add_persist("count");
        a.set("count", Value::Int(7));
        save(&a);

        // A fresh node with the same persisted property loads 7 back.
        let b = Node::new(weft_schema::element("Window").unwrap(), "Window");
        b.add_prop("count", Value::Int(0));
        b.add_persist("count");
        load(&b);
        assert_eq!(b.get("count").as_int(), 7);

        let _ = std::fs::remove_file(STORE);
    }
}
