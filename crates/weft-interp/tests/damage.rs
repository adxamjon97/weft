//! Repainting only the changed areas gives the same picture as painting everything.

use weft_runtime::damage::Frame;
use weft_runtime::{Key, Ui, freeze_clock};

/// Small repeatable random numbers (xorshift).
struct Rng(u64);
impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

/// Compare with a full repaint: the largest difference of a color channel, and the longest line of
/// adjacent pixels, across or down, that are off by more than a level or two.
fn difference(ui: &mut Ui, frame: &Frame, scale: f32) -> (u8, usize) {
    let full = ui.snapshot(scale);
    let kept = frame.pixmap().unwrap();
    assert_eq!((full.width(), full.height()), (kept.width(), kept.height()));
    let most = |(a, b): (&[u8; 4], &[u8; 4])| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
    let diffs: Vec<u8> = full.data().as_chunks().0.iter().zip(kept.data().as_chunks().0).map(most).collect();
    let w = full.width() as usize;
    let (mut across, mut down, mut longest) = (0, vec![0; w], 0);
    for (i, &d) in diffs.iter().enumerate() {
        let x = i % w;
        if x == 0 {
            across = 0;
        }
        (across, down[x]) = if d > 2 { (across + 1, down[x] + 1) } else { (0, 0) };
        longest = longest.max(across).max(down[x]);
    }
    (diffs.into_iter().max().unwrap(), longest)
}

/// The antialiased edge of a curve may round a sample or two the other way when it is painted at
/// another offset. That gives single pixels, a few levels off, at every curve in the picture. A
/// missed repaint leaves whole lines and areas.
fn same_picture((most, line): (u8, usize)) -> bool {
    most <= 32 && line <= 3
}

fn step(ui: &mut Ui, r: &mut Rng) -> String {
    let (x, y) = (r.below(ui.width as u64) as f32, r.below(ui.height as u64) as f32);
    match r.below(8) {
        0 | 1 => {
            ui.pointer_move(x, y);
            format!("move {x} {y}")
        }
        2 | 3 => {
            ui.pointer_move(x, y);
            ui.pointer_down(x, y);
            ui.pointer_up(x, y);
            format!("click {x} {y}")
        }
        4 => {
            let dy = r.below(400) as f32 - 200.0;
            ui.wheel(x, y, dy);
            format!("wheel {x} {y} {dy}")
        }
        5 => {
            ui.text_input("aЖ");
            "type".into()
        }
        6 => {
            let keys = [Key::Tab, Key::Space, Key::Down, Key::Up, Key::Escape, Key::Backspace, Key::SelectAll];
            let k = r.below(keys.len() as u64) as usize;
            ui.key(keys[k].clone());
            format!("key {k}")
        }
        _ => "wait".into(),
    }
}

/// 25 random steps in one example. Returns (partial repaints, steps).
fn run(path: &std::path::Path, i: usize) -> (u32, u32) {
    let Ok((root, _)) = weft_interp::load_file(path) else { return (0, 0) };
    let mut ui = Ui::new(root);
    let scale = if i.is_multiple_of(2) { 1.0 } else { 1.5 };
    let (w, h) = ((ui.width * scale).ceil() as u32, (ui.height * scale).ceil() as u32);
    let (mut frame, mut r, mut log, mut partial) = (Frame::default(), Rng(0x9e37_79b9 + i as u64), Vec::new(), 0);
    for t in 0..25 {
        freeze_clock(t * 40);
        if t > 0 {
            log.push(step(&mut ui, &mut r));
        }
        let areas = ui.render_changes(&mut frame, w, h, scale);
        let painted: i64 = areas.iter().map(|a| (a.x1 - a.x0) as i64 * (a.y1 - a.y0) as i64).sum();
        partial += (painted < w as i64 * h as i64) as u32;
        let diff = difference(&mut ui, &frame, scale);
        assert!(
            same_picture(diff),
            "{}: (most, line) = {diff:?} at step {t}; repainted {areas:?} after {log:#?}",
            path.display()
        );
    }
    (partial, 25)
}

/// Every example under random input, with the clock running through its transitions.
#[test]
fn partial_repaint_matches_a_full_one() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples");
    let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    files.retain(|p| p.extension().is_some_and(|e| e == "weft") && !p.to_string_lossy().ends_with(".test.weft"));
    files.sort();
    assert!(files.len() > 30);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let worker = || {
        let mut sum = (0, 0);
        loop {
            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let Some(path) = files.get(i) else { return sum };
            let (p, n) = run(path, i);
            sum = (sum.0 + p, sum.1 + n);
        }
    };
    let (partial, steps) = std::thread::scope(|s| {
        let all: Vec<_> = (0..4).map(|_| s.spawn(worker)).collect();
        all.into_iter().map(|t| t.join().unwrap()).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
    });
    assert!(partial * 2 > steps, "most frames are partial: {partial} of {steps}");
}

