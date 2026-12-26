//! Multi-file projects: `import`, the auto-imported `components/` folder and `file("...")`.
//!
//! Every file read gets its own byte range in one shared text, so spans stay unique and an
//! error is rendered against the file it came from. `file("x.wgsl")` is replaced by the file's
//! text at compile time, so the interpreter and generated code see a plain string.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use weft_syntax::ast::{self, Element, Expr, ExprKind, Member, Stmt, StrPart};
use weft_syntax::{Diagnostic, SourceFile, Span};

use crate::ir::Program;

/// A compiled project and every file it was built from (for hot reload and cargo rebuilds).
pub struct Compiled {
    pub program: Program,
    /// The entry file (if it is on disk), imported `.weft` files and `file("...")` assets.
    pub deps: Vec<PathBuf>,
    /// The text of every loaded file, to turn spans into file and line.
    pub sources: Sources,
}

/// All loaded `.weft` text; spans in the program point into it.
#[derive(Clone, Debug, Default)]
pub struct Sources {
    pub text: String,
    /// (file name, start, end) of each file in `text`.
    pub files: Vec<(String, usize, usize)>,
}

impl Sources {
    /// `// TODO:` comments across every loaded file, as `(file, 1-based line, text)`.
    /// Surfaced as build-time warnings so unfinished work stays visible.
    pub fn todo_comments(&self) -> Vec<(String, usize, String)> {
        let mut out = Vec::new();
        for (name, start, end) in &self.files {
            for (i, line) in self.text[*start..*end].lines().enumerate() {
                if let Some(pos) = line.find("// TODO") {
                    let rest = line[pos + "// TODO".len()..].trim_start_matches([':', ' ']).trim_end();
                    out.push((name.clone(), i + 1, rest.to_string()));
                }
            }
        }
        out
    }

    /// File name, 1-based line and column of a span.
    pub fn locate(&self, span: weft_syntax::Span) -> Option<(&str, usize, usize)> {
        let s = span.start as usize;
        let (name, start, end) = self.files.iter().find(|(_, a, b)| s >= *a && s <= *b)?;
        let sf = SourceFile::new(name, &self.text[*start..*end]);
        let (line, col) = sf.line_col((s - start) as u32);
        Some((name.as_str(), line, col))
    }
}

/// A compile error with its place, for editors (`weft check --json`) and for people (Display).
#[derive(Clone, Debug)]
pub struct Error {
    pub file: String,
    /// 1-based line and column of the start and end of the error.
    pub line: usize,
    pub col: usize,
    pub end_line: usize,
    pub end_col: usize,
    pub message: String,
    /// rustc-style text with the source line and a `^^^` marker.
    pub rendered: String,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.rendered)
    }
}

impl From<Error> for String {
    fn from(e: Error) -> String {
        e.rendered
    }
}

struct File {
    name: String,
    start: usize,
    end: usize,
}

struct Loader {
    text: String,
    files: Vec<File>,
    seen: HashSet<PathBuf>,
    deps: Vec<PathBuf>,
    components: Vec<ast::Component>,
    previews: Vec<Element>,
    preview_variants: Vec<ast::Preview>,
    themes: Vec<ast::ThemeDecl>,
    enums: Vec<ast::EnumDecl>,
    models: Vec<ast::ModelDecl>,
    stores: Vec<ast::Store>,
    /// Component names declared in each loaded file (by canonical path).
    file_comps: HashMap<PathBuf, Vec<String>>,
    /// Per file (same index as `files`): name as written -> component, from its own
    /// declarations and its imports. Components of `components/` are visible everywhere.
    visible: Vec<HashMap<String, String>>,
    auto: Vec<String>,
}

impl Loader {
    fn sources(&self) -> Sources {
        Sources {
            text: self.text.clone(),
            files: self.files.iter().map(|f| (f.name.clone(), f.start, f.end)).collect(),
        }
    }

