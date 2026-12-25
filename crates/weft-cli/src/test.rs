//! `weft test`: UI tests in `*.test.weft` files, run headless.
//!
//! ```text
//! import { Counter } from "counter.weft"
//!
//! test "plus twice makes two" {
//!   mount Counter
//!   click "+"
//!   click "+"
//!   expect count == 2
//!   expect visible "Value: 2"
//!   snapshot "counter-two"
//! }
//! ```
//!
//! Commands, one per line: `mount Name|"file.weft" [theme "x"] [size 400x300]`,
//! `click "text"|id`, `type "text"`, `key Enter`, `scroll "text"|id 200`,
//! `set path = value`, `expect path == value` (also `!=`, `<`, `<=`, `>`, `>=`),
//! `expect visible "text"`, `expect hidden "text"`, `snapshot "name"`.
//! A path is `prop` (the mounted window or component) or `id.prop`.

use std::path::{Path, PathBuf};

use weft_runtime::{Key, NodeRc, Ui, Value};

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Word(String),
    Str(String),
}

impl Tok {
    fn text(&self) -> &str {
        match self {
            Tok::Word(s) | Tok::Str(s) => s,
        }
    }
}

fn tokens(line: &str) -> Result<Vec<Tok>, String> {
    let mut out = Vec::new();
    let mut chars = line.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
        } else if c == '/' && line.contains("//") {
            // A `//` comment ends the line (outside strings).
            let rest: String = chars.clone().collect();
            if rest.starts_with("//") {
                break;
            }
            chars.next();
            out.push(Tok::Word("/".into()));
        } else if c == '"' {
            chars.next();
            let mut s = String::new();
            loop {
                match chars.next() {
                    Some('"') => break,
                    Some('\\') => match chars.next() {
                        Some('n') => s.push('\n'),
                        Some(c) => s.push(c),
                        None => return Err("unterminated string".into()),
                    },
                    Some(c) => s.push(c),
                    None => return Err("unterminated string".into()),
                }
            }
            out.push(Tok::Str(s));
        } else {
            let mut s = String::new();
            while let Some(&c) = chars.peek() {
                if c.is_whitespace() || c == '"' {
                    break;
                }
                s.push(c);
                chars.next();
            }
            out.push(Tok::Word(s));
        }
    }
    Ok(out)
}

struct Test {
    name: String,
    line: usize,
    /// (line number, tokens)
    steps: Vec<(usize, Vec<Tok>)>,
}

struct File {
    imports: Vec<(String, PathBuf)>,
    tests: Vec<Test>,
}

fn parse(path: &Path, src: &str) -> Result<File, String> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let mut file = File { imports: Vec::new(), tests: Vec::new() };
    let mut cur: Option<Test> = None;
    for (i, raw) in src.lines().enumerate() {
        let n = i + 1;
        let line = raw.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        let at = |m: String| format!("{}:{n}: {m}", path.display());
        if let Some(t) = cur.as_mut() {
            if line == "}" {
                file.tests.push(cur.take().unwrap());
            } else {
                t.steps.push((n, tokens(line).map_err(at)?));
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("import ") {
            // import { A, B as C } from "x.weft"
            let (names, from) =
                rest.split_once(" from ").ok_or_else(|| at("expected `import { Name } from \"file.weft\"`".into()))?;
            let file_path = from.trim().trim_matches('"');
            for name in names.trim().trim_start_matches('{').trim_end_matches('}').split(',') {
                let name = name.trim();
                if name.is_empty() {
                    continue;
                }
                let (real, alias) = name.split_once(" as ").map_or((name, name), |(a, b)| (a.trim(), b.trim()));
                file.imports.push((alias.to_string(), dir.join(file_path)));
                if real != alias {
                    file.imports.push((format!("{alias}={real}"), dir.join(file_path)));
                }
            }
        } else if let Some(rest) = line.strip_prefix("test ") {
            let toks = tokens(rest).map_err(at)?;
            match toks.as_slice() {
                [Tok::Str(name), Tok::Word(b)] if b == "{" => {
                    cur = Some(Test { name: name.clone(), line: n, steps: Vec::new() })
                }
                _ => return Err(at("expected `test \"name\" {`".into())),
            }
        } else {
            return Err(at(format!("expected `import` or `test`, found `{line}`")));
        }
    }
    if let Some(t) = cur {
        return Err(format!("{}:{}: test \"{}\" is not closed with `}}`", path.display(), t.line, t.name));
    }
    Ok(file)
}

/// Where snapshots of a test file live: `__snapshots__/` next to it.
fn snapshot_dir(test_file: &Path) -> PathBuf {
    test_file.parent().unwrap_or(Path::new(".")).join("__snapshots__")
}

struct Run<'a> {
    file: &'a File,
    test_path: &'a Path,
    update: bool,
    ui: Option<Ui>,
}

