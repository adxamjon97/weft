//! `@persist` properties: save marked properties to a small JSON file and restore them on the next
//! run. Values round-trip through the same JSON used by `toJson`/`fromJson`, so models, maps and
//! lists persist as naturally as numbers and strings.
//!
//! Called once, after the tree is built: `install` restores saved values, then registers a save on
//! every change. The store is `.weft-state.json` in the working directory. (Web builds persist via
//! the browser's `localStorage` instead; that path is generated in the web backend, not here.)

use crate::node::NodeRc;
use crate::value::Value;
use std::rc::Rc;

const STORE: &str = ".weft-state.json";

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
    let Ok(text) = std::fs::read_to_string(STORE) else {
        return;
    };
    let store = crate::json::from_json(&text);
    if !matches!(store, Value::Map(_)) {
        return;
    }
    root.walk(&mut |n| {
        for name in n.persisted() {
            let v = store.get_key(&name);
            // Void means the key was absent — keep the property's declared default.
            if !matches!(v, Value::Void) {
                n.set(&name, v);
            }
        }
    });
}

fn save(root: &NodeRc) {
    let mut pairs: Vec<(Rc<str>, Value)> = Vec::new();
    root.walk(&mut |n| {
        for name in n.persisted() {
            pairs.push((Rc::from(name.as_str()), n.get(&name)));
        }
    });
    let store = Value::Map(Rc::new(pairs));
    let _ = std::fs::write(STORE, crate::json::to_json(&store));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::Node;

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