    fn render(&self, d: &Diagnostic) -> Error {
        let s = d.span.start as usize;
        let f = self.files.iter().find(|f| s >= f.start && s <= f.end).or(self.files.first());
        let Some(f) = f else { return plain_error("", d.message.clone()) };
        let local = Diagnostic::new(
            d.message.clone(),
            Span::new(d.span.start as usize - f.start, (d.span.end as usize).min(f.end) - f.start),
        );
        let sf = SourceFile::new(&f.name, &self.text[f.start..f.end]);
        let (line, col) = sf.line_col(local.span.start);
        let (end_line, end_col) = sf.line_col(local.span.end.max(local.span.start));
        Error {
            file: f.name.clone(),
            line,
            col,
            end_line,
            end_col,
            message: weft_syntax::lang::localize(&d.message, weft_syntax::lang::detect(sf.text)),
            rendered: sf.render(&local),
        }
    }

    /// Append a file's text and parse it in its own range.
    fn add(&mut self, name: String, src: &str) -> Result<ast::Document, Diagnostic> {
        if !self.text.is_empty() {
            self.text.push('\n');
        }
        let start = self.text.len();
        self.text.push_str(src);
        let end = self.text.len();
        self.files.push(File { name, start, end });
        self.visible.push(HashMap::new());
        weft_syntax::parse_range(&self.text, start, end)
    }

    /// Load an imported file (once) and collect its components.
    fn import_file(&mut self, path: &Path, at: Span) -> Result<Vec<String>, Diagnostic> {
        let key = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        if !self.seen.insert(key.clone()) {
            // Already loaded (or the entry file / a cycle in progress).
            return Ok(self.file_comps.get(&key).cloned().unwrap_or_default());
        }
        let src = read(path).map_err(|e| Diagnostic::new(format!("cannot read {}: {e}", path.display()), at))?;
        self.deps.push(path.to_path_buf());
        let mut doc = self.add(path.display().to_string(), &src)?;
        if let Some(root) = &doc.root {
            return Err(Diagnostic::new(
                "an imported file may only declare components (`component Name: Base { ... }`)",
                root.kind.span,
            ));
        }
        let names: Vec<String> = doc.components.iter().map(|c| c.name.name.clone()).collect();
        self.file_comps.insert(key, names.clone());
        let dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
        let idx = self.files.len() - 1;
        self.resolve(&mut doc, Some(&dir), idx)?;
        self.components.append(&mut doc.components);
        self.previews.append(&mut doc.previews);
        self.preview_variants.append(&mut doc.preview_variants);
        self.themes.append(&mut doc.themes);
        self.enums.append(&mut doc.enums);
        self.models.append(&mut doc.models);
        self.stores.append(&mut doc.stores);
        Ok(names)
    }

    /// Imports and `file("...")` of one document, relative to its folder.
    fn resolve(&mut self, doc: &mut ast::Document, dir: Option<&Path>, idx: usize) -> Result<(), Diagnostic> {
        for c in &doc.components {
            self.visible[idx].insert(c.name.name.clone(), c.name.name.clone());
        }
        for imp in std::mem::take(&mut doc.imports) {
            let Some(dir) = dir else {
                return Err(Diagnostic::new("`import` needs a file on disk (use `weft run file.weft`)", imp.span));
            };
            let files = import_targets(&dir.join(&imp.path)).ok_or_else(|| {
                Diagnostic::new(format!("cannot find `{}` (tried .weft and a folder)", imp.path), imp.span)
            })?;
            let mut names = Vec::new();
            for f in files {
                names.extend(self.import_file(&f, imp.span)?);
            }
            match &imp.names {
                None => {
                    for n in names {
                        self.visible[idx].insert(n.clone(), n);
                    }
                }
                Some(wanted) => {
                    for (name, alias) in wanted {
                        if !names.contains(&name.name) {
                            let hint = crate::check::suggest_pub(&name.name, names.iter().map(|s| s.as_str()));
                            return Err(Diagnostic::new(
                                format!("`{}` has no component `{}`{hint}", imp.path, name.name),
                                name.span,
                            ));
                        }
                        let shown = alias.as_ref().unwrap_or(name);
                        self.visible[idx].insert(shown.name.clone(), name.name.clone());
                    }
                }
            }
        }
        let mut files = Files { dir, deps: &mut self.deps };
        for c in &mut doc.components {
            files.element(&mut c.body)?;
        }
        for p in &mut doc.previews {
            files.element(p)?;
        }
        if let Some(root) = &mut doc.root {
            files.element(root)?;
        }
        Ok(())
    }