impl Run<'_> {
    fn ui(&mut self) -> Result<&mut Ui, String> {
        self.ui.as_mut().ok_or_else(|| "nothing is mounted yet: start the test with `mount`".to_string())
    }

    fn settle(&mut self) {
        if let Some(ui) = self.ui.as_mut() {
            weft_runtime::flush();
            ui.update();
        }
    }

    /// Node and property name for `prop` or `id.prop`.
    fn resolve(&mut self, path: &str) -> Result<(NodeRc, String), String> {
        let ui = self.ui()?;
        if let Some((id, prop)) = path.rsplit_once('.')
            && let Some(n) = ui.root.find(id)
        {
            return Ok((n, prop.to_string()));
        }
        if ui.root.prop(path).is_some() {
            return Ok((ui.root.clone(), path.to_string()));
        }
        // A mounted component sits inside a preview window: look for its property there.
        let mut hit = None;
        ui.root.walk(&mut |n| {
            if hit.is_none() && n.prop(path).is_some() && !n.def.props.iter().any(|p| p.name == path) {
                hit = Some(n.clone());
            }
        });
        hit.map(|n| (n, path.to_string())).ok_or_else(|| format!("no property `{path}`"))
    }

    fn step(&mut self, toks: &[Tok]) -> Result<(), String> {
        let words: Vec<&str> = toks.iter().map(|t| t.text()).collect();
        let cmd = words.first().copied().unwrap_or("");
        match cmd {
            "mount" => {
                let target = toks.get(1).ok_or("`mount` needs a component name or a \"file.weft\"")?;
                let compiled = match target {
                    Tok::Str(f) => {
                        let p = self.test_path.parent().unwrap_or(Path::new(".")).join(f);
                        weft_compiler::compile_file(&p)?
                    }
                    Tok::Word(name) => {
                        let (_, file) = self.file.imports.iter().find(|(n, _)| n == name).ok_or_else(|| {
                            format!("`{name}` is not imported (add `import {{ {name} }} from \"...\"`)")
                        })?;
                        let real = self
                            .file
                            .imports
                            .iter()
                            .find_map(|(n, _)| n.strip_prefix(&format!("{name}=")).map(str::to_string))
                            .unwrap_or_else(|| name.clone());
                        weft_compiler::compile_component(file, &real)?
                    }
                };
                let root = weft_interp::instantiate(std::rc::Rc::new(compiled.program));
                let mut i = 2;
                let mut size = None;
                while i < toks.len() {
                    match (words[i], toks.get(i + 1)) {
                        ("theme", Some(Tok::Str(t))) => {
                            if weft_runtime::theme::find(t).is_none() {
                                return Err(format!("unknown theme `{t}`"));
                            }
                            root.set("theme", t.as_str());
                        }
                        ("size", Some(Tok::Word(s))) => {
                            let (w, h) = s.split_once('x').ok_or("size is WIDTHxHEIGHT, e.g. 400x300")?;
                            size = Some((
                                w.parse::<f32>().map_err(|e| e.to_string())?,
                                h.parse::<f32>().map_err(|e| e.to_string())?,
                            ));
                        }
                        (other, _) => return Err(format!("unexpected `{other}` after mount")),
                    }
                    i += 2;
                }
                let mut ui = Ui::new(root);
                if let Some((w, h)) = size {
                    ui.resize(w, h);
                }
                ui.update();
                self.ui = Some(ui);
            }
            "click" => {
                let target = words.get(1).ok_or("`click` needs a text or an id")?;
                let ui = self.ui()?;
                let (x, y) = crate::mcp::click_point(ui, target)
                    .ok_or_else(|| format!("nothing to click: no `{target}` on screen"))?;
                ui.pointer_move(x, y);
                ui.pointer_down(x, y);
                ui.pointer_up(x, y);
            }
            "type" => {
                let text = match toks.get(1) {
                    Some(Tok::Str(s)) => s.clone(),
                    _ => return Err("`type` needs a \"text\"".into()),
                };
                self.ui()?.text_input(&text);
            }
            "key" => {
                let k = match words.get(1).copied().unwrap_or("") {
                    "Enter" => Key::Enter,
                    "Tab" => Key::Tab,
                    "Escape" => Key::Escape,
                    "Backspace" => Key::Backspace,
                    "Delete" => Key::Delete,
                    "Left" => Key::Left,
                    "Right" => Key::Right,
                    "Up" => Key::Up,
                    "Down" => Key::Down,
                    "Home" => Key::Home,
                    "End" => Key::End,
                    other => return Err(format!("unknown key `{other}`")),
                };
                self.ui()?.key(k);
            }
            "scroll" => {
                let target = words.get(1).ok_or("`scroll` needs a text or an id")?;
                let dy: f32 = words.get(2).unwrap_or(&"100").parse().map_err(|_| "scroll amount must be a number")?;
                let ui = self.ui()?;
                let (x, y) = crate::mcp::click_point(ui, target).ok_or_else(|| format!("no `{target}` on screen"))?;
                ui.wheel(x, y, dy);
            }
            "set" => {
                // set path = value
                if words.get(2) != Some(&"=") || toks.len() != 4 {
                    return Err("expected `set path = value`".into());
                }
                let (n, prop) = self.resolve(words[1])?;
                let old = n.prop(&prop).ok_or_else(|| format!("no property `{prop}`"))?.get_untracked();
                n.set(&prop, literal(&toks[3], &old)?);
            }
            "expect" => self.expect(toks)?,
            "snapshot" => {
                let name = match toks.get(1) {
                    Some(Tok::Str(s)) => s.clone(),
                    _ => return Err("`snapshot` needs a \"name\"".into()),
                };
                let dir = snapshot_dir(self.test_path);
                let update = self.update;
                let pm = self.ui()?.snapshot(1.0);
                let png = pm.encode_png().map_err(|e| e.to_string())?;
                let file = dir.join(format!("{name}.png"));
                if update || !file.exists() {
                    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                    std::fs::write(&file, &png).map_err(|e| e.to_string())?;
                } else {
                    let saved = tiny_skia::Pixmap::load_png(&file).map_err(|e| e.to_string())?;
                    let same = saved.width() == pm.width() && saved.height() == pm.height() && differ(&saved, &pm) == 0;
                    if !same {
                        let new = dir.join(format!("{name}.new.png"));
                        std::fs::write(&new, &png).map_err(|e| e.to_string())?;
                        let n = if saved.width() == pm.width() && saved.height() == pm.height() {
                            format!("{} pixels differ", differ(&saved, &pm))
                        } else {
                            format!("size {}x{} != saved {}x{}", pm.width(), pm.height(), saved.width(), saved.height())
                        };
                        return Err(format!(
                            "snapshot `{name}` changed: {n}\n    saved: {}\n    now:   {}\n    accept with `weft test --update`",
                            file.display(),
                            new.display()
                        ));
                    }
                }
            }
            "" => {}
            other => {
                return Err(format!(
                    "unknown command `{other}` (mount, click, type, key, scroll, set, expect, snapshot)"
                ));
            }
        }
        self.settle();
        Ok(())
    }

    fn expect(&mut self, toks: &[Tok]) -> Result<(), String> {
        let words: Vec<&str> = toks.iter().map(|t| t.text()).collect();
        match words.get(1).copied() {
            Some(w @ ("visible" | "hidden")) => {
                let text = match toks.get(2) {
                    Some(Tok::Str(s)) => s.clone(),
                    _ => return Err(format!("`expect {w}` needs a \"text\"")),
                };
                let ui = self.ui()?;
                let mut found = false;
                ui.root.walk(&mut |n| {
                    if !found
                        && ["text", "title", "currentText", "placeholder"]
                            .iter()
                            .any(|p| n.prop(p).is_some() && n.text(p).contains(&text))
                        && weft_runtime::layout::is_shown(n)
                        && n.geom.get().w > 0.0
                    {
                        found = true;
                    }
                });
                match (w, found) {
                    ("visible", false) => Err(format!("expected \"{text}\" on screen, but it is not there")),
                    ("hidden", true) => Err(format!("expected \"{text}\" not on screen, but it is there")),
                    _ => Ok(()),
                }
            }
            Some(path) => {
                if toks.len() != 4 {
                    return Err("expected `expect path == value`".into());
                }
                let op = words[2];
                let (n, prop) = self.resolve(path)?;
                let have = n.prop(&prop).ok_or_else(|| format!("no property `{prop}`"))?.get_untracked();
                let want = literal(&toks[3], &have)?;
                let ok = match op {
                    "==" => same(&have, &want),
                    "!=" => !same(&have, &want),
                    "<" => have.as_real() < want.as_real(),
                    "<=" => have.as_real() <= want.as_real(),
                    ">" => have.as_real() > want.as_real(),
                    ">=" => have.as_real() >= want.as_real(),
                    _ => return Err(format!("unknown comparison `{op}` (==, !=, <, <=, >, >=)")),
                };
                if ok {
                    Ok(())
                } else {
                    Err(format!("expected {path} {op} {}, but it is {}", toks[3].text(), show(&have)))
                }
            }
            None => Err("`expect` needs a check".into()),
        }
    }
}

