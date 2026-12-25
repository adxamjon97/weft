//! Shadows around and inside a box, and colors of the theme.

use tiny_skia::Pixmap;
use weft_runtime::damage::Frame;
use weft_runtime::{Ui, Value};

fn ui(src: &str) -> Ui {
    Ui::new(weft_interp::load("t", src).unwrap())
}

/// A box of 60 x 40 at (30, 30) on a gray window, with `more` properties.
fn boxed(more: &str) -> Ui {
    ui(&format!(
        "Window {{ width: 120; height: 100; background: #808080\n Rectangle {{ x: 30; y: 30; width: 60; height: 40\n{more}\n }} }}"
    ))
}

fn red(pm: &Pixmap, x: u32, y: u32) -> u8 {
    pm.pixel(x, y).unwrap().red()
}

const DARK: &str = "shadow.color: #000000\n shadow.blur: 10\n shadow.x: 4\n shadow.y: 4";
const LIGHT: &str = "shadow2.color: #ffffff\n shadow2.blur: 10\n shadow2.x: -4\n shadow2.y: -4";

#[test]
fn a_raised_box_is_light_on_one_side_and_dark_on_the_other() {
    let pic = boxed(&format!("color: #808080; radius: 8\n{DARK}\n{LIGHT}")).snapshot(1.0);
    assert!(red(&pic, 27, 50) > 160 && red(&pic, 60, 27) > 160, "light from the left and from above");
    assert!(red(&pic, 92, 50) < 95 && red(&pic, 60, 72) < 95, "dark on the right and below");
    assert_eq!(red(&pic, 60, 50), 128, "the box itself");
    assert_eq!(red(&pic, 2, 2), 128, "far away");
}

#[test]
fn inset_turns_it_around_and_stays_inside() {
    let pic = boxed(&format!("color: #808080; radius: 8; shadow.inset: true\n{DARK}\n{LIGHT}")).snapshot(1.0);
    assert!(red(&pic, 31, 50) < 95 && red(&pic, 60, 31) < 95, "dark on the left and above");
    assert!(red(&pic, 88, 50) > 160 && red(&pic, 60, 68) > 160, "light on the right and below");
    assert_eq!(red(&pic, 60, 50), 128, "the middle");
    for (x, y) in [(28, 50), (60, 28), (91, 50), (60, 71), (30, 30)] {
        assert_eq!(red(&pic, x, y), 128, "outside at {x},{y}");
    }
}

/// As in a browser, so that a box that is seen through does not get darker.
#[test]
fn the_shadow_is_not_behind_the_box() {
    let pic = boxed(DARK).snapshot(1.0);
    assert_eq!(red(&pic, 60, 50), 128);
    assert!(red(&pic, 92, 50) < 95);
}

/// The middle of a straight side: half as dark as the shadow, then as a bell curve falls.
#[test]
fn blur_is_the_one_of_css() {
    for scale in [1.0, 2.0] {
        for blur in [4.0f32, 12.0, 20.0, 40.0] {
            let src = format!(
                "Window {{ width: 400; height: 400; background: #ffffff\n Rectangle {{ x: 100; y: 100; width: 200; height: 200\n shadow.color: #000000\n shadow.blur: {blur} }} }}"
            );
            let pic = ui(&src).snapshot(scale);
            let sigma = blur / 2.0 * scale;
            for (off, share) in [(0.0f32, 0.5), (1.0, 0.1587), (2.0, 0.0228)] {
                let at = (300.0 * scale + off * sigma).round() as u32;
                // Between the centers of two pixels.
                let line = |x: u32| red(&pic, x, (200.0 * scale) as u32) as f32;
                let got = if off == 0.0 {
                    line(at) + (line(at) - line(at + 1)) / 2.0
                } else {
                    (line(at - 1) + line(at)) / 2.0
                };
                let want = 255.0 * (1.0 - share);
                assert!((got - want).abs() < 6.0, "blur {blur}, scale {scale}, {off} sigma: {got}, not {want}");
            }
        }
    }
}

/// Every property of both shadows is noticed, and nothing of the old picture stays.
#[test]
fn changes_are_repainted() {
    let mut ui = boxed(&format!("color: #808080; radius: 8\n{DARK}\n{LIGHT}"));
    let mut frame = Frame::default();
    ui.render_changes(&mut frame, 120, 100, 1.0);
    let changes: [(&str, Value); 9] = [
        ("shadow.blur", 24.0.into()),
        ("shadow.x", (-9.0).into()),
        ("shadow2.y", 12.0.into()),
        ("shadow2.color", Value::Color(0xff0000ff)),
        ("shadow.inset", true.into()),
        ("shadow2.blur", 3.0.into()),
        ("shadow.inset", false.into()),
        ("shadow.color", Value::Color(0)),
        ("shadow2.color", Value::Color(0)),
    ];
    for (name, value) in changes {
        let n = ui.root.children()[0].clone();
        n.set(name, value);
        assert!(!ui.render_changes(&mut frame, 120, 100, 1.0).is_empty(), "{name} was not noticed");
        let whole = ui.snapshot(1.0);
        assert!(whole.data() == frame.pixmap().unwrap().data(), "{name}: something of the old picture stays");
    }
}