    /// What `name`, written at byte `at`, means in that file (see `check::Resolve`).
    fn lookup(&self, at: u32, name: &str) -> Option<Option<String>> {
        let at = at as usize;
        let i = self.files.iter().position(|f| at >= f.start && at <= f.end)?;
        if let Some(real) = self.visible[i].get(name) {
            return Some(Some(real.clone()));
        }
        if self.auto.iter().any(|a| a == name) {
            return Some(Some(name.to_string()));
        }
        Some(None)
    }

    /// Compile every component of a root-less file inside a stand-in window.
    fn check_library(self, doc: ast::Document) -> Result<Compiled, Error> {
        let mut last = None;
        let names: Vec<String> = doc.components.iter().map(|c| c.name.name.clone()).collect();
        if names.is_empty() {
            return Err(plain_error(&self.files[0].name, "the file has no root element and no components".into()));
        }
        for name in names {
            let mut d = doc.clone();
            d.root = Some(preview_root(&self, &d, &name)?);
            let mut comps = self.components.clone();
            comps.append(&mut d.components);
            d.components = comps;
            d.enums.extend(self.enums.iter().cloned());
            d.models.extend(self.models.iter().cloned());
            d.stores.extend(self.stores.iter().cloned());
            last = Some(crate::check::compile_scoped(&d, &|at, n| self.lookup(at, n)).map_err(|e| self.render(&e))?);
        }
        let sources = self.sources();
        Ok(Compiled { program: last.unwrap(), deps: self.deps, sources })
    }

    /// `theme` declarations of all files -> IR (literal values only).
    fn themes(&self, entry: &ast::Document) -> Result<Vec<crate::ir::ThemeDef>, Error> {
        use crate::ir::{ThemeDef, ThemeValue};
        let mut out: Vec<ThemeDef> = Vec::new();
        for t in self.themes.iter().chain(entry.themes.iter()) {
            let fail = |msg: String, span: Span| Err(self.render(&Diagnostic::new(msg, span)));
            if weft_schema::THEMES.contains(&t.name.name.as_str()) || out.iter().any(|o| o.name == t.name.name) {
                return fail(format!("theme `{}` is already defined", t.name.name), t.name.span);
            }
            let base = &t.base.name;
            if !weft_schema::THEMES.contains(&base.as_str()) && !out.iter().any(|o| &o.name == base) {
                let names: Vec<&str> =
                    weft_schema::THEMES.iter().copied().chain(out.iter().map(|o| o.name.as_str())).collect();
                let hint = crate::check::suggest_pub(base, names.iter().copied());
                return fail(format!("unknown base theme `{base}`{hint}"), t.base.span);
            }
            let mut tokens = Vec::new();
            for (k, v) in &t.tokens {
                let Some((_, is_color)) = weft_schema::THEME_TOKENS.iter().find(|(n, _)| *n == k.name) else {
                    let hint = crate::check::suggest_pub(&k.name, weft_schema::THEME_TOKENS.iter().map(|(n, _)| *n));
                    return fail(format!("unknown theme token `{}`{hint}", k.name), k.span);
                };
                let value = match (&v.kind, is_color) {
                    (ExprKind::Color(c), true) => ThemeValue::Color(*c),
                    (ExprKind::Str(parts), true) => match parts.as_slice() {
                        [StrPart::Text(s)] => match crate::check::parse_color_str(s) {
                            Some(c) => ThemeValue::Color(c),
                            None => return fail(format!("`{s}` is not a color"), v.span),
                        },
                        _ => return fail("a theme color is a plain string such as \"#0f766e\"".into(), v.span),
                    },
                    (ExprKind::Int(n), false) => ThemeValue::Real(*n as f64),
                    (ExprKind::Real(n), false) => ThemeValue::Real(*n),
                    (_, true) => return fail(format!("`{}` takes a color such as \"#0f766e\"", k.name), v.span),
                    (_, false) => return fail(format!("`{}` takes a number", k.name), v.span),
                };
                tokens.push((k.name.clone(), value));
            }
            out.push(ThemeDef { name: t.name.name.clone(), base: base.clone(), tokens });
        }
        Ok(out)
    }

