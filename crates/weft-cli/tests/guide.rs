//! The guide says what is true: its Weft code compiles, its links lead somewhere, and the Russian and
//! Uzbek pages have the same code and the same parts as the English ones.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const LANGS: [&str; 3] = ["en", "ru", "uz"];

/// Plans for the next versions: this code is not in the language yet.
const PLANNED: [&str; 2] = ["09-roadmap.md", "controller Users"];

/// What the fragments take for granted; the reader sees it in the text or in an example before.
const STATE: &str = r##"
  property bool ok
  property int people: 2
  property int count
  property real bill: 40
  property real percent: 10
  property real speed: 1
  property string chosen
  property string description
  property string kind
  property string token
  property list<string> names
  property list<string> items
  property list<Todo> todos
"##;

const FILES: [(&str, &str); 7] = [
    ("app/components/card/card.weft", "component Card: Rectangle {\n  property string title\n}\n"),
    (
        "app/components/stat_card/stat_card.weft",
        "component StatCard: Column {\n  property string label\n  property string value\n  property string change\n}\n",
    ),
    ("app/widgets/header.weft", "component Header: Row {\n  property string title\n}\n"),
    ("app/widgets/layout.weft", "component Toolbar: Row {}\ncomponent Sidebar: Row {}\ncomponent Footer: Row {}\n"),
    ("shared/buttons.weft", "component RoundButton: Button {}\n"),
    (
        "app/components/amount_row.weft",
        "component AmountRow: Row {\n  property string label\n  property real value\n  property real max\n}\n",
    ),
    ("app/shaders/plasma.wgsl", "fn shade(in: ShadeIn) -> vec4<f32> { return vec4<f32>(1.0); }\n"),
];

fn guide() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/guide")
}

/// (file name, text) of every page.
fn pages(lang: &str) -> Vec<(String, String)> {
    let mut v: Vec<_> = std::fs::read_dir(guide().join(lang))
        .unwrap()
        .flatten()
        .map(|e| (e.file_name().to_string_lossy().into_owned(), std::fs::read_to_string(e.path()).unwrap()))
        .collect();
    v.sort();
    v
}

struct Block {
    line: usize,
    lang: String,
    code: String,
}

/// The fenced blocks of a page and the text around them.
fn split(page: &str) -> (Vec<Block>, Vec<&str>) {
    let (mut blocks, mut text) = (Vec::new(), Vec::new());
    let mut open: Option<Block> = None;
    for (n, l) in page.lines().enumerate() {
        match (l.strip_prefix("```"), &mut open) {
            (Some(_), Some(_)) => blocks.extend(open.take()),
            (Some(lang), None) => open = Some(Block { line: n + 1, lang: lang.trim().into(), code: String::new() }),
            (None, Some(b)) => b.code = format!("{}{l}\n", b.code),
            (None, None) => text.push(l),
        }
    }
    assert!(open.is_none(), "a code block is not closed");
    (blocks, text)
}

/// Whole files as they are, a fragment inside a window or an element.
fn candidates(code: &str) -> [String; 4] {
    let todo = "model Todo { string title; bool done }\n";
    let (parts, rest) = match code.find("\n}\n\n") {
        Some(end) if code.starts_with("component ") => code.split_at(end + 3),
        _ => ("", code),
    };
    [
        code.to_string(),
        format!("{todo}{parts}Window {{{STATE}{rest}\n}}\n"),
        format!("{todo}Window {{{STATE}Rectangle {{\n{code}\n}}\n}}\n"),
        format!("{todo}Window {{{STATE}Row {{\nproperty string label\n{code}\n}}\n}}\n"),
    ]
}

