//! No source may crash or hang Weft: the examples, the kit and the guide, spoiled at random, go
//! through every stage up to clicks in the running program.
//!
//! Longer, or other mistakes: `WEFT_FUZZ=200000 WEFT_FUZZ_SEED=7 cargo test -p weft-ui-interp --test
//! broken`. After an abort (stack, memory, a hang) the last case is in `target/tmp/broken-SEED.weft`; a
//! copy of it in `WEFT_FUZZ_AGAIN` runs that case alone.
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

use weft_compiler::{compile_source, ir::Program};
use weft_runtime::{Key, NodeRc, Ui, json, svg};
use weft_schema::Ty;
use weft_syntax::{fmt, lang, lang::Lang};

/// Refuses memory that no small program needs, before the computer runs out of it.
struct Limited;
static USED: AtomicUsize = AtomicUsize::new(0);
const MOST: usize = 3 << 29;

unsafe impl GlobalAlloc for Limited {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if USED.fetch_add(l.size(), Relaxed) + l.size() > MOST {
            return std::ptr::null_mut();
        }
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        USED.fetch_sub(l.size(), Relaxed);
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static MEMORY: Limited = Limited;

/// xorshift: the same mistakes in every run.
struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as usize % n.max(1)
    }
    fn of<'t, T>(&mut self, all: &'t [T]) -> &'t T {
        &all[self.below(all.len())]
    }
}

/// Every `.weft` file, and every ```weft block of the guide.
fn sources() -> Vec<(PathBuf, String)> {
    fn walk(dir: &Path, out: &mut Vec<(PathBuf, String)>) {
        let mut all: Vec<PathBuf> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).collect();
        all.sort();
        for p in all {
            let kind = p.extension().and_then(|x| x.to_str()).unwrap_or_default();
            if p.is_dir() {
                walk(&p, out);
            } else if kind == "weft" {
                out.push((p.clone(), std::fs::read_to_string(&p).unwrap()));
            } else if kind == "md" {
                let text = std::fs::read_to_string(&p).unwrap();
                let blocks = text.split("```weft\n").skip(1).filter_map(|b| b.split("```").next());
                out.extend(blocks.map(|b| (p.clone(), b.to_string())));
            }
        }
    }
    let mut out = Vec::new();
    for dir in ["examples", "kit", "crates/weft/tests", "docs/guide"] {
        walk(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(dir), &mut out);
    }
    out
}

/// Words, numbers, spaces, strings and single signs: rougher than the lexer, and never an error.
fn tokens(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        let run = |f: &dyn Fn(char) -> bool| rest.find(|c| !f(c)).unwrap_or(rest.len());
        let n = match c {
            '"' => rest[1..].find(['"', '\n']).map_or(rest.len(), |i| i + 2),
            _ if c.is_ascii_digit() => run(&|c| c.is_ascii_digit() || c == '.'),
            _ if c.is_alphanumeric() || c == '_' => run(&|c| c.is_alphanumeric() || c == '_'),
            _ if c.is_whitespace() => run(&char::is_whitespace),
            _ => c.len_utf8(),
        };
        let (a, b) = rest.split_at(n);
        out.push(a);
        rest = b;
    }
    out
}

