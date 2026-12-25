//! Broken source gives an error message, never a panic: the examples, cut and mixed at random.
//! Longer: `WEFT_FUZZ=200000 cargo test -p weft-ui-codegen --test broken`.
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).collect();
    all.sort();
    for p in all {
        if p.is_dir() {
            files(&p, out);
        } else if p.extension().is_some_and(|x| x == "weft") && !p.to_string_lossy().ends_with(".test.weft") {
            out.push(p);
        }
    }
}

/// xorshift: the same mistakes in every run.
struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as usize % n.max(1)
    }

    /// A place between two characters.
    fn place(&mut self, s: &str) -> usize {
        let mut at = self.below(s.len() + 1);
        while !s.is_char_boundary(at) {
            at -= 1;
        }
        at
    }

    /// A short piece of `s`.
    fn piece(&mut self, s: &str) -> std::ops::Range<usize> {
        let from = self.place(s);
        let longest = [2, 8, 40, 400][self.below(4)];
        let mut to = (from + self.below(longest) + 1).min(s.len());
        while !s.is_char_boundary(to) {
            to += 1;
        }
        from..to
    }
}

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
    "->",
    "..",
    "-",
    "%",
    "0",
    "1e999",
    "99999999999999999999",
    "#12",
    "0x",
    "ё",
    "ş",
    "👍",
    "\u{0}",
    "\u{301}",
    "\n",
    "Начало",
    "Конец",
    "Boşlaş",
    "Tugaş",
    "if ",
    "for x in ",
    "root",
    "id: ",
    "component A: A {}",
    "import \"",
    "{x: 1}",
    "\"{\"",
    "\"{\"{\"}\"",
    " / 0",
];

fn spoil(r: &mut Random, src: &str, other: &str) -> String {
    let mut s = src.to_string();
    for _ in 0..=r.below(3) {
        match r.below(6) {
            0 => s.truncate(r.place(&s)),
            1 => s.replace_range(r.piece(&s), ""),
            2 => {
                let piece = s[r.piece(&s)].to_string();
                s.insert_str(r.place(&s), &piece);
            }
            3 => {
                let piece = &other[r.piece(other)];
                s.insert_str(r.place(&s), piece);
            }
            4 => s.replace_range(r.piece(&s), ODD[r.below(ODD.len())]),
            _ => s.insert_str(r.place(&s), ODD[r.below(ODD.len())]),
        }
    }
    s
}

#[test]
fn broken_source_never_panics() {
    let mut all = Vec::new();
    files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"), &mut all);
    let all: Vec<(PathBuf, String)> =
        all.into_iter().map(|p| (p.clone(), std::fs::read_to_string(p).unwrap())).collect();
    let runs = std::env::var("WEFT_FUZZ").ok().and_then(|n| n.parse().ok()).unwrap_or(2000);
    let mut r = Random(0x9E37_79B9_7F4A_7C15);
    let mut good = 0;
    for _ in 0..runs {
        let (path, src) = &all[r.below(all.len())];
        let other = &all[r.below(all.len())].1;
        let s = spoil(&mut r, src, other);
        let ok = catch_unwind(AssertUnwindSafe(|| {
            weft_syntax::fmt::format(&s);
            for lang in [weft_syntax::lang::Lang::Ru, weft_syntax::lang::Lang::Uz] {
                let _ = weft_syntax::lang::translate(&s, lang);
            }
            weft_codegen::generate_in("App", "app.weft", &s, path.parent().unwrap()).is_ok()
        }));
        match ok {
            Ok(ok) => good += ok as usize,
            Err(_) => panic!("made from {}:\n{s}", path.display()),
        }
    }
    // Some mistakes do no harm, so the later stages are reached too.
    assert!(good > runs / 100, "{good} of {runs} compiled");
}

/// Very deep code is refused with a message; what is accepted fits in the stack.
#[test]
fn deep_source_does_not_overflow_the_stack() {
    let value = |v: String| format!("Window {{\n  width: {v}\n}}\n");
    let shapes: [(&str, &dyn Fn(usize) -> String); 9] = [
        ("brackets", &|n| value(format!("{}1{}", "(".repeat(n), ")".repeat(n)))),
        ("minus", &|n| value(format!("{}1", "-".repeat(n)))),
        ("sum", &|n| value(format!("{}1", "1+".repeat(n)))),
        ("choice", &|n| value(format!("{}1", "true ? 1 : ".repeat(n)))),
        ("list", &|n| value(format!("{}{}", "[".repeat(n), "]".repeat(n)))),
        ("text", &|n| value(format!("{}1{}", "\"{".repeat(n), "}\"".repeat(n)))),
        ("elements", &|n| format!("Window {{\n{}{}}}\n", "Row {\n".repeat(n), "}\n".repeat(n))),
        ("if", &|n| format!("Window {{\n{}{}}}\n", "if true {\n".repeat(n), "}\n".repeat(n))),
        ("else if", &|n| format!("Window {{\nonResized: {{\n{}{{}}\n}}\n}}\n", "if true {} else ".repeat(n))),
    ];
    for (name, source) in shapes {
        for n in [20, 60, 5000] {
            let r = weft_codegen::generate_str("App", "app.weft", &source(n));
            if name != "text" && name != "list" && name != "else if" && n == 20 {
                assert!(r.is_ok(), "{name}: {}", r.unwrap_err());
            }
            if n == 5000 {
                let e = r.unwrap_err();
                assert!(e.contains("levels deep") || name == "text", "{name}: {}", &e[..e.len().min(500)]);
            }
        }
    }
}