#[test]
fn code_compiles() {
    let dir = std::env::temp_dir().join(format!("weft-guide-{}", std::process::id()));
    for (name, text) in FILES {
        let file = dir.join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    let mut wrong = String::new();
    for lang in LANGS {
        let readme = if lang == "en" { "README.md".into() } else { format!("README.{lang}.md") };
        let first = std::fs::read_to_string(guide().join("../..").join(&readme)).unwrap();
        for (name, text) in pages(lang).into_iter().chain([(readme, first)]) {
            for b in split(&text).0 {
                if b.lang != "weft" || PLANNED.iter().any(|p| name == *p || b.code.starts_with(p)) {
                    continue;
                }
                // `preview` goes to the end of a component file.
                let code = match b.code.contains("\npreview StatCard") {
                    true => format!("{}{}", FILES[1].1, b.code),
                    false => b.code,
                };
                // A block with components of its own does not need ours.
                let place = if code.contains("component ") { "alone.weft" } else { "app/main.weft" };
                let main = dir.join(place);
                let errors: Vec<String> = candidates(&code)
                    .iter()
                    .map_while(|c| weft_compiler::check(&main, Some(c), None).err().map(|e| e.rendered))
                    .collect();
                if errors.len() == 4 {
                    wrong += &format!("{lang}/{name}:{}\n{}\n{}\n\n", b.line, errors[0], errors[1]);
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(wrong.is_empty(), "\n{wrong}");
}

/// Code without what is translated in it: comments and texts.
fn bare(code: &str) -> String {
    let mut out = String::new();
    let mut rest = code;
    while let Some(c) = rest.chars().next() {
        let skip = if rest.starts_with("//") || (c == '#' && rest[1..].starts_with(' ')) {
            rest.find('\n').unwrap_or(rest.len())
        } else if rest.starts_with("/*") {
            rest.find("*/").map_or(rest.len(), |e| e + 2)
        } else if c == '"' {
            rest[1..].find(['"', '\n']).map_or(rest.len(), |e| e + 2)
        } else {
            if !c.is_whitespace() {
                out.push(c);
            }
            c.len_utf8()
        };
        rest = &rest[skip..];
    }
    out
}

#[test]
fn languages_are_alike() {
    let en = pages("en");
    for lang in ["ru", "uz"] {
        let other = pages(lang);
        assert!(en.iter().map(|p| &p.0).eq(other.iter().map(|p| &p.0)), "{lang}: other pages");
        for ((name, a), (_, b)) in en.iter().zip(&other) {
            let ((a, a_text), (b, b_text)) = (split(a), split(b));
            let heads = |t: &[&str]| t.iter().filter(|l| l.starts_with('#')).count();
            assert_eq!(heads(&a_text), heads(&b_text), "{lang}/{name}: headings");
            assert_eq!(a.len(), b.len(), "{lang}/{name}: code blocks");
            for (a, b) in a.iter().zip(&b) {
                let place = format!("{lang}/{name}:{} is not en/{name}:{}", b.line, a.line);
                assert_eq!(a.lang, b.lang, "{place}");
                assert_eq!(bare(&a.code), bare(&b.code), "{place}");
            }
        }
    }
}

/// The anchor of a heading, as GitHub makes it.
fn anchor(heading: &str) -> String {
    let h = heading.trim_start_matches('#').trim().to_lowercase();
    h.chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

#[test]
fn links_lead_somewhere() {
    // Pages that `weft docs` makes itself.
    let made = ["elements.html", "words.html", "themes.html", "kit.html"];
    let mut wrong = Vec::new();
    for lang in LANGS {
        let dir = guide().join(lang);
        for (name, text) in pages(lang) {
            for link in split(&text).1.iter().flat_map(|l| l.split("](").skip(1)) {
                let link = &link[..link.find(')').unwrap()];
                if link.starts_with("http") || made.contains(&link) {
                    continue;
                }
                let (file, at) = link.split_once('#').unwrap_or((link, ""));
                let file = if file.is_empty() { &name } else { file };
                let anchors: BTreeSet<String> = match std::fs::read_to_string(dir.join(file)) {
                    Ok(t) => split(&t).1.iter().filter(|l| l.starts_with('#')).map(|l| anchor(l)).collect(),
                    Err(_) => BTreeSet::new(),
                };
                if !dir.join(file).exists() || !(at.is_empty() || anchors.contains(at)) {
                    wrong.push(format!("{lang}/{name}: {link}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
