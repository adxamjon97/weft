//! `enter:` / `exit:` fade transitions: an element fades in when it appears and, when removed
//! from an `if`/`for` slot, is retained and fades out before it is dropped from the tree.

use weft_runtime::Ui;

const SRC: &str = r##"Window {
  width: 200; height: 200
  property bool show: true
  if show {
    Rectangle {
      id: box
      width: 50; height: 50
      color: "#ff0000"
      enter: fade 200
      exit: fade 200
    }
  }
}"##;

/// Advance the frozen clock to `ms` and render one frame (paint seeds `enter` starts, layout
/// reconciles `exit` transitions) — exactly what the window loop does each frame.
fn frame(ui: &mut Ui, ms: u64) {
    weft_runtime::freeze_clock(ms);
    let _ = ui.snapshot(1.0);
}

#[test]
fn enter_fades_in_and_exit_retains_then_drops() {
    let root = weft_interp::load("t.weft", SRC).unwrap_or_else(|e| panic!("{e}"));
    let mut ui = Ui::new(root);
    frame(&mut ui, 0); // first frame seeds the enter start at t=0
    let b = ui.root.find("box").expect("box present at start");

    // enter: opacity 0 -> 1 over 200ms (linear).
    weft_runtime::freeze_clock(0);
    assert!(b.lifecycle_opacity() < 0.01, "enter starts transparent");
    weft_runtime::freeze_clock(100);
    let mid = b.lifecycle_opacity();
    assert!((mid - 0.5).abs() < 0.1, "enter ~half-way at 100ms, got {mid}");
    weft_runtime::freeze_clock(200);
    assert!(b.lifecycle_opacity() > 0.99, "enter complete at 200ms");

    // Flip `show` off: the box leaves the `if` slot but must be retained and start fading out.
    weft_runtime::freeze_clock(300);
    ui.root.set("show", false);
    frame(&mut ui, 300);
    let b = ui.root.find("box").expect("box retained in the tree while exiting");
    weft_runtime::freeze_clock(300);
    assert!(b.lifecycle_opacity() > 0.99, "exit starts fully opaque");
    weft_runtime::freeze_clock(400);
    let m = b.lifecycle_opacity();
    assert!((m - 0.5).abs() < 0.1, "exit ~half-way 100ms in, got {m}");
    weft_runtime::freeze_clock(500);
    assert!(b.lifecycle_opacity() < 0.01, "exit faded out at +200ms");

    // Once the exit animation is over, the next frame drops the box from the tree.
    frame(&mut ui, 520);
    assert!(ui.root.find("box").is_none(), "box dropped after its exit animation");

    weft_runtime::unfreeze_clock();
}

#[test]
fn slide_and_scale_transform_then_settle() {
    type Check = fn(weft_runtime::node::Fx, &str);
    let cases: [(&str, Check); 2] = [
        ("slide", |fx, at| {
            if at == "mid" {
                assert!(fx.dy > 1.0, "slide is offset mid-enter, dy={}", fx.dy);
                assert_eq!(fx.scale, 1.0, "slide does not scale");
            } else {
                assert!(fx.dy.abs() < 0.01, "slide settles to dy=0, got {}", fx.dy);
            }
        }),
        ("scale", |fx, at| {
            if at == "mid" {
                assert!(fx.scale < 0.999 && fx.scale > 0.8, "scale is shrunk mid-enter, s={}", fx.scale);
                assert_eq!(fx.dy, 0.0, "scale does not slide");
            } else {
                assert!((fx.scale - 1.0).abs() < 0.01, "scale settles to 1, got {}", fx.scale);
            }
        }),
    ];
    for (kind, check) in cases {
        let src = format!(
            "Window {{ width: 100; height: 100\n  Rectangle {{ id: box; width: 40; height: 40; color: \"#f00\"; enter: {kind} 200 }}\n}}"
        );
        let root = weft_interp::load("t.weft", &src).unwrap_or_else(|e| panic!("{e}"));
        let mut ui = Ui::new(root);
        frame(&mut ui, 0); // seed enter start
        let b = ui.root.find("box").expect("box");
        weft_runtime::freeze_clock(100);
        check(b.lifecycle_fx(), "mid");
        weft_runtime::freeze_clock(200);
        check(b.lifecycle_fx(), "settled");
        weft_runtime::unfreeze_clock();
    }
}

#[test]
fn reentering_cancels_the_exit() {
    let root = weft_interp::load("t.weft", SRC).unwrap_or_else(|e| panic!("{e}"));
    let mut ui = Ui::new(root);
    frame(&mut ui, 0); // seed + settle enter
    frame(&mut ui, 200);

    // Start the exit, then bring it back before the fade finishes.
    weft_runtime::freeze_clock(300);
    ui.root.set("show", false);
    frame(&mut ui, 300);
    assert!(ui.root.find("box").is_some(), "exiting box still present");
    weft_runtime::freeze_clock(350);
    ui.root.set("show", true);
    frame(&mut ui, 350);
    let b = ui.root.find("box").expect("box back after re-entering");
    // The exit was cancelled and the box had already entered, so it is fully visible again.
    weft_runtime::freeze_clock(400);
    assert!(b.lifecycle_opacity() > 0.99, "re-entered box is opaque, got {}", b.lifecycle_opacity());

    weft_runtime::unfreeze_clock();
}
