//! Laying out only what changed gives the same rectangles as laying out everything.

use weft_runtime::layout::{forget, shown_children};
use weft_runtime::node::{NodeRc, Rect};
use weft_runtime::{Key, Ui, Value, freeze_clock};

/// Small repeatable random numbers (xorshift).
struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

fn all(n: &NodeRc, out: &mut Vec<NodeRc>) {
    out.push(n.clone());
    for c in shown_children(n) {
        all(&c, out);
    }
}

type Place = (String, Rect, Rect, f32);

fn places(ui: &Ui) -> Vec<Place> {
    let mut nodes = Vec::new();
    all(&ui.root, &mut nodes);
    let place = |n: &NodeRc| (n.name.clone(), n.geom.get(), n.ink.get(), n.state.borrow().scroll_max);
    nodes.iter().map(place).collect()
}

/// Set a random property of a random element, or act as the user would.
fn step(ui: &mut Ui, r: &mut Rng) -> String {
    let (x, y) = (r.below(ui.width as usize) as f32, r.below(ui.height as usize) as f32);
    match r.below(12) {
        0 | 1 => {
            ui.pointer_move(x, y);
            ui.pointer_down(x, y);
            ui.pointer_up(x, y);
            format!("click {x} {y}")
        }
        2 => {
            let dy = r.below(400) as f32 - 200.0;
            ui.wheel(x, y, dy);
            format!("wheel {x} {y} {dy}")
        }
        3 => {
            ui.key(if r.below(2) == 0 { Key::Tab } else { Key::Space });
            ui.text_input("aЖ");
            "keys".into()
        }
        4 => {
            ui.resize(200.0 + r.below(500) as f32, 200.0 + r.below(500) as f32);
            format!("resize {} {}", ui.width, ui.height)
        }
        _ => {
            let mut nodes = Vec::new();
            every(&ui.root, &mut nodes);
            let n = &nodes[r.below(nodes.len())];
            let some = r.below(60) as f64;
            let (name, value): (&str, Value) = match r.below(16) {
                0 => ("width", (some * 5.0).into()),
                1 => ("height", (some * 2.0).into()),
                2 => ("visible", (r.below(3) > 0).into()),
                3 => ("text", "word ".repeat(r.below(12)).as_str().into()),
                4 => ("spacing", (some / 3.0).into()),
                5 => ("padding", (some / 3.0).into()),
                6 => ("margin", (some / 4.0).into()),
                7 => ("grow", (r.below(3) as f64).into()),
                8 => ("font.size", (8.0 + some / 3.0).into()),
                9 => ("align", ["start", "center", "end", "stretch"][r.below(4)].into()),
                10 => ("wrap", (r.below(2) == 0).into()),
                11 => ("minWidth", (some * 3.0).into()),
                12 => ("x", some.into()),
                13 => ("scrollY", (some * 10.0).into()),
                14 => ("open", (r.below(2) == 0).into()),
                _ => ("shadow.blur", some.into()),
            };
            n.set(name, value.clone());
            format!("{} {:?}: {name} = {value}", n.name, n.id_name)
        }
    }
}

/// Hidden ones too.
fn every(n: &NodeRc, out: &mut Vec<NodeRc>) {
    out.push(n.clone());
    for c in n.children() {
        every(&c, out);
    }
}

fn run(path: &std::path::Path, seed: u64) {
    let Ok((root, _)) = weft_interp::load_file(path) else { return };
    let mut ui = Ui::new(root);
    let mut r = Rng(seed);
    let mut log = Vec::new();
    for t in 0..60 {
        freeze_clock(t * 40);
        if t > 0 {
            log.push(step(&mut ui, &mut r));
        }
        // Sizes that depend on `actualWidth` settle one frame later.
        ui.update();
        ui.update();
        let kept = places(&ui);
        if kept.len() > 5000 {
            return; // a list that lost its height shows all of its rows; right, but slow to repeat
        }
        forget(&ui.root);
        ui.update();
        let fresh = places(&ui);
        assert_eq!(kept.len(), fresh.len(), "{} step {t} after {log:#?}", path.display());
        for (a, b) in kept.iter().zip(&fresh) {
            assert_eq!(a, b, "{} step {t} after {log:#?}", path.display());
        }
    }
}

/// Every example, under random input and random changes of properties.
#[test]
fn kept_layout_matches_a_fresh_one() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples");
    let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    files.retain(|p| p.extension().is_some_and(|e| e == "weft") && !p.to_string_lossy().ends_with(".test.weft"));
    files.sort();
    assert!(files.len() > 30);
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some(path) = files.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    for seed in 1..=5 {
                        run(path, seed * 0x9e37_79b9);
                    }
                }
            });
        }
    });
}

/// The kept layout equals a fresh one after each of `changes`.
fn check(src: &str, changes: &[&dyn Fn(&mut Ui)]) {
    let mut ui = Ui::new(weft_interp::load("t", src).unwrap());
    ui.snapshot(1.0);
    for (i, change) in changes.iter().enumerate() {
        change(&mut ui);
        ui.update(); // once: a second one could hide a change that was noticed late
        let kept = places(&ui);
        forget(&ui.root);
        ui.update();
        assert_eq!(kept, places(&ui), "change {i}");
        assert!(kept.iter().all(|p| p.1.w > 0.0 && p.1.h > 0.0), "change {i}: everything has a place");
    }
}

#[test]
fn a_virtualized_list_follows_scrolling_resizing_and_its_model() {
    let src = r##"Window { width: 200; height: 300
  property int count: 500
  ListView { id: list; grow: 1; rowHeight: 20
    for i in range(count) { Row { Text { text: "Row {i}" } } }
  }
}"##;
    let scroll = |y: f64| move |ui: &mut Ui| ui.root.find("list").unwrap().set("scrollY", y);
    check(
        src,
        &[
            &scroll(400.0),
            &scroll(410.0),
            &|ui| _ = ui.wheel(50.0, 50.0, -3000.0),
            &scroll(9000.0),
            &|ui| ui.resize(200.0, 150.0),
            &|ui| ui.root.set("count", 30),
            &|ui| ui.resize(250.0, 700.0),
            &|ui| ui.root.set("count", 5000),
            &scroll(70_000.0),
            &|ui| ui.root.find("list").unwrap().set("rowHeight", 35.0),
        ],
    );
}

#[test]
fn a_size_from_the_theme_follows_the_theme() {
    let src = r##"Window { width: 200; height: 300; theme: "weft"
  Row { Icon { name: "check"; size: theme.radius } Text { text: "next" } }
}"##;
    let mut ui = Ui::new(weft_interp::load("t", src).unwrap());
    let mut size = |theme: &str| {
        ui.root.set("theme", theme);
        ui.snapshot(1.0); // painting makes the theme the current one
        ui.update();
        ui.root.children()[0].children()[0].geom.get().w
    };
    let radius = |theme: &str| weft_runtime::theme::find(theme).unwrap().radius;
    assert_ne!(radius("weft"), radius("material"));
    for theme in ["weft", "material", "weft"] {
        assert_eq!(size(theme), radius(theme), "{theme}");
    }
}

/// taffy keeps the absolute children of an element whose last child is gone.
#[test]
fn the_last_absolute_child_can_go() {
    let src = r##"Window { width: 200; height: 300
  property bool on: true
  if on { Rectangle { x: 5; y: 5; width: 10; height: 10 } }
}"##;
    check(src, &[&|ui| ui.root.set("on", false), &|ui| ui.root.set("on", true), &|ui| ui.root.set("on", false)]);
}