const NUMBERS: &[&str] = &[
    "0",
    "-1",
    "1",
    "0.5",
    "-0.0",
    "1e999",
    "65536",
    "100000",
    "2147483648",
    "9223372036854775807",
    "(-9223372036854775807 - 1)",
    "99999999999999999999",
    "(1.0 / 0)",
    "(-1.0 / 0)",
    "(0.0 / 0)",
    "(1 % 0)",
    "340282350000000000000000000000000000000.0",
    "0.0000000000000000000000000000000000000000000001",
    "-1000000",
];
const VALUES: &[&str] = &[
    "true",
    "\"\"",
    "[]",
    "[1, 2]",
    "\"#12\"",
    "null",
    "{}",
    "{a: 1}",
    "self",
    "parent.width",
    "width",
    "height",
    "len(\"a\")",
    "[1, 2][9]",
    "[1][-1]",
    "\"{\"",
    "\"{1}{2}\"",
    "actualWidth * 2",
    "range(3)",
    "repeat(\"ab\", 9999)",
    "fromJson(\"[1, {]\")",
    "sqrt(-1)",
    "pow(10, 400)",
    "clamp(1, 5, 2)",
    "range(0, 9223372036854775807, 4611686018427387904)",
    "round(1.0 / 0)",
    "fixed(1.0 / 3, 9223372036854775807)",
    "substring(\"añb\", -5, 9223372036854775807)",
];
const ODD: &[&str] = &[
    "{",
    "}",
    "(",
    ")",
    "[",
    "]",
    "\"",
    "\"\"\"",
    "'",
    ":",
    ",",
    ".",
    ";",
    "\\",
    "#",
    "$",
    "@",
    "/*",
    "*/",
    "//",
    "?",
    "<=>",
    "=>",
    "..",
    "-",
    "%",
    "&&",
    "0x",
    "ё",
    "ş",
    "👍",
    "👨‍👩‍👧",
    "\u{0}",
    "\u{301}",
    "\u{202e}",
    "\u{200b}",
    "\u{200d}",
    "\u{feff}",
    "\u{2028}",
    "אבג",
    "ﷺ",
    "\r\n",
    "\r",
    "\t",
    "\n",
    "Начало",
    "Конец",
    "Boşlaş",
    "Tugaş",
    "Begin",
    "End",
    "if true ",
    "else ",
    "for x in 3 ",
    "for x, i in 3: ",
    "id: root\n",
    "component A: A {}\n",
    "import \"\"\n",
    "property int x: x\n",
    "signal s(int a)\n",
    "onS: s(1)\n",
    "@persist ",
    "Slot {}\n",
    "Row {\n",
    "Timer { interval: 0; running: true }\n",
    "store S { property int n: 1 }\n",
    "enum E { a b }\n",
    "model M { M m }\n",
    "theme T: weft { radius: 1 }\n",
    "@preview { }\n",
];

fn is_word(t: &str) -> bool {
    t.starts_with(|c: char| c.is_alphabetic() || c == '_')
}

