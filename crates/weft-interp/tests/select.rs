//! Selecting text with the mouse and with Shift: `Text { selectable: true }`, TextInput, TextArea.

use weft_runtime::{Key, NodeRc, Ui, clipboard, code, freeze_clock};

fn open(body: &str) -> (Ui, NodeRc) {
    let src = format!("Window {{\n  width: 400; height: 300\n  property string log: \"\"\n{body}\n}}");
    let root = weft_interp::load("test.weft", &src).unwrap_or_else(|e| panic!("{e}"));
    let mut ui = Ui::new(root);
    ui.update();
    let n = ui.root.find("t").unwrap();
    (ui, n)
}

fn press(ui: &mut Ui, (x, y): (f32, f32)) {
    ui.pointer_down(x, y);
    ui.pointer_up(x, y);
}

fn drag(ui: &mut Ui, (x0, y0): (f32, f32), (x1, y1): (f32, f32)) {
    ui.pointer_down(x0, y0);
    ui.pointer_move(x1, y1);
    ui.pointer_up(x1, y1);
}

/// What Ctrl+C takes, or nothing.
fn copied(ui: &mut Ui) -> String {
    clipboard::set("");
    ui.key(Key::Copy);
    clipboard::get()
}

/// Bluish points of a white window with dark text: the highlight.
fn blue(ui: &mut Ui, from_y: f32, to_y: f32) -> usize {
    let pm = ui.snapshot(1.0);
    let lit = |x, y| pm.pixel(x, y).is_some_and(|c| c.blue() as i32 - c.red() as i32 > 30);
    (from_y as u32..to_y as u32).map(|y| (0..400).filter(|x| lit(*x, y)).count()).sum()
}

const PLAIN: &str = "  background: white\n  align: start";

#[test]
fn a_drag_selects_and_a_click_elsewhere_clears() {
    let (mut ui, n) = open(&format!("{PLAIN}\n  Text {{ id: t; text: \"Hello World\"; selectable: true }}"));
    let r = n.geom.get();
    let y = r.y + r.h / 2.0;
    assert_eq!(copied(&mut ui), "");
    drag(&mut ui, (r.x + 1.0, y), (r.x + r.w + 50.0, y));
    assert_eq!(copied(&mut ui), "Hello World", "a drag may leave the text");
    assert!(blue(&mut ui, 0.0, 300.0) > 300, "the highlight is drawn");
    // Backwards, and away from the text.
    drag(&mut ui, (r.x + r.w - 1.0, y), (r.x, y));
    assert_eq!(copied(&mut ui), "Hello World");
    press(&mut ui, (300.0, 200.0));
    assert_eq!(copied(&mut ui), "");
    assert_eq!(blue(&mut ui, 0.0, 300.0), 0);
    press(&mut ui, (r.x + 1.0, y));
    assert_eq!(copied(&mut ui), "", "a click alone selects nothing");
    ui.key(Key::SelectAll);
    assert_eq!(copied(&mut ui), "Hello World");
    ui.key(Key::Escape);
    assert_eq!(copied(&mut ui), "");
}

#[test]
fn clicks_take_a_word_and_all() {
    let (mut ui, n) = open("  Text { id: t; text: \"bir so\u{2bb}z, oxiri\"; selectable: true }");
    let r = n.geom.get();
    let at = (r.x + 30.0, r.y + r.h / 2.0);
    press(&mut ui, at);
    press(&mut ui, at);
    assert_eq!(copied(&mut ui), "so\u{2bb}z");
    press(&mut ui, at);
    assert_eq!(copied(&mut ui), "bir so\u{2bb}z, oxiri");
    press(&mut ui, at);
    assert_eq!(copied(&mut ui), "", "the fourth starts again");
    // A drag from a word keeps all of the word.
    press(&mut ui, (r.x + 200.0, 200.0));
    press(&mut ui, at);
    drag(&mut ui, at, (r.x, at.1));
    assert_eq!(copied(&mut ui), "bir so\u{2bb}z");
}

