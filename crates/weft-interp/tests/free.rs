//! A UI that is dropped is freed, whatever its bindings and handlers refer to.

use std::rc::Rc;
use weft_runtime::{Key, NodeRc, Ui};

/// Every example, used a little and dropped: none of its elements stays.
#[test]
fn a_dropped_ui_leaves_no_elements() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples");
    let mut left = Vec::new();
    let mut seen = 0;
    for f in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
        let Ok((root, _)) = weft_interp::load_file(&f) else { continue };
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
        seen += all.len();
        drop((ui, root));
        let kept = all.iter().filter(|n| n.strong_count() > 0).count();
        if kept > 0 {
            left.push(format!("{}: {kept} of {}", f.file_name().unwrap().display(), all.len()));
        }
    }
    assert!(seen > 500, "{seen}");
    assert!(left.is_empty(), "{left:#?}");
}

/// A `store` is outside the tree and still lives exactly as long as it.
#[test]
fn a_store_lives_as_long_as_the_ui() {
    let src = "store S { property int n: 1 }\nWindow { property int twice: S.n * 2\n Button { onClicked: S.n += 1 } }";
    let root = weft_interp::load("t", src).unwrap();
    assert_eq!(root.get("twice").as_int(), 2);
    let button = root.children()[0].clone();
    button.emit("clicked", &[]);
    assert_eq!(root.get("twice").as_int(), 4);
    let weak = Rc::downgrade(&root);
    drop(root);
    assert!(weak.upgrade().is_none());
    button.emit("clicked", &[]); // held by somebody: does nothing, and does not panic
}