/// One mistake; a `calm` one often leaves a program that runs.
fn spoil(r: &mut Random, src: &str, other: &str, calm: bool) -> String {
    let mut t: Vec<&str> = tokens(src);
    let from = tokens(other);
    if t.is_empty() {
        return r.of(ODD).to_string();
    }
    let at = r.below(t.len());
    let piece = |r: &mut Random, len: usize| {
        let a = r.below(len);
        let longest = *r.of(&[1, 4, 20, 120]);
        a..(a + 1 + r.below(longest)).min(len)
    };
    // The next token like this, so that the text often stays right.
    let near = |t: &[&str], f: &dyn Fn(&str) -> bool| (0..t.len()).map(|i| (at + i) % t.len()).find(|i| f(t[*i]));
    let long;
    match if calm { 11 + r.below(7) } else { r.below(18) } {
        0 => {
            let mut end = r.below(src.len() + 1);
            while !src.is_char_boundary(end) {
                end -= 1;
            }
            return src[..end].to_string();
        }
        1 => {
            t.drain(piece(r, t.len()));
        }
        2 => {
            let p = t[piece(r, t.len())].to_vec();
            t.splice(at..at, p);
        }
        3 if !from.is_empty() => {
            t.splice(at..at, from[piece(r, from.len())].iter().copied());
        }
        4 => {
            let to = r.below(t.len());
            t.swap(at, to);
        }
        5 => t[at] = r.of(ODD),
        6 => t.insert(at, r.of(ODD)),
        7 => {
            // One letter in the middle of something.
            let mut c: Vec<char> = src.chars().collect();
            let at = r.below(c.len());
            match r.below(3) {
                0 => _ = c.remove(at),
                1 => c.insert(at, c[at]),
                _ => c[at] = *r.of(&['"', '{', '}', '\\', '0', 'A', ' ', '\n', '\u{300}', '😀']),
            }
            return c.into_iter().collect();
        }
        8 => {
            let mut lines: Vec<&str> = src.split_inclusive('\n').collect();
            let (a, b) = (r.below(lines.len()), r.below(lines.len()));
            match r.below(3) {
                0 => _ = lines.remove(a),
                1 => lines.insert(b, lines[a]),
                _ => lines.swap(a, b),
            }
            return lines.concat();
        }
        9 => {
            // Deep.
            let (open, close) = *r.of(&[
                ("(", ")"),
                ("[", "]"),
                ("-", ""),
                ("!", ""),
                ("Row {\n", "}\n"),
                ("if true {\n", "}\n"),
                ("list<", ">"),
                ("map<", ">"),
                ("{a: ", "}"),
                ("1 + ", ""),
                ("true ? 1 : ", ""),
                ("abs(", ")"),
                ("/*", "*/"),
                ("x.", ""),
                ("switch(", ") { else: 1 }"),
                ("for x in 2: ", ""),
                ("else platform web { }", ""),
                ("\"{", "}\""),
                ("\r", "\n"),
                ("Component A: ", ""),
            ]);
            let n = if r.below(20) == 0 { 30000 } else { *r.of(&[10, 30, 60, 3000]) };
            let end = (at + 1 + r.below(3)).min(t.len() + 1);
            long = (open.repeat(n), close.repeat(n));
            t.insert(at, &long.0);
            t.insert(end, &long.1);
            return t.concat();
        }
        10 => {
            // Long.
            let i = near(&t, &|t| is_word(t) || t.starts_with(|c: char| c.is_ascii_digit())).unwrap_or(at);
            let long = t[i].repeat(20000 / t[i].len());
            t[i] = &long;
            return t.concat();
        }
        11..15 => {
            if let Some(i) = near(&t, &|t| t.starts_with(|c: char| c.is_ascii_digit())) {
                t[i] = if r.below(4) == 0 { r.of(VALUES) } else { r.of(NUMBERS) };
            }
        }
        15 => {
            if let Some(i) = near(&t, &|t| t.starts_with('"')) {
                t[i] = if r.below(3) == 0 { r.of(NUMBERS) } else { r.of(VALUES) };
            }
        }
        // A word of the program in place of another one: an element, a property, a name.
        _ => {
            let words: Vec<&str> = from.iter().chain(&t).copied().filter(|t| is_word(t)).collect();
            if let (Some(i), false) = (near(&t, &is_word), words.is_empty()) {
                t[i] = r.of(&words);
            }
        }
    }
    t.concat()
}

/// The program without places, which move when the text is written in another way.
fn meaning(name: &str, src: &str, dir: &Path) -> Option<Program> {
    let mut p = compile_source(name, src, Some(dir)).ok()?.program;
    p.nodes.iter_mut().for_each(|n| n.span = Default::default());
    Some(p)
}

/// What a formula may give one day: some number of some element becomes an odd one.
fn set(r: &mut Random, root: &NodeRc) {
    let mut all = Vec::new();
    root.walk(&mut |n| all.push(n.clone()));
    let n = r.of(&all);
    let props: Vec<_> = n.def.all_props().filter(|p| !p.output).collect();
    let p = r.of(&props);
    let ints = [0, -1, 7, i64::MAX, i64::MIN];
    let reals = [0.0, -1.0, 1e-300, 1e300, f64::NAN, f64::INFINITY, f64::NEG_INFINITY];
    match p.ty {
        Ty::Int => n.set(p.name, *r.of(&ints)),
        Ty::Real => n.set(p.name, *r.of(&reals)),
        Ty::Bool => n.set(p.name, r.below(2) == 0),
        Ty::String => n.set(p.name, *r.of(&["", "\0", "ş\u{301}\r\n\u{202e}", "../../nothing.png", "/dev/zero"])),
        _ => {}
    }
    weft_runtime::flush();
}