#[test]
fn lines_are_selected_where_they_are() {
    for (text, more) in [("one\\ntwo\\nthree", ""), ("one\\ntwo\\nthree", "textAlign: \"center\"; padding: 20")] {
        let (mut ui, n) =
            open(&format!("  background: white\n  Text {{ id: t; text: \"{text}\"; selectable: true; {more} }}"));
        let r = n.geom.get();
        let pad = n.get("padding").as_real() as f32;
        let line = (r.h - 2.0 * pad) / 3.0;
        let middle = |i: f32| r.y + pad + line * (i + 0.5);
        drag(&mut ui, (0.0, middle(1.0)), (400.0, middle(1.0)));
        assert_eq!(copied(&mut ui), "two");
        assert_eq!(blue(&mut ui, 0.0, middle(0.5)), 0, "the line above is not lit");
        assert!(blue(&mut ui, middle(0.5), middle(1.5)) > 50);
        assert_eq!(blue(&mut ui, middle(1.5) + 1.0, 300.0), 0, "nor the one below");
        drag(&mut ui, (0.0, middle(0.0)), (400.0, middle(1.0)));
        assert_eq!(copied(&mut ui), "one\ntwo");
    }
}

#[test]
fn wrapped_text_and_an_ellipsis() {
    let words = "one two three four five six seven eight nine ten";
    let (mut ui, n) =
        open(&format!("{PLAIN}\n  Text {{ id: t; text: \"{words}\"; width: 90; wrap: true; selectable: true }}"));
    let r = n.geom.get();
    drag(&mut ui, (r.x, r.y + 2.0), (r.x + r.w, r.y + r.h - 2.0));
    assert_eq!(copied(&mut ui), words);
    let (mut ui, n) =
        open(&format!("{PLAIN}\n  Text {{ id: t; text: \"{words}\"; width: 90; maxLines: 1; selectable: true }}"));
    let r = n.geom.get();
    drag(&mut ui, (r.x, r.y + 2.0), (r.x + r.w + 20.0, r.y + 2.0));
    let shown = copied(&mut ui);
    assert!(words.starts_with(&shown) && !shown.is_empty() && shown.len() < 15, "what is seen: {shown:?}");
    ui.key(Key::SelectAll);
    assert_eq!(copied(&mut ui), words);
}

const CARD: &str = "  Rectangle {\n    height: 60\n    onClicked: log = log + \"card;\"\n    \
                    Text { id: t; text: \"Hello World\"; selectable: LOOSE }\n  }\n  TextInput { id: f; text: \"abc\" }";

#[test]
fn a_card_around_it_is_still_clicked() {
    let (mut ui, n) = open(&CARD.replace("LOOSE", "true"));
    let r = n.geom.get();
    let y = r.y + r.h / 2.0;
    press(&mut ui, (r.x + 5.0, y));
    assert_eq!(ui.root.text("log"), "card;");
    drag(&mut ui, (r.x + 1.0, y), (r.x + 40.0, y));
    assert_eq!(ui.root.text("log"), "card;", "a selection is not a click");
    // The card has the keyboard focus; the text has the copy.
    assert!(!copied(&mut ui).is_empty());
    // A move that selects nothing.
    ui.pointer_up(0.0, 0.0);
    drag(&mut ui, (300.0, r.y + 40.0), (301.0, r.y + 40.0));
    assert_eq!(ui.root.text("log"), "card;card;");
    assert_eq!(copied(&mut ui), "");
}

#[test]
fn tab_passes_it_and_ends_the_selection() {
    let (mut ui, n) = open(&CARD.replace("LOOSE", "true"));
    let r = n.geom.get();
    drag(&mut ui, (r.x, r.y + 5.0), (r.x + r.w, r.y + 5.0));
    let f = ui.root.find("f").unwrap();
    ui.key(Key::Tab);
    assert!(f.get("focused").as_bool(), "from the card to the field");
    ui.key(Key::SelectAll);
    assert_eq!(copied(&mut ui), "abc");
    // The other way round: the text takes the copy from the field.
    drag(&mut ui, (r.x, r.y + 5.0), (r.x + r.w, r.y + 5.0));
    assert!(!f.get("focused").as_bool());
    assert_eq!(copied(&mut ui), "Hello World");
}