const COUNTER: &str = r##"Window { width: 400; height: 300; background: "#ffffff"
  property int n: 0
  Text { id: label; text: "n = {n}" }
  Rectangle { id: far; height: 40; color: "#eeeeee" }
}"##;

#[test]
fn only_the_changed_text_is_repainted() {
    let mut ui = Ui::new(weft_interp::load("t", COUNTER).unwrap());
    let mut frame = Frame::default();
    assert_eq!(ui.render_changes(&mut frame, 400, 300, 1.0).len(), 1);
    assert!(ui.render_changes(&mut frame, 400, 300, 1.0).is_empty(), "nothing changed");
    ui.root.set("n", 1);
    let areas = ui.render_changes(&mut frame, 400, 300, 1.0);
    assert_eq!(areas.len(), 1);
    assert!(areas[0].y1 < 50 && areas[0].x1 < 150, "{areas:?}");
    assert_eq!(difference(&mut ui, &frame, 1.0).0, 0);
}

#[test]
fn a_new_size_scale_or_tree_repaints_everything() {
    let mut ui = Ui::new(weft_interp::load("t", COUNTER).unwrap());
    let mut frame = Frame::default();
    let full = |f: &mut Frame, ui: &mut Ui, w: u32, h: u32, s: f32| {
        let a = ui.render_changes(f, w, h, s);
        a.len() == 1 && (a[0].x0, a[0].y0, a[0].x1, a[0].y1) == (0, 0, w as i32, h as i32)
    };
    assert!(full(&mut frame, &mut ui, 400, 300, 1.0));
    ui.resize(200.0, 150.0);
    assert!(full(&mut frame, &mut ui, 200, 150, 1.0));
    ui.resize(100.0, 75.0);
    assert!(full(&mut frame, &mut ui, 200, 150, 2.0));
    ui.replace_root(weft_interp::load("t", COUNTER).unwrap());
    assert!(full(&mut frame, &mut ui, 200, 150, 2.0));
}

/// Random input rarely changes just one thing, so here every property is changed alone.
#[test]
fn each_visual_property_is_noticed() {
    let src = r##"Window { width: 400; height: 300; background: "#ffffff"
  property color c: "#cc2020"
  property real o: 1.0
  property real rad: 4
  property int bw: 1
  property color bc: "#2020cc"
  property int fs: 14
  property string s: "abc"
  Text { text: s; color: c; font.size: fs; opacity: o }
  Rectangle { width: 120; height: 50; color: c; radius: rad; border.width: bw; border.color: bc; opacity: o }
  Button { text: s }
}"##;
    let changes: [(&str, weft_runtime::Value); 7] = [
        ("c", "#20cc20".into()),
        ("o", 0.5.into()),
        ("rad", 20.0.into()),
        ("bw", 5.into()),
        ("bc", "#cccc20".into()),
        ("fs", 22.into()),
        ("s", "abd".into()),
    ];
    for (name, value) in changes {
        let mut ui = Ui::new(weft_interp::load("t", src).unwrap());
        let mut frame = Frame::default();
        ui.render_changes(&mut frame, 400, 300, 1.0);
        ui.root.set(name, value);
        let areas = ui.render_changes(&mut frame, 400, 300, 1.0);
        assert!(!areas.is_empty(), "{name} was not noticed");
        let diff = difference(&mut ui, &frame, 1.0);
        assert!(same_picture(diff), "{name}: (most, line) = {diff:?}");
    }
}

#[test]
fn a_border_wider_than_its_box_is_drawn() {
    let src = "Window { width: 60; height: 60\n Rectangle { width: 20; height: 20; radius: 5; border.width: 1900; border.color: \"#ff0000\" } }";
    let mut ui = weft_runtime::Ui::new(weft_interp::load("t.weft", src).unwrap());
    ui.update();
    ui.snapshot(1.0);
}

/// `polyline` spreads the values over the whole canvas and leaves a gap where a value is missing.
#[test]
fn a_polyline_fills_the_canvas_and_keeps_gaps() {
    let src = "Window { width: 120; height: 60; background: #ffffff\n Canvas { x: 0; y: 0; width: 120; height: 60\n \
               onDraw: { stroke(#000000, 4)\n polyline([0.0, 10, 10, sqrt(-1), 5, 5, 5], 0, 10) } } }";
    let mut ui = Ui::new(weft_interp::load("t", src).unwrap());
    ui.update();
    let pic = ui.snapshot(1.0);
    let dark = |x: u32, y: u32| pic.pixel(x, y).unwrap().red() < 100;
    // Up from the lower left corner, then along the top, a gap around the fourth value, then the middle.
    assert!(dark(10, 30) && dark(30, 1), "rise and top");
    assert!((44..76).all(|x| (0..60).all(|y| !dark(x, y))), "gap");
    assert!(dark(90, 30) && dark(118, 30) && !dark(90, 10), "middle to the right edge");
}
