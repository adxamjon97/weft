use weft_syntax::fmt::format;

#[test]
fn one_member_per_line_two_spaces() {
    let src = "Window {\n\ttitle: \"Hi\"; width: 320\n    Row { spacing: 8; Button { text: \"-\"; onClicked: count -= 1 } }\n    Badge {}\n}\n";
    let want = "Window {\n  title: \"Hi\"\n  width: 320\n  Row {\n    spacing: 8\n    Button {\n      text: \"-\"\n      onClicked: count -= 1\n    }\n  }\n  Badge {}\n}\n";
    assert_eq!(format(src), want);
}

#[test]
fn keeps_comments_strings_blank_lines_and_else() {
    let src = "// top\nWindow {\n\n    property int n: 0   // count\n\n\n\n    Text { text: \"a; {n} } b\" }\n    if n > 1 { Text {} }\n    else { Text { text: \"x\" } }\n    Shader {\n        source: \"\"\"\n  fn shade() { a; b }\n\"\"\"\n    }\n\n}\n";
    let out = format(src);
    let want = "// top\nWindow {\n  property int n: 0   // count\n\n  Text {\n    text: \"a; {n} } b\"\n  }\n  if n > 1 {\n    Text {}\n  } else {\n    Text {\n      text: \"x\"\n    }\n  }\n  Shader {\n    source: \"\"\"\n  fn shade() { a; b }\n\"\"\"\n  }\n}\n";
    assert_eq!(out, want);
    assert_eq!(format(&out), out, "idempotent");
}

#[test]
fn import_lines_stay_as_written() {
    let src = "import { Header, Footer as Bottom } from \"ui/layout.weft\"\nimport \"a.weft\"\nWindow {}\n";
    assert_eq!(format(src), src);
}

#[test]
fn one_element_in_a_loop_needs_one_brace() {
    let src = "Window {\n  for t, i in tasks {\n    Row {\n      Text { text: t }\n\n      if i > 0 {\n        // above\n        Text { text: \"x\" }\n      }\n    }\n  }\n  if ok { Badge {} }\n}\n";
    let want = "Window {\n  for t, i in tasks: Row {\n    Text {\n      text: t\n    }\n\n    if i > 0 {\n      // above\n      Text {\n        text: \"x\"\n      }\n    }\n  }\n  if ok: Badge {}\n}\n";
    assert_eq!(format(src), want);
    assert_eq!(format(want), want, "idempotent");
}

#[test]
fn loops_that_keep_their_braces() {
    for body in [
        "    Text {}\n    Text {}\n",                               // two elements
        "    Text {}\n    // below\n",                              // a comment after it
        "    if b {\n      Text {}\n      Text {}\n    }\n",        // not an element
        "    Debug {\n      Text {}\n    }\n",                      // not an element either
        "    Shader {\n      source: \"\"\"\n  a\n\"\"\"\n    }\n", // text with its own indents
    ] {
        let src = format!("Window {{\n  for a in 3 {{\n{body}  }}\n}}\n");
        assert_eq!(format(&src), src);
    }
    let handler = "Window {\n  onReady: {\n    if a {\n      b = 1\n    }\n  }\n}\n";
    assert_eq!(format(handler), handler);
}

#[test]
fn one_brace_with_block_words() {
    let src = "Oyna Boşlaş\n  har a in 3 Boşlaş\n    Matn Boşlaş\n      matn: a\n    Tugaş\n  Tugaş\nTugaş\n";
    let out = format(src);
    assert!(out.contains("3: Matn Boşlaş\n    matn: a\n  Tugaş\nTugaş"), "{out}");
    weft_syntax::parse(&out).unwrap();
}

#[test]
fn line_ends_of_windows_stay() {
    let src = "Window {\r\n  // note\r\n  title: \"a\"\r\n}\r\n";
    assert_eq!(format(src), src);
    assert_eq!(format("Window { width: 1 }\r\n"), "Window {\r\n  width: 1\r\n}\r\n");
}

#[test]
fn text_without_end_is_no_harm() {
    // Spaces for each of these braces would take gigabytes.
    assert!(format(&"{".repeat(30_000)).len() < 20_000_000);
    assert!(format(&"\"{".repeat(100_000)).len() < 300_000);
    assert_eq!(format("Row {\n a: 1 \r\r }\n"), "Row {\n  a: 1\n}\n");
    assert_eq!(format(&("a".to_string() + &"\r".repeat(100_000) + "\n")), "a\r\n");
}

#[test]
fn raw_text_is_the_same_with_every_line_end() {
    let unix = "Text {\n  text: \"\"\"\n a\n  b\"\"\"\n}\n";
    let windows = unix.replace('\n', "\r\n");
    let text = |s: &str| format!("{:?}", weft_syntax::parse(s).unwrap()).contains(r#""\n a\n  b""#);
    assert!(text(unix) && text(&windows));
    assert_eq!(format(&windows), windows);
    let odd = "Text {\n  text: \"\"\"\r\r\n\"\"\"\n}\n";
    assert_eq!(format(&format(odd)), format(odd));
}

#[test]
fn braces_that_end_no_block() {
    let preview = "@preview \"a}\" { title: \"b\" }\nRow {}\n";
    assert_eq!(format(preview), preview);
    let arms = "Text {\n  text: switch(age) {\n    65: {\n      a: 1\n    }\n    else: \"b\"\n  }\n}\n";
    assert_eq!(format(arms), arms);
    let mixed = format("Row { if a { Text { x: 1 } Конец else { Text {} } }\n");
    assert_eq!(format(&mixed), mixed);
    let value = "Text {\n  width: ({\n    a: 1\n  } / 2)\n}\n";
    assert_eq!(format("Text { width: ({a: 1} / 2) }\n"), value);
    assert_eq!(format(value), value);
}