#[test]
fn other_texts_are_as_before() {
    let (mut ui, n) = open(&CARD.replace("LOOSE", "false"));
    let r = n.geom.get();
    let y = r.y + r.h / 2.0;
    drag(&mut ui, (r.x + 1.0, y), (r.x + 40.0, y));
    assert_eq!(ui.root.text("log"), "card;");
    assert_eq!(copied(&mut ui), "");
    assert!(!ui.over_text());
    n.set("selectable", true);
    ui.pointer_move(r.x + 1.0, y);
    assert!(ui.over_text(), "a text cursor");
}

#[test]
fn a_text_that_changes_keeps_what_fits() {
    let (mut ui, n) = open("  Text { id: t; text: \"привет мир\"; selectable: true }");
    let r = n.geom.get();
    drag(&mut ui, (r.x, r.y + 5.0), (r.x + r.w, r.y + 5.0));
    n.set("text", "a — b");
    ui.snapshot(1.0);
    assert_eq!(copied(&mut ui), "a — b");
    n.set("text", "");
    ui.snapshot(1.0);
    assert_eq!(copied(&mut ui), "");
}

const KINDS: [&str; 3] = ["Text", "TextInput", "TextArea"];

/// One of them with this text, and where its first line starts.
fn field(kind: &str, text: &str, more: &str) -> (Ui, NodeRc, (f32, f32)) {
    let select = if kind == "Text" { "; selectable: true" } else { "" };
    let (ui, n) = open(&format!("{PLAIN}\n  {kind} {{ id: t; text: \"{text}\"{select}; {more} }}"));
    let r = n.geom.get();
    let inside = if kind == "Text" { 0.0 } else { 10.0 };
    (ui, n, (r.x + inside, r.y + if kind == "Text" { 8.0 } else { 17.0 }))
}

fn shift_press(ui: &mut Ui, (x, y): (f32, f32)) {
    ui.pointer_down_with_shift(x, y);
    ui.pointer_up(x, y);
}

#[test]
fn shift_and_a_press_extend() {
    for kind in KINDS {
        let (mut ui, n, (x, y)) = field(kind, "one two three", "width: 300");
        press(&mut ui, (x, y));
        shift_press(&mut ui, (x + 280.0, y));
        assert_eq!(copied(&mut ui), "one two three", "{kind}");
        shift_press(&mut ui, (x + 24.0, y));
        assert_eq!(copied(&mut ui), "one", "{kind}: from the same start");
        // The other way, then on by dragging.
        press(&mut ui, (x + 280.0, y));
        ui.pointer_down_with_shift(x + 24.0, y);
        assert_eq!(copied(&mut ui), " two three", "{kind}");
        ui.pointer_move(x, y);
        ui.pointer_up(x, y);
        assert_eq!(copied(&mut ui), "one two three", "{kind}");
        // Where nothing was pressed it is a plain press.
        press(&mut ui, (390.0, 290.0));
        shift_press(&mut ui, (x + 24.0, y));
        assert_eq!(copied(&mut ui), "", "{kind}");
        assert_eq!(n.state.borrow().caret, 3);
    }
}

#[test]
fn a_double_click_goes_on_by_words() {
    for kind in KINDS {
        let (mut ui, _, (x, y)) = field(kind, "one two three four", "width: 300");
        press(&mut ui, (x + 40.0, y));
        ui.pointer_down(x + 40.0, y);
        assert_eq!(copied(&mut ui), "two", "{kind}");
        ui.pointer_move(x + 75.0, y);
        assert_eq!(copied(&mut ui), "two three", "{kind}");
        ui.pointer_move(x + 10.0, y);
        assert_eq!(copied(&mut ui), "one two", "{kind}");
        ui.pointer_up(x + 10.0, y);
    }
}

#[test]
fn three_clicks_take_a_paragraph_of_an_area() {
    for (kind, all) in [("TextInput", "one two"), ("TextArea", "one two")] {
        let more = if kind == "TextArea" { "\\nthree four\\nfive" } else { "" };
        let (mut ui, _, (x, y)) = field(kind, &format!("one two{more}"), "width: 300");
        press(&mut ui, (x + 40.0, y));
        press(&mut ui, (x + 40.0, y));
        ui.pointer_down(x + 40.0, y);
        assert_eq!(copied(&mut ui), all, "{kind}");
        if kind == "TextArea" {
            ui.pointer_move(x + 10.0, y + 20.0);
            assert_eq!(copied(&mut ui), "one two\nthree four", "on by paragraphs");
        }
    }
}

