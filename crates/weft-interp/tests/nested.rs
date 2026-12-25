//! `if` and `for` placed right inside each other react to changes.

use weft_runtime::{Ui, Value, flush};

const SRC: &str = r#"Window {
  width: 300; height: 200
  property int panel: 0
  property list<string> ps: []
  property bool odd: false
  if panel == 0 {
    if ps.length == 0: Text { text: "none" }
    for p, i in ps {
      if odd || i == 0: Text { text: p }
      if i == ps.length - 1 { for k in i: Text { text: "{p}{k}" } }
    }
  }
}"#;

fn shown(ui: &Ui) -> Vec<String> {
    let mut v = vec![];
    ui.root.walk(&mut |n| {
        if n.kind() == "Text" {
            assert!(n.parent().is_some_and(|p| p.kind() == "Window"), "the holder is not in the tree");
            v.push(n.text("text"))
        }
    });
    v
}

#[test]
fn directly_nested_blocks_follow_changes() {
    let mut ui = Ui::new(weft_interp::load("t.weft", SRC).unwrap());
    let mut step = |name: &str, v: Value| {
        ui.root.set(name, v);
        flush();
        ui.update();
        shown(&ui)
    };
    let list = |v: &[&str]| Value::List(std::rc::Rc::new(v.iter().map(Value::str).collect()));
    assert_eq!(step("panel", Value::Int(0)), ["none"]);
    assert_eq!(step("ps", list(&["a", "b", "c"])), ["a", "c0", "c1"]);
    assert_eq!(step("odd", Value::Bool(true)), ["a", "b", "c", "c0", "c1"]);
    assert!(step("panel", Value::Int(1)).is_empty());
    assert!(step("ps", list(&[])).is_empty());
    assert_eq!(step("panel", Value::Int(0)), ["none"]);
}