/// What a person does with a program, blindly.
fn play(r: &mut Random, prog: Program) {
    const KEYS: &[Key] = &[
        Key::Backspace,
        Key::Delete,
        Key::Left,
        Key::Right,
        Key::Home,
        Key::End,
        Key::Enter,
        Key::Tab,
        Key::BackTab,
        Key::Space,
        Key::Escape,
        Key::Up,
        Key::Down,
        Key::SelectLeft,
        Key::SelectRight,
        Key::SelectAll,
        Key::Copy,
        Key::Cut,
        Key::Paste,
        Key::Undo,
        Key::Redo,
        Key::SelectUp,
        Key::SelectDown,
        Key::PageUp,
        Key::PageDown,
        Key::WordLeft,
        Key::SelectWordRight,
        Key::DocHome,
        Key::DocEnd,
        Key::SelectDocHome,
        Key::SelectDocEnd,
        Key::ToggleComment,
    ];
    let mut ui = Ui::new(weft_interp::instantiate(Rc::new(prog)));
    let (w, h) = *r.of(&[(320, 240), (320, 240), (1, 1), (40, 300)]);
    ui.resize(w as f32, h as f32);
    let mut frame = weft_runtime::damage::Frame::default();
    let scale = *r.of(&[1.0, 1.0, 1.5]);
    let device = |v: i32| (v as f32 * scale).ceil() as u32;
    for i in 0..12 {
        ui.render_changes(&mut frame, device(w), device(h), scale);
        let (x, y) = (r.below(w as usize + 9) as f32, r.below(h as usize + 9) as f32);
        match r.below(9) {
            0 => set(r, &ui.root),
            1..3 => {
                ui.pointer_down(x, y);
                ui.pointer_up(x, y);
            }
            3 => {
                ui.pointer_down(x, y);
                ui.pointer_move(y, x);
                ui.pump_drag();
                ui.pointer_up(y, x);
            }
            4 => _ = ui.wheel(x, y, [30.0, -30.0, 1e9][r.below(3)]),
            5 => ui.text_input(r.of(&["a", "Şя", "👨‍👩‍👧\u{301}", "\u{202e}ab"])),
            _ => ui.key(r.of(KEYS).clone()),
        }
        if i == 6 {
            weft_runtime::timer::pump(&ui.root);
            ui.pump_tooltip();
        }
    }
    ui.snapshot(1.0);
}

/// Everything Weft does with a source.
fn run(r: &mut Random, path: &Path, s: &str) {
    let name = path.to_str().unwrap();
    let dir = path.parent().unwrap();
    let right = weft_syntax::parse(s).is_ok();
    let formatted = fmt::format(s);
    if right {
        assert_eq!(fmt::format(&formatted), formatted, "fmt twice is not fmt once");
    }
    let compiled = meaning(name, s, dir);
    for l in [Lang::Ru, Lang::Uz] {
        if let Ok(there) = lang::translate(s, l) {
            let back = lang::translate(&there, Lang::En).expect("what was translated can be translated back");
            assert!(compiled.is_none() || meaning(name, &back, dir) == compiled, "{l:?} and back is another program");
        }
        let _ = fmt::format_lang(s, Some(l));
    }
    let Some(prog) = compiled else {
        // Its message, too, in the file of its own.
        let _ = weft_compiler::check(path, Some(s), None);
        return;
    };
    assert!(meaning(name, &formatted, dir).as_ref() == Some(&prog), "fmt makes another program:\n{formatted}");
    let _ = weft_codegen::generate("App", &prog);
    play(r, prog);
    PLAYED.fetch_add(1, Relaxed);
}

static CASE: AtomicU64 = AtomicU64::new(0);
static PLAYED: AtomicU64 = AtomicU64::new(0);

/// A case may take this long, in seconds.
const PATIENCE: u64 = 20;

fn stop_when_stuck() {
    std::thread::spawn(|| {
        let mut last = (0, Instant::now());
        loop {
            std::thread::sleep(Duration::from_millis(500));
            let now = CASE.load(Relaxed);
            if now != last.0 {
                last = (now, Instant::now());
            } else if last.1.elapsed().as_secs() > PATIENCE {
                use std::io::Write;
                let _ = writeln!(std::io::stderr(), "case {now} does not end; it is in target/tmp");
                std::process::abort();
            }
        }
    });
}