#[test]
fn shift_and_the_keys_change_a_selection() {
    let (mut ui, n, (x, y)) = field("Text", "one two\\nthree four", "");
    // Nothing is selected: the keys are not for the text.
    press(&mut ui, (x, y));
    ui.key(Key::SelectRight);
    assert_eq!(copied(&mut ui), "");
    drag(&mut ui, (x, y), (x + 24.0, y));
    let mut after = |k: Key| {
        ui.key(k);
        copied(&mut ui)
    };
    assert_eq!(after(Key::SelectRight), "one ");
    assert_eq!(after(Key::SelectLeft), "one");
    assert_eq!(after(Key::SelectWordRight), "one ");
    assert_eq!(after(Key::SelectEnd), "one two");
    assert_eq!(after(Key::SelectDown), "one two\nthree fo");
    assert_eq!(after(Key::SelectWordLeft), "one two\nthree ");
    assert_eq!(after(Key::SelectHome), "one two\n");
    assert_eq!(after(Key::SelectUp), "");
    assert_eq!(after(Key::SelectRight), "o", "from nothing it goes on");
    assert_eq!(after(Key::SelectDocEnd), "one two\nthree four");
    // A key without Shift changes nothing.
    assert_eq!(after(Key::Left), "one two\nthree four");
    // Not with the text of a field that has the focus.
    let f = n.clone();
    ui.focus_on(&f);
    ui.key(Key::SelectLeft);
    assert_eq!(copied(&mut ui), "");
}

#[test]
fn keys_move_by_words_and_lines_in_fields() {
    let (mut ui, n, (x, y)) = field("TextArea", "aaa bbb ccc ddd\\nend", "width: 80; height: 200");
    press(&mut ui, (x, y));
    let mut after = |k: Key| {
        ui.key(k);
        n.state.borrow().caret
    };
    // It is wrapped after "bbb".
    assert_eq!(after(Key::WordRight), 4);
    assert_eq!(after(Key::End), 7, "before the space");
    assert_eq!(after(Key::End), 7);
    assert_eq!(after(Key::Down), 15);
    assert_eq!(after(Key::Home), 8);
    assert_eq!(after(Key::DocEnd), 19);
    assert_eq!(after(Key::Home), 16);
    assert_eq!(after(Key::WordLeft), 12);
    assert_eq!(after(Key::SelectDocHome), 0);
    assert_eq!(copied(&mut ui), "aaa bbb ccc ");
}

/// The clock goes on by `ms`, as it does for a still mouse. False if nothing asks to be called again.
fn wait(ui: &mut Ui, now: &mut u64, ms: u64) -> bool {
    let end = *now + ms;
    while *now < end {
        *now += 12;
        freeze_clock(*now);
        if ui.pump_drag().is_none() {
            return false;
        }
    }
    ui.snapshot(1.0);
    true
}

#[test]
fn a_still_mouse_scrolls_the_text() {
    let lines = (0..60).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\\n");
    for kind in ["TextArea", "CodeEditor"] {
        let speed = |far: f32| {
            let mut now = 0;
            freeze_clock(now);
            let (mut ui, n) =
                open(&format!("{PLAIN}\n  {kind} {{ id: t; text: \"{lines}\"; width: 300; height: 100 }}"));
            ui.pointer_down(80.0, 10.0);
            assert!(ui.pump_drag().is_none(), "{kind}: nothing to do inside");
            ui.pointer_move(80.0, 100.0 + far);
            let taken = |ui: &mut Ui| copied(ui).lines().count();
            assert!(taken(&mut ui) < 8, "{kind}: only what is seen");
            assert!(wait(&mut ui, &mut now, 480));
            let some = taken(&mut ui);
            assert!(wait(&mut ui, &mut now, 480));
            assert!(taken(&mut ui) > some, "{kind}: it goes on");
            let got = taken(&mut ui);
            ui.pointer_up(80.0, 100.0 + far);
            assert!(ui.pump_drag().is_none(), "{kind}: until the release");
            // To the end, and then there is nothing to do.
            ui.pointer_down(80.0, 50.0);
            ui.pointer_move(250.0, 290.0);
            while wait(&mut ui, &mut now, 480) {
                assert!(now < 60_000);
            }
            assert!(copied(&mut ui).ends_with("line 59"), "{kind}");
            // And back.
            ui.pointer_move(0.0, -200.0);
            while wait(&mut ui, &mut now, 480) {
                assert!(now < 120_000);
            }
            assert!(copied(&mut ui).starts_with("line 0"), "{kind}");
            drop(n);
            got
        };
        let (near, far) = (speed(10.0), speed(80.0));
        assert!(far > near * 2, "{kind}: {near} and {far} lines");
    }
}

