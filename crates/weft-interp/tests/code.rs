//! CodeEditor: typing, moving, history, mouse, marks.

use weft_runtime::{Key, NodeRc, Ui, Value, code};

const HEAD: &str = r#"Window {
  width: 400; height: 210
  property string log: ""
  onShortcut(key): log = log + key + ";"
  CodeEditor {
    id: c; grow: 1
"#;

fn open(text: &str, more: &str) -> (Ui, NodeRc) {
    let src = format!("{HEAD}    text: {text:?}\n{more}\n  }}\n}}");
    let root = weft_interp::load("test.weft", &src).unwrap_or_else(|e| panic!("{e}"));
    let mut ui = Ui::new(root);
    ui.update();
    let n = ui.root.find("c").unwrap();
    ui.focus_on(&n);
    (ui, n)
}

fn keys(ui: &mut Ui, keys: &[Key]) {
    for k in keys {
        ui.key(k.clone());
    }
    ui.update();
}

fn place(n: &NodeRc) -> (i64, i64) {
    (n.get("line").as_int(), n.get("column").as_int())
}

fn frame(ui: &mut Ui) -> Vec<u8> {
    ui.update();
    ui.snapshot(1.0).data().to_vec()
}

#[test]
fn typing_enter_and_history() {
    let (mut ui, n) = open("\tа = 1;", "onEdited(text): log = log + \"e\"");
    keys(&mut ui, &[Key::End, Key::Enter]);
    assert_eq!(n.text("text"), "\tа = 1;\n\t", "the new line keeps the indent");
    for c in ["б", "в", "г"] {
        ui.text_input(c);
    }
    assert_eq!(n.text("text"), "\tа = 1;\n\tбвг");
    assert_eq!(place(&n), (2, 5));
    assert_eq!(ui.root.text("log"), "eeee");
    keys(&mut ui, &[Key::Undo]);
    assert_eq!(n.text("text"), "\tа = 1;\n\t", "a word is one step");
    keys(&mut ui, &[Key::Undo]);
    assert_eq!(n.text("text"), "\tа = 1;");
    assert_eq!(place(&n), (1, 8));
    keys(&mut ui, &[Key::Redo, Key::Redo]);
    assert_eq!(n.text("text"), "\tа = 1;\n\tбвг");
    ui.text_input("д");
    keys(&mut ui, &[Key::Redo]);
    assert_eq!(n.text("text"), "\tа = 1;\n\tбвгд");
}

#[test]
fn moving_by_words_lines_and_pages() {
    let (mut ui, n) = open("Если Сумма > 10 Тогда\nа\nдлинная строка", "");
    keys(&mut ui, &[Key::WordRight]);
    assert_eq!(place(&n), (1, 6));
    keys(&mut ui, &[Key::WordRight, Key::WordRight]);
    assert_eq!(place(&n), (1, 14));
    keys(&mut ui, &[Key::Down]);
    assert_eq!(place(&n), (2, 2));
    keys(&mut ui, &[Key::Down]);
    assert_eq!(place(&n), (3, 14), "a short line does not lose the column");
    keys(&mut ui, &[Key::WordLeft]);
    assert_eq!(place(&n), (3, 9));
    keys(&mut ui, &[Key::DocHome, Key::Left, Key::Up, Key::Backspace]);
    assert_eq!(place(&n), (1, 1));
    keys(&mut ui, &[Key::DocEnd, Key::Right, Key::Down, Key::Delete]);
    assert_eq!(place(&n), (3, 15));
    assert_eq!(n.text("text"), "Если Сумма > 10 Тогда\nа\nдлинная строка");
    keys(&mut ui, &[Key::PageUp]);
    assert_eq!(place(&n).0, 1);
}

#[test]
fn selection_and_clipboard() {
    let (mut ui, n) = open("раз\nдва\nтри", "");
    keys(&mut ui, &[Key::Right, Key::SelectDown]);
    assert_eq!(code::selected(&n), "аз\nд");
    keys(&mut ui, &[Key::Cut]);
    assert_eq!(n.text("text"), "рва\nтри");
    keys(&mut ui, &[Key::DocEnd, Key::Paste]);
    assert_eq!(n.text("text"), "рва\nтриаз\nд");
    keys(&mut ui, &[Key::Undo, Key::DocHome, Key::Cut]);
    assert_eq!(n.text("text"), "три", "without a selection the whole line goes");
    keys(&mut ui, &[Key::SelectAll]);
    ui.text_input("я");
    assert_eq!(n.text("text"), "я");
    keys(&mut ui, &[Key::Undo]);
    assert_eq!(n.text("text"), "три");
}

#[test]
fn indent_and_comment_blocks() {
    let (mut ui, n) = open("а\n\n\tб\nв", "");
    keys(&mut ui, &[Key::SelectDown, Key::SelectDown, Key::SelectDown, Key::Tab]);
    assert_eq!(n.text("text"), "\tа\n\n\t\tб\nв", "the last line is not touched");
    keys(&mut ui, &[Key::BackTab]);
    assert_eq!(n.text("text"), "а\n\n\tб\nв");
    keys(&mut ui, &[Key::ToggleComment]);
    assert_eq!(n.text("text"), "// а\n\n\t// б\nв");
    keys(&mut ui, &[Key::ToggleComment]);
    assert_eq!(n.text("text"), "а\n\n\tб\nв");
    keys(&mut ui, &[Key::DocEnd, Key::ToggleComment]);
    assert_eq!(n.text("text"), "а\n\n\tб\n// в");
    assert_eq!(place(&n), (4, 5));
    let (mut ui, n) = open("  а\n     б", "");
    keys(&mut ui, &[Key::BackTab, Key::Down, Key::BackTab]);
    assert_eq!(n.text("text"), "а\n б");
}

#[test]
fn mouse_selects_and_gutter_reports() {
    let (mut ui, n) = open("\tпервое второе\nтри", "onGutterClicked(line): log = log + line");
    // 14 px letters are 8.4 wide, lines are 21 high, the text begins at 24 + 5 * 8.4 = 66
    ui.pointer_down(66.0 + 8.4 * 6.0, 10.0);
    ui.pointer_up(66.0 + 8.4 * 6.0, 10.0);
    assert_eq!(place(&n), (1, 4), "a tab is four columns wide");
    ui.pointer_down(66.0 + 8.4 * 6.0, 10.0);
    ui.pointer_up(66.0 + 8.4 * 6.0, 10.0);
    assert_eq!(code::selected(&n), "первое", "two clicks take the word");
    ui.pointer_down(66.0, 31.0);
    ui.pointer_move(66.0 + 8.4 * 2.0, 31.0);
    ui.pointer_up(66.0 + 8.4 * 2.0, 31.0);
    assert_eq!(code::selected(&n), "тр");
    ui.pointer_down(10.0, 31.0);
    ui.pointer_up(10.0, 31.0);
    assert_eq!(ui.root.text("log"), "2");
    assert_eq!(code::selected(&n), "тр", "the gutter does not move the caret");
}

#[test]
fn long_file_shows_the_line_asked_for() {
    let text: String = (1..=20_000).map(|i| format!("строка {i}\n")).collect();
    let (mut ui, n) = open("", "");
    n.set("text", Value::str(&text));
    let top = frame(&mut ui);
    n.set("line", Value::Int(15_000));
    let far = frame(&mut ui);
    assert_ne!(top, far);
    let r = code::caret_rect(&n);
    assert!(r.y >= 0.0 && r.y + r.h <= 210.0, "{r:?}");
    assert!(ui.wheel(100.0, 100.0, -300.0));
    assert!(code::caret_rect(&n).y > 210.0, "the wheel does not bring the caret");
    ui.text_input("x");
    frame(&mut ui);
    assert!(
        code::caret_rect(&n).y < 210.0,
        "typing does: {:?} {:?} {}",
        code::caret_rect(&n),
        place(&n),
        n.text("text").len()
    );
    assert!(n.text("text").contains("\nxстрока 15000\n"));
}

#[test]
fn colours_run_over_lines() {
    // text between quotes, over the ends of lines
    code::set_highlighter("quotes", |line, state, spans| {
        let (mut on, mut from) = (state == 1, 0);
        for (i, _) in line.match_indices('"') {
            if on {
                spans.push((from, i + 1, 0));
            }
            (on, from) = (!on, i);
        }
        if on {
            spans.push((from, line.len(), 0));
        }
        on as u32
    });
    let more = "language: \"quotes\"; colors: [\"#ff0000\"]";
    let red = |d: &[u8], line: usize| {
        d[400 * 4 * 21 * line..400 * 4 * 21 * (line + 1)].chunks(4).any(|p| p[0] > 200 && p[1] < 60 && p[2] < 60)
    };
    let (mut ui, n) = open("а\nб \"в\nг\nд\" е", more);
    let d = frame(&mut ui);
    assert_eq!([0, 1, 2, 3].map(|l| red(&d, l)), [false, true, true, true]);
    // closing the quote on the second line changes the lines below
    n.set("line", Value::Int(2));
    keys(&mut ui, &[Key::End]);
    ui.text_input("\"");
    let d = frame(&mut ui);
    assert_eq!([0, 1, 2].map(|l| red(&d, l)), [false, true, false]);
}

#[test]
fn points_marks_and_debugger_line_are_seen() {
    let (mut ui, _) = open("а\nб\nв", "");
    let plain = frame(&mut ui);
    for more in ["breakpoints: [\"2\"]", "marks: [\"2:1:2:error\"]", "currentLine: 2"] {
        let (mut ui, _) = open("а\nб\nв", more);
        assert_ne!(plain, frame(&mut ui), "{more}");
    }
}

#[test]
fn read_only_popup_and_shortcuts() {
    let (mut ui, n) = open("абв", "readOnly: true");
    ui.text_input("x");
    keys(&mut ui, &[Key::Delete, Key::Enter, Key::SelectAll, Key::Copy, Key::Cut, Key::Paste, Key::ToggleComment]);
    assert_eq!(n.text("text"), "абв");
    let (mut ui, n) = open("Сооб", "popup: true; onPopupKey(key): log = log + key");
    keys(&mut ui, &[Key::Down, Key::Enter, Key::End]);
    assert_eq!(ui.root.text("log"), "DownEnter");
    code::complete(&n, 4, "Сообщить(");
    assert_eq!(n.text("text"), "Сообщить(");
    assert_eq!(place(&n), (1, 10));
    ui.shortcut("Ctrl+S");
    assert_eq!(ui.root.text("log"), "DownEnterCtrl+S;");
}

#[test]
fn escape_then_tab_leaves_the_editor() {
    let (mut ui, n) = open("а", "");
    keys(&mut ui, &[Key::Tab]);
    assert_eq!(n.text("text"), "\tа");
    keys(&mut ui, &[Key::Escape]);
    assert!(!n.get("focused").as_bool());
}

#[test]
fn documents_change_places_with_their_history() {
    let (mut ui, n) = open("раз", "onEdited(text): log = log + \"e\"");
    keys(&mut ui, &[Key::End]);
    ui.text_input("!");
    let first = code::swap(&n, code::Document::new("два\nтри"));
    assert_eq!((first.text(), first.place()), ("раз!", (1, 5)));
    assert_eq!((n.text("text").as_str(), place(&n)), ("два\nтри", (1, 1)));
    keys(&mut ui, &[Key::Undo]);
    assert_eq!(n.text("text"), "два\nтри", "the history is of its own document");
    code::swap(&n, first);
    keys(&mut ui, &[Key::Undo]);
    assert_eq!(n.text("text"), "раз");
    assert_eq!(ui.root.text("log"), "ee", "showing a document is not an edit");
}

#[test]
fn a_long_line_scrolls_aside_and_back() {
    let (mut ui, n) = open(&"а".repeat(200), "");
    keys(&mut ui, &[Key::End]);
    frame(&mut ui);
    let x = code::caret_rect(&n).x;
    assert!(x > 300.0 && x < 400.0, "{x}");
    keys(&mut ui, &[Key::Home, Key::Right]);
    frame(&mut ui);
    assert!((code::caret_rect(&n).x - 66.0 - 8.4).abs() < 0.1, "the first letters are seen");
}

#[test]
fn caret_stands_after_wide_letters() {
    let (mut ui, n) = open("", "");
    n.set("text", Value::str("ab中文🙂x\n1234567890\ne\u{301}👨\u{200d}👩\u{200d}👧y"));
    ui.update();
    let mut stops = vec![];
    for _ in 0..7 {
        stops.push(ui.caret().unwrap().x);
        keys(&mut ui, &[Key::Right]);
    }
    let cell = stops[1] - stops[0];
    let cols: Vec<i32> = stops.iter().map(|x| ((x - stops[0]) / cell).round() as i32).collect();
    assert_eq!(cols, [0, 1, 2, 4, 6, 8, 9]);
    // From the column before the emoji straight down.
    keys(&mut ui, &[Key::DocHome, Key::Right, Key::Right, Key::Right, Key::Right, Key::Down]);
    assert_eq!(place(&n), (2, 7));
    // A letter with its accent and a joined emoji are one step and go away as one.
    keys(&mut ui, &[Key::Down, Key::Home, Key::Right, Key::Right, Key::Backspace]);
    assert!(n.text("text").ends_with("\ne\u{301}y"));
}