fn show(v: &Value) -> String {
    match v {
        Value::Str(s) => format!("{s:?}"),
        v => v.to_string(),
    }
}

fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Int(_) | Value::Real(_), Value::Int(_) | Value::Real(_)) => (a.as_real() - b.as_real()).abs() < 1e-9,
        _ => a.to_string() == b.to_string(),
    }
}

/// A literal from the test, typed like the property it is compared with.
fn literal(t: &Tok, like: &Value) -> Result<Value, String> {
    Ok(match (t, like) {
        (Tok::Str(s), Value::Color(_)) => Value::Color(weft_runtime::value::parse_color(s)),
        (Tok::Str(s), _) => Value::str(s),
        (Tok::Word(w), _) if w == "true" || w == "false" => Value::Bool(w == "true"),
        (Tok::Word(w), Value::Int(_)) if w.parse::<i64>().is_ok() => Value::Int(w.parse().unwrap()),
        (Tok::Word(w), _) if w.parse::<f64>().is_ok() => Value::Real(w.parse().unwrap()),
        (Tok::Word(w), Value::Enum(_)) => Value::Enum(Box::leak(w.clone().into_boxed_str())),
        (Tok::Word(w), _) => return Err(format!("`{w}` is not a value (use \"text\", a number, true or false)")),
    })
}

