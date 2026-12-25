//! A generated UI that is dropped is freed, whatever its bindings and handlers refer to.

use std::rc::Rc;
use weft::{Key, NodeRc, Ui};

/// Elements that outlive a UI that was used a little.
fn left_of(root: NodeRc) -> usize {
    let (w, h) = (root.get("width").as_real() as f32, root.get("height").as_real() as f32);
    let mut ui = Ui::new(root.clone());
    ui.update();
    for (x, y) in [(0.2, 0.2), (0.5, 0.5), (0.3, 0.7)] {
        ui.pointer_move(w * x, h * y);
        ui.pointer_down(w * x, h * y);
        ui.pointer_up(w * x, h * y);
        ui.key(Key::Tab);
        ui.snapshot(1.0);
    }
    let mut all = Vec::new();
    root.walk(&mut |n: &NodeRc| all.push(Rc::downgrade(n)));
    assert!(all.len() > 4);
    drop((ui, root));
    all.iter().filter(|n| n.strong_count() > 0).count()
}

weft::include_weft!("../../examples/gallery/main.weft" as Gallery);
weft::include_weft!("../../examples/virtual_list_demo.weft" as Rows);
weft::include_weft!("../../examples/filter_demo.weft" as Filter);
weft::include_weft!("../../examples/store_demo.weft" as Stores);
weft::include_weft!("../../examples/dialog_demo.weft" as Dialogs);
weft::include_weft!("../../examples/transitions_demo.weft" as Transitions);

#[test]
fn a_dropped_ui_leaves_no_elements() {
    type New = fn() -> NodeRc;
    let new: [(&str, New); 6] = [
        ("gallery", || Gallery::new().root().clone()),
        ("rows made on demand", || Rows::new().root().clone()),
        ("a list with a filter", || Filter::new().root().clone()),
        ("a store", || Stores::new().root().clone()),
        ("dialogs", || Dialogs::new().root().clone()),
        ("transitions", || Transitions::new().root().clone()),
    ];
    for (name, new) in new {
        assert_eq!(left_of(new()), 0, "{name}");
    }
}