#[test]
fn a_field_scrolls_sideways() {
    let mut now = 0;
    freeze_clock(now);
    let words = "one two three four five six seven eight nine ten";
    let (mut ui, _, (x, y)) = field("TextInput", words, "width: 120");
    ui.pointer_down(x, y);
    ui.pointer_move(x + 150.0, y);
    let seen = copied(&mut ui);
    assert!(seen.len() < 20, "{seen:?}");
    assert!(wait(&mut ui, &mut now, 240));
    assert!(copied(&mut ui).len() > seen.len());
    while wait(&mut ui, &mut now, 480) {
        assert!(now < 60_000);
    }
    assert_eq!(copied(&mut ui), words);
    ui.pointer_up(x + 150.0, y);
}

#[test]
fn a_list_scrolls_under_a_selection() {
    let lines = (0..60).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\\n");
    let mut now = 0;
    freeze_clock(now);
    for text in ["Text { selectable: true;", "TextArea { height: 1200;"] {
        let (mut ui, n) = open(&format!(
            "{PLAIN}\n  ScrollView {{ id: list; width: 300; height: 100; {text} id: t; text: \"{lines}\" }}\n \
             Text {{ text: \"after\" }} Rectangle {{ height: 900 }} }}"
        ));
        let list = ui.root.find("list").unwrap();
        ui.pointer_down(20.0, 10.0);
        ui.pointer_move(200.0, 160.0);
        assert!(copied(&mut ui).lines().count() < 8);
        assert!(wait(&mut ui, &mut now, 480));
        assert!(list.real("scrollY") > 100.0);
        assert!(copied(&mut ui).lines().count() > 8);
        while wait(&mut ui, &mut now, 480) {
            assert!(now < 60_000);
        }
        assert!(copied(&mut ui).ends_with("line 59"));
        let (r, view) = (n.geom.get(), list.geom.get());
        assert!((r.y + r.h - view.y - view.h).abs() < 20.0, "not past the end of the text");
        ui.pointer_up(200.0, 160.0);
    }
}

#[test]
fn a_long_text_of_an_area_is_in_reach() {
    let lines = (0..20).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\\n");
    let (mut ui, n, (x, y)) = field("TextArea", &lines, "width: 200; height: 100");
    let top = |n: &NodeRc| n.state.borrow().text_top;
    press(&mut ui, (x, y));
    assert!(ui.wheel(x, y, 60.0));
    ui.snapshot(1.0);
    assert_eq!(top(&n), 60.0, "the caret does not hold it");
    ui.key(Key::Right);
    ui.snapshot(1.0);
    assert_eq!(top(&n), 0.0, "a key brings the caret back");
    ui.key(Key::DocEnd);
    let r = n.geom.get();
    let caret = ui.caret().unwrap();
    assert!(caret.y > r.y && caret.y + caret.h < r.y + r.h);
    n.set("text", "short");
    ui.snapshot(1.0);
    assert_eq!(top(&n), 0.0);
    assert!(!ui.wheel(x, y, 60.0));
}

#[test]
fn shift_and_a_press_in_an_editor() {
    let (mut ui, n) = open("  CodeEditor { id: t; text: \"one\\ntwo\"; width: 300; height: 100 }");
    let row = |i: f32| n.geom.get().y + i * 21.0 + 10.0;
    press(&mut ui, (66.0, row(0.0)));
    shift_press(&mut ui, (250.0, row(1.0)));
    assert_eq!(code::selected(&n), "one\ntwo");
}
