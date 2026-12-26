//! TextInput and TextArea: history, moving by whole signs.

use weft_runtime::{Key, NodeRc, Ui, clipboard};

fn open(kind: &str, text: &str, more: &str) -> (Ui, NodeRc) {
    let src = format!(
        "Window {{\n  width: 400; height: 200\n  property string log: \"\"\n  property string name: \"{text}\"\n  \
         {kind} {{ id: f; text: name; {more} }}\n  Text {{ id: copy; text: f.text }}\n}}"
    );
    let root = weft_interp::load("test.weft", &src).unwrap_or_else(|e| panic!("{e}"));
    let mut ui = Ui::new(root);
    ui.update();
    let n = ui.root.find("f").unwrap();
    ui.focus_on(&n);
    ui.key(Key::End);
    (ui, n)
}

fn keys(ui: &mut Ui, keys: &[Key]) {
    for k in keys {
        ui.key(k.clone());
    }
    ui.snapshot(1.0);
}

fn write(ui: &mut Ui, s: &str) {
    for c in s.chars() {
        match c {
            ' ' => ui.key(Key::Space),
            '\n' => ui.key(Key::Enter),
            c => ui.text_input(&c.to_string()),
        }
    }
}

fn selection(n: &NodeRc) -> (usize, Option<usize>) {
    let st = n.state.borrow();
    (st.caret, st.sel_anchor)
}

#[test]
fn a_word_is_one_step() {
    for kind in ["TextInput", "TextArea"] {
        let (mut ui, n) = open(kind, "", "onEdited(text): log = log + text + \";\"");
        assert!(n.state.borrow().history.is_none(), "nothing is kept before the first change");
        write(&mut ui, "раз два");
        ui.root.set("log", "");
        keys(&mut ui, &[Key::Undo]);
        assert_eq!(n.text("text"), "раз ");
        assert_eq!(ui.root.find("copy").unwrap().text("text"), "раз ", "bindings follow");
        keys(&mut ui, &[Key::Undo, Key::Undo, Key::Undo]);
        assert_eq!(n.text("text"), "");
        keys(&mut ui, &[Key::Redo, Key::Redo]);
        assert_eq!(ui.root.text("log"), "раз ;раз;;раз;раз ;", "an empty history emits nothing");
        assert_eq!(selection(&n).0, "раз ".len());
        write(&mut ui, "я");
        keys(&mut ui, &[Key::Redo]);
        assert_eq!(n.text("text"), "раз я", "a change drops what was undone");
        // A move of the caret ends the word.
        keys(&mut ui, &[Key::Left, Key::Right]);
        write(&mut ui, "д");
        keys(&mut ui, &[Key::Undo]);
        assert_eq!(n.text("text"), "раз я");
        // So does the mouse, even at the same place.
        write(&mut ui, "б");
        let r = n.geom.get();
        ui.pointer_down(r.x + r.w - 12.0, r.y + 14.0);
        ui.pointer_up(r.x + r.w - 12.0, r.y + 14.0);
        write(&mut ui, "в");
        keys(&mut ui, &[Key::Undo]);
        assert_eq!(n.text("text"), "раз яб");
    }
}

#[test]
fn paste_cut_and_deletion_are_steps() {
    let (mut ui, n) = open("TextArea", "один", "");
    keys(&mut ui, &[Key::SelectLeft, Key::SelectLeft, Key::Cut]);
    assert_eq!((n.text("text").as_str(), clipboard::get().as_str()), ("од", "ин"));
    clipboard::set("x\ny");
    keys(&mut ui, &[Key::Paste, Key::Enter, Key::Backspace, Key::DocHome, Key::Delete]);
    assert_eq!(n.text("text"), "дx\ny");
    for want in ["одx\ny", "одx\ny\n", "одx\ny", "од", "один"] {
        keys(&mut ui, &[Key::Undo]);
        assert_eq!(n.text("text"), want);
    }
    assert_eq!(selection(&n), (4, Some(8)), "the selection comes back");
    // Typing over it is one step, and so is Enter.
    write(&mut ui, "на");
    assert_eq!(n.text("text"), "одна");
    keys(&mut ui, &[Key::Undo]);
    assert_eq!((n.text("text").as_str(), selection(&n)), ("один", (4, Some(8))));
    keys(&mut ui, &[Key::Enter]);
    assert_eq!(n.text("text"), "од\n");
    keys(&mut ui, &[Key::Undo, Key::Redo, Key::Undo]);
    assert_eq!(n.text("text"), "один");
}