fn differ(a: &tiny_skia::Pixmap, b: &tiny_skia::Pixmap) -> usize {
    a.data().chunks(4).zip(b.data().chunks(4)).filter(|(x, y)| x != y).count()
}

pub struct Outcome {
    /// Every test in file order: (name, error if it failed).
    pub results: Vec<(String, Option<String>)>,
}

/// Run every test in one file.
pub fn run_file(path: &Path, update: bool, filter: Option<&str>) -> Result<Outcome, String> {
    let src = std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let file = parse(path, &src)?;
    let mut out = Outcome { results: Vec::new() };
    for t in &file.tests {
        if filter.is_some_and(|f| !t.name.contains(f)) {
            continue;
        }
        let mut run = Run { file: &file, test_path: path, update, ui: None };
        let mut result = Ok(());
        for (line, toks) in &t.steps {
            if let Err(e) = run.step(toks) {
                result = Err(format!("{}:{line}: {e}", path.display()));
                break;
            }
        }
        out.results.push((t.name.clone(), result.err()));
    }
    Ok(out)
}

/// `*.test.weft` files under `p` (or `p` itself).
pub fn find_tests(p: &Path) -> Vec<PathBuf> {
    let mut all = Vec::new();
    crate::weft_files(p, &mut all);
    all.into_iter().filter(|f| f.to_string_lossy().ends_with(".test.weft")).collect()
}