    fn finish(self, entry: ast::Document) -> Result<Compiled, Error> {
        let themes = self.themes(&entry)?;
        // `Icon { name: "serch" }`: unknown icon names are build errors.
        let mut bad = None;
        let mut els: Vec<&ast::Element> = entry.root.iter().collect();
        els.extend(entry.components.iter().map(|c| &c.body));
        els.extend(self.components.iter().map(|c| &c.body));
        for el in els {
            icon_names(el, &mut bad);
        }
        if let Some((name, span)) = bad {
            let hint = crate::check::suggest_pub(&name, weft_schema::ICONS.iter().map(|(n, _)| *n));
            return Err(self.render(&Diagnostic::new(format!("unknown icon `{name}`{hint}"), span)));
        }
        let mut doc = entry;
        let mut comps = self.components.clone();
        comps.append(&mut doc.components);
        doc.components = comps;
        doc.enums.extend(self.enums.iter().cloned());
        doc.models.extend(self.models.iter().cloned());
        doc.stores.extend(self.stores.iter().cloned());
        // `theme: Brand` / `theme: material` on the window: a bare theme name means that
        // name. An unknown theme is caught now, not at run time. A bare name that is not a
        // theme is left alone (it may be a string property) for `check` to resolve.
        let theme_names: Vec<&str> =
            weft_schema::THEMES.iter().copied().chain(themes.iter().map(|t| t.name.as_str())).collect();
        if let Some(root) = &mut doc.root {
            for m in &mut root.members {
                if let Member::Binding { path, value, .. } = m
                    && path.len() == 1
                    && path[0].name == "theme"
                {
                    if let ExprKind::Name(n) = &value.kind
                        && theme_names.contains(&n.as_str())
                    {
                        value.kind = ExprKind::Str(vec![StrPart::Text(n.clone())]);
                    }
                    if let ExprKind::Str(parts) = &value.kind
                        && let [StrPart::Text(name)] = parts.as_slice()
                        && !theme_names.contains(&name.as_str())
                    {
                        let hint = crate::check::suggest_pub(name, theme_names.iter().copied());
                        return Err(self.render(&Diagnostic::new(format!("unknown theme `{name}`{hint}"), value.span)));
                    }
                }
            }
        }
        match crate::check::compile_scoped(&doc, &|at, n| self.lookup(at, n)) {
            Ok(mut program) => {
                program.themes = themes;
                let sources = self.sources();
                Ok(Compiled { program, deps: self.deps, sources })
            }
            Err(d) => Err(self.render(&d)),
        }
    }
}

/// What `import "x"` brings in: `x.weft`, `x` itself, or a folder.
///
/// A folder `card/` with `card/card.weft` imports that file (one component per folder,
/// GetX style). Any other folder imports each `*.weft` in it and each `sub/sub.weft`.
fn import_targets(p: &Path) -> Option<Vec<PathBuf>> {
    let with_ext = p.with_extension("weft");
    if p.extension().is_none() && with_ext.is_file() {
        return Some(vec![with_ext]);
    }
    if p.is_file() {
        return Some(vec![p.to_path_buf()]);
    }
    if p.is_dir() {
        return Some(folder_files(p));
    }
    None
}

/// The text of a file; an error for what has no end, such as a device.
fn read(path: &Path) -> std::io::Result<String> {
    if std::fs::metadata(path)?.is_file() {
        std::fs::read_to_string(path)
    } else {
        Err(std::io::Error::other("not a file"))
    }
}

fn folder_files(dir: &Path) -> Vec<PathBuf> {
    files_in(dir, &mut HashSet::new())
}

/// `seen`: the folders so far. A link may lead back, and `import "/"` would read the whole disk.
fn files_in(dir: &Path, seen: &mut HashSet<PathBuf>) -> Vec<PathBuf> {
    const MOST: usize = 1000;
    if seen.len() >= MOST || !seen.insert(dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf())) {
        return Vec::new();
    }
    if let Some(name) = dir.file_name() {
        let own = dir.join(name).with_extension("weft");
        if own.is_file() {
            return vec![own];
        }
    }
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else { return out };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for e in entries {
        let fname = e.file_name().and_then(|s| s.to_str()).unwrap_or("");
        if e.is_file() && is_ui_file(fname) {
            out.push(e);
        } else if e.is_dir() {
            out.extend(files_in(&e, seen));
        }
    }
    out
}

