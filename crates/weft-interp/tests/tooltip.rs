//! `tooltip`, `animations: false` and `font.mono`.

use weft_runtime::{Key, Ui, freeze_clock};

fn ui(src: &str) -> Ui {
    let mut ui = Ui::new(weft_interp::load("t", src).unwrap());
    ui.update();
    ui
}

const TIPS: &str = "Window { width: 300; height: 200; background: #ffffff
  Rectangle { x: 10; y: 10; width: 100; height: 60; tooltip: \"the outer one\"
    Text { x: 10; y: 10; width: 40; height: 20; text: \" \"; tooltip: \"the inner one, much longer than the other\" }
  }
  Button { x: 200; y: 170; width: 90; height: 25; text: \" \"; tooltip: \"in the corner\" }
}";

/// The columns and rows of the picture that differ from the one without a tooltip.
fn changed(ui: &mut Ui, plain: &[u8]) -> Option<(usize, usize, usize, usize)> {
    let pic = ui.snapshot(1.0);
    let w = pic.width() as usize;
    let at = pic.data().chunks(4).zip(plain.chunks(4)).enumerate().filter(|(_, (a, b))| a != b).map(|(i, _)| i);
    at.fold(None, |found, i| {
        let (x, y) = (i % w, i / w);
        let (x0, y0, x1, y1) = found.unwrap_or((x, y, x, y));
        Some((x0.min(x), y0.min(y), x1.max(x), y1.max(y)))
    })
}

#[test]
fn a_tooltip_appears_after_a_rest_and_goes_away() {
    freeze_clock(0);
    let mut ui = ui(TIPS);
    let plain = ui.snapshot(1.0).data().to_vec();
    ui.pointer_move(90.0, 60.0);
    assert!(ui.pump_tooltip().is_some(), "it waits");
    assert_eq!(changed(&mut ui, &plain), None);
    freeze_clock(400);
    ui.pointer_move(91.0, 60.0);
    freeze_clock(800);
    assert!(ui.pump_tooltip().is_some(), "a movement starts the wait again");
    freeze_clock(900);
    assert!(ui.pump_tooltip().is_none());
    let (x0, y0, outer, _) = changed(&mut ui, &plain).expect("shown");
    assert!(x0 >= 95 && y0 >= 75, "beside the pointer: {x0} {y0}");

    // Straight to another one: no wait, and it does not leave the window.
    ui.pointer_move(30.0, 30.0);
    let inner = changed(&mut ui, &plain).expect("the inner one").2;
    assert!(inner > outer);
    ui.pointer_move(280.0, 180.0);
    let hover = {
        let shown = changed(&mut ui, &plain).expect("shown");
        assert!(shown.1 < 165 && shown.2 < 299, "above the pointer and inside: {shown:?}");
        ui.key(Key::Escape);
        changed(&mut ui, &plain).expect("the button is hovered")
    };
    assert!(hover.1 >= 165, "a key hides it");

    // Nothing to explain here.
    ui.pointer_move(150.0, 120.0);
    freeze_clock(5000);
    assert!(ui.pump_tooltip().is_none());
    assert_eq!(changed(&mut ui, &plain), None);
}

#[test]
fn a_dialog_covers_the_tooltips_below() {
    freeze_clock(0);
    let src = TIPS.replace("  Button", "  Dialog { open: true; Text { text: \"x\" } }\n  Button");
    let mut ui = ui(&src);
    ui.pointer_move(90.0, 60.0);
    assert!(ui.pump_tooltip().is_none());
}

#[test]
fn without_animations_changes_show_at_once() {
    let src = |on: bool| {
        format!(
            "Window {{ id: w; width: 100; height: 100; background: #ffffff; animations: {on}; property bool open: false
              if w.open: Rectangle {{ x: 0; y: 0; width: 50; height: 50; color: #ff0000; enter: fade 1000; exit: fade 1000 }}
              Rectangle {{ x: 50; y: 50; width: 50; height: 50; color: w.open ? #0000ff : #00ff00; animate color: 1000 }}
            }}"
        )
    };
    let look = |ui: &mut Ui| {
        let p = ui.snapshot(1.0);
        [(20, 20), (70, 70)].map(|(x, y)| p.pixel(x, y).map(|c| (c.red(), c.green(), c.blue())).unwrap())
    };
    for on in [true, false] {
        freeze_clock(0);
        let mut ui = ui(&src(on));
        look(&mut ui);
        ui.root.set("open", true);
        let opened = look(&mut ui) == [(255, 0, 0), (0, 0, 255)];
        ui.root.set("open", false);
        let closed = look(&mut ui) == [(255, 255, 255), (0, 255, 0)];
        assert_eq!((opened, closed), (!on, !on || closed), "animations: {on}");
    }
}

#[test]
fn mono_letters_have_one_width() {
    let width = |text: &str, mono: bool| {
        let ui = ui(&format!(
            "Window {{ width: 400; height: 100; align: start; Text {{ text: \"{text}\"; font.mono: {mono}; font.bold: true }} }}"
        ));
        ui.root.children()[0].geom.get().w
    };
    assert_eq!(width("iiii1", true), width("ЖWм80", true));
    assert_ne!(width("iiii1", false), width("ЖWм80", false));
}