/// `weft test [path] [--update] [filter]`: cargo-style output; false if anything failed.
pub fn main(target: &Path, update: bool, filter: Option<&str>) -> bool {
    let files = find_tests(target);
    if files.is_empty() {
        println!("no *.test.weft files in {}", target.display());
        return true;
    }
    let (mut passed, mut failed) = (0, Vec::new());
    for f in &files {
        match run_file(f, update, filter) {
            Ok(o) => {
                println!("\nrunning {} test(s) in {}", o.results.len(), f.display());
                for (name, err) in o.results {
                    match err {
                        None => {
                            println!("test {name} ... ok");
                            passed += 1;
                        }
                        Some(e) => {
                            println!("test {name} ... FAILED");
                            failed.push((name, e));
                        }
                    }
                }
            }
            Err(e) => failed.push((f.display().to_string(), e)),
        }
    }
    if !failed.is_empty() {
        println!("\nfailures:");
        for (name, e) in &failed {
            println!("\n---- {name} ----\n{e}");
        }
    }
    println!(
        "\ntest result: {}. {passed} passed; {} failed",
        if failed.is_empty() { "ok" } else { "FAILED" },
        failed.len()
    );
    failed.is_empty()
}

const COMMANDS: &[&str] = &["mount", "click", "type", "key", "scroll", "set", "expect", "snapshot"];

/// Check a test file without running it (for `weft check` and the editor): (line, message).
pub fn validate(path: &Path, src: &str) -> Result<usize, (usize, String)> {
    let file = parse(path, src).map_err(|e| {
        let prefix = format!("{}:", path.display());
        let rest = e.strip_prefix(&prefix).unwrap_or(&e);
        let (line, msg) = rest.split_once(": ").unwrap_or(("1", rest));
        (line.parse().unwrap_or(1), msg.to_string())
    })?;
    let dir = path.parent().unwrap_or(Path::new("."));
    for (_, f) in &file.imports {
        if !f.exists() {
            let line = src.lines().position(|l| l.starts_with("import")).map_or(1, |i| i + 1);
            return Err((line, format!("file not found: {}", f.display())));
        }
    }
    for t in &file.tests {
        for (line, toks) in &t.steps {
            let cmd = toks.first().map(|t| t.text()).unwrap_or("");
            if !COMMANDS.contains(&cmd) {
                let hint = weft_compiler::suggest(cmd, COMMANDS.iter().copied());
                return Err((*line, format!("unknown command `{cmd}`{hint}")));
            }
            if cmd == "mount" {
                match toks.get(1) {
                    Some(Tok::Str(f)) if !dir.join(f).exists() => {
                        return Err((*line, format!("file not found: {f}")));
                    }
                    Some(Tok::Word(name)) if !file.imports.iter().any(|(n, _)| n == name) => {
                        return Err((
                            *line,
                            format!("`{name}` is not imported (add `import {{ {name} }} from \"...\"`)"),
                        ));
                    }
                    None => return Err((*line, "`mount` needs a component name or a \"file.weft\"".into())),
                    _ => {}
                }
            }
        }
        if t.steps.first().is_none_or(|(_, toks)| toks.first().map(|t| t.text()) != Some("mount")) {
            return Err((t.line, format!("test \"{}\" must start with `mount`", t.name)));
        }
    }
    Ok(file.tests.len())
}