/// `card.weft` is UI; `card.logic.weft` / `card.style.weft` are not imported as UI files.
fn is_ui_file(name: &str) -> bool {
    name.ends_with(".weft") && name.matches('.').count() == 1
}

/// Rewrites `file("path")` into the file's text.
struct Files<'a> {
    dir: Option<&'a Path>,
    deps: &'a mut Vec<PathBuf>,
}

impl Files<'_> {
    fn element(&mut self, el: &mut Element) -> Result<(), Diagnostic> {
        self.members(&mut el.members)
    }

    fn members(&mut self, ms: &mut [Member]) -> Result<(), Diagnostic> {
        for m in ms {
            match m {
                Member::Id(_) | Member::SignalDecl { .. } => {}
                Member::PropertyDecl { init, .. } => {
                    if let Some(e) = init {
                        self.expr(e)?;
                    }
                }
                Member::Binding { value, .. } => self.expr(value)?,
                Member::TwoWay { target, .. } => self.expr(target)?,
                Member::Animate { ms, .. } => self.expr(ms)?,
                Member::Lifecycle { ms, .. } => self.expr(ms)?,
                Member::Handler { body, .. } => self.stmts(body)?,
                Member::Child(el) => self.element(el)?,
                Member::If { cond, then, otherwise, .. } => {
                    self.expr(cond)?;
                    self.members(then)?;
                    self.members(otherwise)?;
                }
                Member::For { model, filter, body, .. } => {
                    self.expr(model)?;
                    if let Some(f) = filter {
                        self.expr(f)?;
                    }
                    self.members(body)?;
                }
                Member::Debug { body, .. } => self.members(body)?,
                Member::Platform { arms, otherwise, .. } => {
                    // Walk every arm (and the else): `file(...)` assets are resolved at load time,
                    // before the target is known, so each branch must be visited.
                    for arm in arms {
                        self.members(&mut arm.body)?;
                    }
                    self.members(otherwise)?;
                }
                Member::Assert { cond, msg, .. } => {
                    self.expr(cond)?;
                    if let Some(m) = msg {
                        self.expr(m)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn stmts(&mut self, ss: &mut [Stmt]) -> Result<(), Diagnostic> {
        for s in ss {
            match s {
                Stmt::Expr(e) => self.expr(e)?,
                Stmt::Assign { target, value, .. } => {
                    self.expr(target)?;
                    self.expr(value)?;
                }
                Stmt::If { cond, then, otherwise, .. } => {
                    self.expr(cond)?;
                    self.stmts(then)?;
                    self.stmts(otherwise)?;
                }
                Stmt::Return(e, _) => {
                    if let Some(e) = e {
                        self.expr(e)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn expr(&mut self, e: &mut Expr) -> Result<(), Diagnostic> {
        if let ExprKind::Call(callee, args) = &e.kind
            && matches!(&callee.kind, ExprKind::Name(n) if n == "file")
        {
            let rel = match args.as_slice() {
                [Expr { kind: ExprKind::Str(parts), .. }] => match parts.as_slice() {
                    [StrPart::Text(t)] => t.clone(),
                    [] => String::new(),
                    _ => return Err(Diagnostic::new("`file(...)` takes a plain path, without `{...}`", e.span)),
                },
                _ => {
                    return Err(Diagnostic::new(
                        "`file(...)` takes one path string, e.g. file(\"shaders/x.wgsl\")",
                        e.span,
                    ));
                }
            };
            let Some(dir) = self.dir else {
                return Err(Diagnostic::new("`file(...)` needs a file on disk (use `weft run file.weft`)", e.span));
            };
            let path = dir.join(&rel);
            let text = read(&path).map_err(|err| Diagnostic::new(format!("cannot read `{rel}`: {err}"), e.span))?;
            if !self.deps.contains(&path) {
                self.deps.push(path);
            }
            e.kind = ExprKind::Str(vec![StrPart::Text(text)]);
            return Ok(());
        }
        match &mut e.kind {
            ExprKind::Str(parts) => {
                for p in parts {
                    if let StrPart::Expr(x) = p {
                        self.expr(x)?;
                    }
                }
            }
            ExprKind::List(xs) => {
                for x in xs {
                    self.expr(x)?;
                }
            }
            ExprKind::Member(a, _) | ExprKind::Unary(_, a) => self.expr(a)?,
            ExprKind::Index(a, b) | ExprKind::Binary(_, a, b) => {
                self.expr(a)?;
                self.expr(b)?;
            }
            ExprKind::Call(f, args) => {
                self.expr(f)?;
                for a in args {
                    self.expr(a)?;
                }
            }
            ExprKind::Ternary(a, b, c) => {
                self.expr(a)?;
                self.expr(b)?;
                self.expr(c)?;
            }
            ExprKind::Object(fields) => {
                for (_, v) in fields {
                    self.expr(v)?;
                }
            }
            ExprKind::Switch { scrut, arms, default } => {
                self.expr(scrut)?;
                for arm in arms {
                    for k in &mut arm.keys {
                        self.expr(k)?;
                    }
                    self.expr(&mut arm.value)?;
                }
                if let Some(d) = default {
                    self.expr(d)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

fn new_loader() -> Loader {
    Loader {
        text: String::new(),
        files: Vec::new(),
        seen: HashSet::new(),
        deps: Vec::new(),
        components: Vec::new(),
        previews: Vec::new(),
        preview_variants: Vec::new(),
        themes: Vec::new(),
        enums: Vec::new(),
        models: Vec::new(),
        stores: Vec::new(),
        file_comps: HashMap::new(),
        visible: Vec::new(),
        auto: Vec::new(),
    }
}

fn plain_error(file: &str, message: String) -> Error {
    Error {
        file: file.into(),
        line: 1,
        col: 1,
        end_line: 1,
        end_col: 1,
        rendered: format!("error: {message}"),
        message,
    }
}

/// Compile source text named `name`. `dir` is the folder that `import` and `file(...)` are
/// relative to, and whose `components/` folder is imported automatically; with `None` imports
/// and `file(...)` are errors. Errors come back rendered (file:line:col).
pub fn compile_source(name: &str, src: &str, dir: Option<&Path>) -> Result<Compiled, String> {
    entry(name, src, dir, None, None).map_err(String::from)
}

/// Compile a `.weft` file with its imports. A `components/` folder next to it is imported
/// automatically, so components there can be used without `import`.
pub fn compile_file(path: &Path) -> Result<Compiled, String> {
    check(path, None, None).map_err(String::from)
}

/// Compile one component of a project on its own, inside a plain window (for previews).
/// `path` is any file of the project (its components and `components/` are in scope).
pub fn compile_component(path: &Path, component: &str) -> Result<Compiled, String> {
    check(path, None, Some(component)).map_err(String::from)
}

/// The general form, with a structured error: `text` replaces the file's contents on disk
/// (an editor's unsaved buffer), `component` compiles only that component (preview).
/// A file with no root element and no `component` is checked as a component library.
pub fn check(path: &Path, text: Option<&str>, component: Option<&str>) -> Result<Compiled, Error> {
    let name = path.display().to_string();
    let src = match text {
        Some(t) => t.to_string(),
        None => read(path).map_err(|e| plain_error(&name, format!("cannot read {name}: {e}")))?,
    };
    let dir =
        path.parent().map(|d| if d.as_os_str().is_empty() { Path::new(".") } else { d }).unwrap_or(Path::new("."));
    entry(&name, &src, Some(dir), Some(path), component)
}

/// `Window { title: "Card"; padding: 24; align: center; Card {} }`, or the component itself
/// when it already is a window.
fn preview_root(l: &Loader, doc: &ast::Document, name: &str) -> Result<Element, Error> {
    let all: Vec<&ast::Component> = l.components.iter().chain(doc.components.iter()).collect();
    let Some(comp) = all.iter().find(|c| c.name.name == name) else {
        let mut names: Vec<&str> = all.iter().map(|c| c.name.name.as_str()).collect();
        names.sort();
        let msg = format!("no component `{name}` in this project (have: {})", names.join(", "));
        return Err(plain_error(&l.files[0].name, msg));
    };
    let id = |n: &str| ast::Ident { name: n.into(), span: Span::default() };
    let lit = |k: ExprKind| Expr { kind: k, span: Span::default() };
    // `@preview` variants: show them all, each labelled, in a scrolling gallery.
    let variants: Vec<&ast::Preview> =
        l.preview_variants.iter().chain(doc.preview_variants.iter()).filter(|p| p.target.name == name).collect();
    if !variants.is_empty() && comp.body.kind.name != "Window" {
        return Ok(gallery(name, &variants));
    }
    // A `preview Name { ... }` block gives sample property values.
    let el = l.previews.iter().chain(doc.previews.iter()).find(|p| p.kind.name == name).cloned().unwrap_or(Element {
        kind: id(name),
        members: Vec::new(),
        span: Span::default(),
    });
    if comp.body.kind.name == "Window" {
        return Ok(el);
    }
    // Natural size in the preview window, unless the preview block says otherwise.
    let mut el = el;
    let has = |el: &Element, p: &str| {
        el.members.iter().any(|m| matches!(m, Member::Binding { path, .. } if path.len() == 1 && path[0].name == p))
    };
    if !has(&el, "grow") {
        el.members
            .insert(0, Member::Binding { path: vec![id("grow")], value: lit(ExprKind::Int(0)), span: Span::default() });
    }
    let set = |p: &str, v: ExprKind| Member::Binding { path: vec![id(p)], value: lit(v), span: Span::default() };
    Ok(Element {
        kind: id("Window"),
        members: vec![
            set("title", ExprKind::Str(vec![StrPart::Text(format!("{name} (preview)"))])),
            set("width", ExprKind::Int(560)),
            set("height", ExprKind::Int(400)),
            set("padding", ExprKind::Int(24)),
            set("align", ExprKind::Name("center".into())),
            set("justify", ExprKind::Name("center".into())),
            Member::Child(el),
        ],
        span: Span::default(),
    })
}

/// A scrolling gallery window showing every `@preview` variant of `name`, each with a label
/// above the instance. `each k in [..]` expands to one card per value.
fn gallery(name: &str, variants: &[&ast::Preview]) -> Element {
    let id = |n: &str| ast::Ident { name: n.into(), span: Span::default() };
    let lit = |k: ExprKind| Expr { kind: k, span: Span::default() };
    let bind = |path: Vec<ast::Ident>, v: ExprKind| Member::Binding { path, value: lit(v), span: Span::default() };
    let bindv = |path: Vec<ast::Ident>, v: Expr| Member::Binding { path, value: v, span: Span::default() };
    let str_lit = |s: String| ExprKind::Str(vec![StrPart::Text(s)]);

    let mut cards: Vec<Member> = Vec::new();
    let mut n = 0;
    for p in variants {
        // `each k in [a, b]` → one row per value; otherwise a single row.
        let rows: Vec<(String, Vec<(ast::Ident, Expr)>)> = match &p.each {
            Some((key, vals)) => vals
                .iter()
                .map(|v| {
                    let mut params = p.params.clone();
                    params.push((key.clone(), v.clone()));
                    (preview_label(p, Some(v)), params)
                })
                .collect(),
            None => vec![(preview_label(p, None), p.params.clone())],
        };
        for (label, params) in rows {
            n += 1;
            let label = if label.is_empty() { format!("{name} {n}") } else { label };
            let instance = Element {
                kind: id(name),
                members: params.into_iter().map(|(k, v)| bindv(vec![k], v)).collect(),
                span: Span::default(),
            };
            let caption = Element {
                kind: id("Text"),
                members: vec![
                    bind(vec![id("text")], str_lit(label)),
                    bind(vec![id("font"), id("size")], ExprKind::Int(13)),
                    bind(vec![id("color")], str_lit("#6b7280".into())),
                ],
                span: Span::default(),
            };
            let card = Element {
                kind: id("Column"),
                members: vec![
                    bind(vec![id("spacing")], ExprKind::Int(8)),
                    Member::Child(caption),
                    Member::Child(instance),
                ],
                span: Span::default(),
            };
            cards.push(Member::Child(card));
        }
    }
    let mut col_members = vec![bind(vec![id("spacing")], ExprKind::Int(24))];
    col_members.extend(cards);
    let col = Element { kind: id("Column"), members: col_members, span: Span::default() };
    let scroll = Element { kind: id("ScrollView"), members: vec![Member::Child(col)], span: Span::default() };
    Element {
        kind: id("Window"),
        members: vec![
            bind(vec![id("title")], str_lit(format!("{name} — previews"))),
            bind(vec![id("width")], ExprKind::Int(560)),
            bind(vec![id("height")], ExprKind::Int(640)),
            bind(vec![id("padding")], ExprKind::Int(24)),
            Member::Child(scroll),
        ],
        span: Span::default(),
    }
}

/// A short label for a preview card: the variant's name, the `each` value, or both.
fn preview_label(p: &ast::Preview, each_val: Option<&Expr>) -> String {
    let base = p.name.clone().unwrap_or_default();
    match each_val {
        Some(v) => {
            let vs = expr_label(v);
            if base.is_empty() { vs } else { format!("{base}: {vs}") }
        }
        None => base,
    }
}

fn expr_label(e: &Expr) -> String {
    match &e.kind {
        ExprKind::Str(parts) => parts
            .iter()
            .map(|p| match p {
                StrPart::Text(s) => s.clone(),
                StrPart::Expr(_) => String::new(),
            })
            .collect(),
        ExprKind::Int(n) => n.to_string(),
        ExprKind::Real(n) => n.to_string(),
        ExprKind::Bool(b) => b.to_string(),
        ExprKind::Name(n) => n.clone(),
        _ => String::new(),
    }
}

fn entry(
    name: &str,
    src: &str,
    dir: Option<&Path>,
    path: Option<&Path>,
    preview: Option<&str>,
) -> Result<Compiled, Error> {
    let mut l = new_loader();
    if let Some(path) = path {
        l.seen.insert(path.canonicalize().unwrap_or_else(|_| path.to_path_buf()));
        l.deps.push(path.to_path_buf());
    }
    let mut doc = l.add(name.to_string(), src).map_err(|d| l.render(&d))?;
    if let Some(dir) = dir {
        // `components/` next to the file, or the one this file is inside of
        // (so components/card/card.weft can use the other components too).
        let inside = dir.ancestors().take(8).find(|a| a.file_name().is_some_and(|n| n == "components"));
        let auto = inside.map(Path::to_path_buf).unwrap_or_else(|| dir.join("components"));
        if auto.is_dir() {
            for f in folder_files(&auto) {
                let names = l.import_file(&f, Span::default()).map_err(|d| l.render(&d))?;
                l.auto.extend(names);
            }
        }
    }
    l.resolve(&mut doc, dir, 0).map_err(|d| l.render(&d))?;
    if let Some(name) = preview {
        doc.root = Some(preview_root(&l, &doc, name)?);
    } else if doc.root.is_none() && path.is_some() {
        // A file of components only (e.g. components/card/card.weft): check each component.
        return l.check_library(doc);
    }
    l.finish(doc)
}

/// First `Icon { name: "..." }` whose literal name is not a built-in icon.
fn icon_names(el: &ast::Element, bad: &mut Option<(String, weft_syntax::Span)>) {
    fn members(el_kind: &str, ms: &[Member], bad: &mut Option<(String, weft_syntax::Span)>) {
        for m in ms {
            match m {
                Member::Binding { path, value, .. }
                    if el_kind == "Icon" && path.len() == 1 && path[0].name == "name" && bad.is_none() =>
                {
                    if let ExprKind::Str(parts) = &value.kind
                        && let [StrPart::Text(name)] = parts.as_slice()
                        && !weft_schema::ICONS.iter().any(|(n, _)| n == name)
                    {
                        *bad = Some((name.clone(), value.span));
                    }
                }
                Member::Child(c) => icon_names(c, bad),
                Member::If { then, otherwise, .. } => {
                    members(el_kind, then, bad);
                    members(el_kind, otherwise, bad);
                }
                Member::For { body, .. } => members(el_kind, body, bad),
                Member::Debug { body, .. } => members(el_kind, body, bad),
                _ => {}
            }
        }
    }
    members(&el.kind.name, &el.members, bad);
}