#[test]
fn text_of_the_program_ends_the_history() {
    let (mut ui, n) = open("TextInput", "", "");
    write(&mut ui, "abc d");
    keys(&mut ui, &[Key::Undo]);
    // The caret and every step would now fall inside a letter.
    n.set("text", "€€");
    keys(&mut ui, &[Key::Undo, Key::Redo]);
    assert_eq!(n.text("text"), "€€");
    write(&mut ui, "z");
    assert_eq!(n.text("text"), "€z€");
    keys(&mut ui, &[Key::Undo, Key::Undo]);
    assert_eq!(n.text("text"), "€€");
    n.set("text", "");
    keys(&mut ui, &[Key::Redo, Key::Backspace, Key::Delete, Key::Undo]);
    assert_eq!(n.text("text"), "");

    // A handler that puts its own text in place of the typed one.
    let (mut ui, n) = open("TextInput", "", "onEdited(text): f.text = \"€\"");
    write(&mut ui, "ab");
    keys(&mut ui, &[Key::Undo, Key::Undo, Key::Redo]);
    assert_eq!(n.text("text"), "€");
}

#[test]
fn accepted_text_of_an_input_method_is_a_step() {
    let (mut ui, n) = open("TextInput", "ab", "");
    keys(&mut ui, &[Key::SelectLeft]);
    ui.compose("ni", None);
    ui.compose("nihao", None);
    ui.compose("", None);
    ui.text_input("你好");
    assert_eq!(n.text("text"), "a你好");
    keys(&mut ui, &[Key::Undo]);
    assert_eq!((n.text("text").as_str(), selection(&n)), ("ab", (1, Some(2))));
    keys(&mut ui, &[Key::Redo]);
    assert_eq!(n.text("text"), "a你好");
}

#[test]
fn whole_signs() {
    let family = "👨‍👩‍👧";
    let accent = "e\u{301}";
    for kind in ["TextInput", "TextArea"] {
        let text = format!("a{family}{accent}");
        let (mut ui, n) = open(kind, &text, "");
        keys(&mut ui, &[Key::Left]);
        assert_eq!(selection(&n).0, 1 + family.len());
        keys(&mut ui, &[Key::Left]);
        assert_eq!(selection(&n).0, 1);
        keys(&mut ui, &[Key::SelectRight]);
        assert_eq!(selection(&n), (1 + family.len(), Some(1)));
        keys(&mut ui, &[Key::Right, Key::Delete]);
        assert_eq!(n.text("text"), format!("a{family}"));
        keys(&mut ui, &[Key::Backspace]);
        assert_eq!(n.text("text"), "a");
        keys(&mut ui, &[Key::Undo, Key::Undo]);
        assert_eq!(n.text("text"), text);
    }
}

#[test]
fn old_steps_are_forgotten() {
    let (mut ui, n) = open("TextArea", "", "");
    clipboard::set(&"a".repeat(100_000));
    keys(&mut ui, &[Key::Paste, Key::Paste, Key::Paste, Key::Undo, Key::Undo, Key::Undo]);
    assert_eq!(n.text("text").len(), 100_000, "two steps fit");
    clipboard::set(&"a".repeat(1_000_000));
    keys(&mut ui, &[Key::Paste, Key::Undo]);
    assert_eq!(n.text("text").len(), 100_000, "the last one always does");
}

#[test]
fn a_button_takes_no_letters() {
    let (mut ui, n) = open("Button", "ok", "");
    write(&mut ui, "a");
    keys(&mut ui, &[Key::Undo]);
    assert_eq!(n.text("text"), "ok");
}