/// The panic of a case, as text with its place; None if there was none.
fn failure(seed: u64, path: &Path, s: &str) -> Option<String> {
    let kept = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("broken-{}.weft", number("WEFT_FUZZ_SEED", 1)));
    std::fs::write(kept, format!("// {} play {seed}\n{s}", path.display())).unwrap();
    CASE.fetch_add(1, Relaxed);
    catch_unwind(AssertUnwindSafe(|| run(&mut Random(seed | 1), path, s))).err().map(|_| LAST.take())
}

thread_local! {
    static LAST: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

/// Cut away what is not needed for the same failure.
fn smaller(seed: u64, path: &Path, s: &str, place: &str) -> String {
    let same = |s: &str| failure(seed, path, s).is_some_and(|p| p.lines().next() == place.lines().next());
    let mut t: Vec<&str> = s.split_inclusive('\n').collect();
    for by_tokens in [false, true] {
        let joined = t.concat();
        if by_tokens {
            t = tokens(Box::leak(joined.into_boxed_str()));
        }
        let mut size = t.len().div_ceil(2);
        let started = Instant::now();
        while size > 0 && started.elapsed().as_secs() < 20 {
            let mut i = 0;
            while i < t.len() {
                let mut less = t.clone();
                less.drain(i..(i + size).min(t.len()));
                if same(&less.concat()) { t = less } else { i += size }
            }
            size /= 2;
        }
    }
    t.concat()
}

fn number(name: &str, or: u64) -> u64 {
    std::env::var(name).ok().and_then(|n| n.parse().ok()).unwrap_or(or)
}

#[test]
fn spoiled_sources_do_no_harm() {
    let cases = number("WEFT_FUZZ", 200);
    let mut r = Random(number("WEFT_FUZZ_SEED", 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let all = sources();
    std::panic::set_hook(Box::new(|p| {
        let what = p.payload_as_str().unwrap_or_default();
        LAST.set(format!("{}\n{}", p.location().unwrap(), &what[..what.floor_char_boundary(1000)]));
    }));
    stop_when_stuck();
    if let Ok(kept) = std::env::var("WEFT_FUZZ_AGAIN") {
        let text = std::fs::read_to_string(kept).unwrap();
        let (head, s) = text.split_once('\n').unwrap();
        let (path, seed) = head[3..].rsplit_once(" play ").unwrap();
        assert_eq!(failure(seed.parse().unwrap(), Path::new(path), s), None);
        return;
    }
    let mut found: BTreeMap<String, String> = BTreeMap::new();
    let mut slowest = (Duration::ZERO, String::new());
    for i in 0..cases {
        let (path, src) = r.of(&all);
        let mut s = src.clone();
        let calm = r.below(2) == 0;
        for _ in 0..*r.of(&[0, 1, 1, 1, 2, 4]) {
            let other = &r.of(&all).1;
            s = spoil(&mut r, &s, other, calm);
        }
        let seed = r.0;
        let started = Instant::now();
        let bad = failure(seed, path, &s);
        if started.elapsed() > slowest.0 {
            slowest = (started.elapsed(), format!("{} {}", path.display(), s.len()));
        }
        if let Some(place) = bad {
            let first = place.lines().next().unwrap().to_string();
            found.entry(first).or_insert_with(|| {
                let small = smaller(seed, path, &s, &place);
                format!("case {i}, made from {}, play {seed}:\n{place}\n---\n{small}", path.display())
            });
        }
    }
    let _ = std::panic::take_hook();
    println!("{cases} cases, {} programs, the slowest: {slowest:?}", PLAYED.load(Relaxed));
    let all: Vec<String> = found.into_values().collect();
    assert!(all.is_empty(), "{} failures\n{}", all.len(), all.join("\n===\n"));
}

/// One mistake in bytes.
fn spoil_bytes(r: &mut Random, b: &mut Vec<u8>) {
    let at = r.below(b.len());
    match r.below(6) {
        0 => b.truncate(at),
        1 => b[at] = *r.of(&[0, 1, 0x7f, 0x80, 0xff, b'"', b'-', b'9']),
        2 => b[at] ^= 1 << r.below(8),
        3 => {
            let end = (at + 1 + r.below(16)).min(b.len());
            b.drain(at..end);
        }
        4 => {
            let end = (at + 1 + r.below(64)).min(b.len());
            b.extend_from_within(at..end);
        }
        _ => {
            let end = (at + 4).min(b.len());
            b[at..end].fill(*r.of(&[0, 0xff, b'9', b'[']));
        }
    }
}

/// JSON and pictures come from other programs and over the network.
#[test]
fn damaged_data_does_no_harm() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    let mut all: Vec<(PathBuf, Vec<u8>)> =
        std::fs::read_dir(data).unwrap().flatten().map(|e| (e.path(), std::fs::read(e.path()).unwrap())).collect();
    let mut pm = tiny_skia::Pixmap::new(9, 7).unwrap();
    pm.pixels_mut()[20] = tiny_skia::PremultipliedColorU8::from_rgba(9, 8, 7, 200).unwrap();
    all.push(("a.png".into(), pm.encode_png().unwrap()));
    all.push(("icon.svg".into(), weft_schema::icon_svg("settings").unwrap().into()));
    all.push(("rich.svg".into(), SVG.into()));
    all.push(("a.json".into(), br#"{"a": [1, -2.5e3, true, null], "\u00e9\ud83d": {"b": "x\n"}, "c": []}"#.to_vec()));
    all.sort();
    let mut r = Random(number("WEFT_FUZZ_SEED", 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    stop_when_stuck();
    let kept = Path::new(env!("CARGO_TARGET_TMPDIR")).join("broken.data");
    for i in 0..number("WEFT_FUZZ", 200) * 5 {
        let (path, whole) = r.of(&all);
        let mut b = whole.clone();
        for _ in 0..r.below(4) {
            if !b.is_empty() {
                spoil_bytes(&mut r, &mut b);
            }
        }
        std::fs::write(&kept, &b).unwrap();
        CASE.fetch_add(1, Relaxed);
        let done = catch_unwind(|| match path.extension().unwrap().to_str().unwrap() {
            "json" => {
                let text = json::to_json(&json::from_json(&String::from_utf8_lossy(&b)));
                assert_eq!(json::to_json(&json::from_json(&text)), text);
            }
            "svg" => {
                if let Ok(svg) = svg::Svg::parse(&String::from_utf8_lossy(&b), 0xff, None) {
                    svg.render(&mut tiny_skia::Pixmap::new(40, 40).unwrap(), 2.0, 2.0, 0.0, 0.0);
                }
            }
            _ => _ = svg::decode_raster(&b),
        });
        assert!(done.is_ok(), "case {i}, made from {}; it is in {}", path.display(), kept.display());
    }
}

const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" width="20" height="20">
<defs><linearGradient id="g" x1="0" x2="1"><stop offset="0" stop-color="red"/><stop offset="1" stop-color="#00f8"/></linearGradient>
<clipPath id="c"><circle cx="10" cy="10" r="8"/></clipPath><mask id="m"><rect width="20" height="9" fill="#fff"/></mask>
<filter id="f"><feGaussianBlur stdDeviation="2"/><feOffset dx="1" dy="1"/></filter><path id="p" d="M1 1h9v9a3 3 0 0 1-6 2z"/>
<pattern id="t" width="4" height="4" patternUnits="userSpaceOnUse"><use href="#p" transform="scale(.3)"/></pattern></defs>
<g clip-path="url(#c)" mask="url(#m)" opacity=".5"><rect width="20" height="20" fill="url(#g)" filter="url(#f)"/></g>
<use href="#p" x="5" fill="url(#t)" stroke="currentColor" stroke-width="2" stroke-dasharray="3 1"/></svg>"##;