#[test]
fn a_shadow_keeps_to_the_clip() {
    for radius in [0, 12] {
        let src = format!(
            "Window {{ width: 120; height: 100; background: #ffffff\n Rectangle {{ x: 20; y: 20; width: 60; height: 60; radius: {radius}; clip: true\n Rectangle {{ x: 30; y: 30; width: 40; height: 40; color: #ffffff\n shadow.color: #000000\n shadow.blur: 20 }} }} }}"
        );
        let pic = ui(&src).snapshot(1.0);
        assert!(red(&pic, 45, 60) < 200, "inside");
        for i in 0..100 {
            assert_eq!(
                (red(&pic, i, 82), red(&pic, 82, i), red(&pic, 17, i)),
                (255, 255, 255),
                "radius {radius}, at {i}"
            );
        }
    }
}

/// `theme.x` in a property that is drawn, in one that is animated, and as an argument.
#[test]
fn colors_of_the_theme_are_resolved_and_follow_it() {
    let mut ui = ui("Window { width: 90; height: 30; theme: first ? \"material\" : \"weft\"
  property bool first: true
  Row {
    Rectangle { width: 30; height: 30; color: theme.primary }
    Rectangle { width: 30; height: 30; color: theme.primary\n animate color: 1 }
    Rectangle { width: 30; height: 30; color: mix(theme.primary, theme.primary, 0.5) }
  }
}");
    let mut colors = || {
        ui.snapshot(1.0);
        std::thread::sleep(std::time::Duration::from_millis(5));
        let pic = ui.snapshot(1.0);
        let c = [15, 45, 75].map(|x| pic.pixel(x, 15).unwrap()).map(|c| (c.red(), c.green(), c.blue()));
        ui.root.set("first", false);
        c
    };
    assert_eq!(colors(), [(0x67, 0x50, 0xa4); 3]);
    assert_eq!(colors(), [(0x25, 0x63, 0xeb); 3]);
}

/// Without a background of its own what is behind shows, and the focus is still seen.
#[test]
fn flat_controls_show_what_is_behind() {
    let mut ui = ui("Window { width: 200; height: 120; background: #336699
  Button { x: 0; y: 0; width: 90; height: 40; text: \"\"; flat: true }
  Button { x: 100; y: 0; width: 90; height: 40; text: \"\"; flat: true; primary: true }
  TextInput { x: 0; y: 60; width: 90; height: 40; flat: true }
}");
    let behind = |pic: &Pixmap, x, y| red(pic, x, y) == 0x33;
    let pic = ui.snapshot(1.0);
    for (x, y) in [(45, 0), (45, 20), (145, 0), (145, 20), (45, 60), (45, 80)] {
        assert!(behind(&pic, x, y), "at {x},{y}");
    }
    ui.pointer_down(60.0, 80.0);
    ui.pointer_up(60.0, 80.0);
    let pic = ui.snapshot(1.0);
    assert!(!behind(&pic, 45, 60) && behind(&pic, 45, 90), "only the outline of the focus");
}

/// The two sides of a relief are lighter and darker than the background of every theme.
#[test]
fn every_theme_has_a_relief() {
    for theme in weft_runtime::theme::BUILTIN {
        let src = format!(
            "Window {{ width: 60; height: 20; theme: \"{theme}\"\n Row {{ Rectangle {{ width: 20; height: 20; color: theme.shadowLight }}\n Rectangle {{ width: 20; height: 20; color: theme.shadowDark }} }} }}"
        );
        let pic = ui(&src).snapshot(1.0);
        let [light, dark, back] = [10, 30, 50].map(|x| red(&pic, x, 10));
        // Nothing is darker than black.
        assert!(light > back && (dark < back || back == 0), "{theme}: {light} {back} {dark}");
    }
}

/// The button of the Kit sinks while it is held and tells about the click.
#[test]
fn the_soft_button_sinks() {
    let kit = include_str!("../../../kit/soft-button/soft-button.weft");
    let kit = &kit[..kit.find("preview ").unwrap()];
    let mut ui = ui(&format!(
        "{kit}\nWindow {{ width: 200; height: 100\n property int hits: 0\n SoftButton {{ x: 40; y: 30; width: 120; onPushed: hits += 1 }} }}"
    ));
    ui.snapshot(1.0);
    let button = ui.root.children()[0].clone();
    assert!(!button.get("shadow.inset").as_bool());
    ui.pointer_down(100.0, 50.0);
    ui.snapshot(1.0);
    assert!(button.get("shadow.inset").as_bool());
    ui.pointer_up(100.0, 50.0);
    ui.snapshot(1.0);
    assert!(!button.get("shadow.inset").as_bool());
    assert_eq!(ui.root.get("hits").as_int(), 1);
}
