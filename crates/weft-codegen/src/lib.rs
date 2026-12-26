//! Rust code generator. The output builds the same `weft_runtime` tree the interpreter builds,
//! but every binding and handler is compiled Rust (no expression interpreter at run time).
//!
//! Generated code refers to the runtime as `::weft::__rt`.

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write;

use weft_compiler::ir::*;

/// Compile `.weft` source into Rust source defining `pub struct <name>`.
pub fn generate_str(name: &str, file: &str, src: &str) -> Result<String, String> {
    let prog = weft_compiler::compile_str(src).map_err(|d| weft_compiler::SourceFile::new(file, src).render(&d))?;
    Ok(generate(name, &prog))
}

/// Compile a `.weft` file with its imports and `file(...)` assets. Returns the Rust source and
/// every file it was built from (so the caller can make cargo rebuild when one changes).
pub fn generate_file(name: &str, path: &std::path::Path) -> Result<(String, Vec<std::path::PathBuf>), String> {
    let c = weft_compiler::compile_file(path)?;
    Ok((generate(name, &c.program), c.deps))
}

/// Like `generate_str`, with `import` and `file(...)` relative to `dir`.
pub fn generate_in(
    name: &str,
    file: &str,
    src: &str,
    dir: &std::path::Path,
) -> Result<(String, Vec<std::path::PathBuf>), String> {
    let c = weft_compiler::compile_source(file, src, Some(dir))?;
    Ok((generate(name, &c.program), c.deps))
}

/// A signal of the root as Rust code sees it.
pub struct Signal {
    /// The name in `.weft`.
    pub name: String,
    /// The name of its Rust function, and of `on_...` without `on_`.
    pub method: String,
    /// Names and types of its parameters.
    pub params: Vec<(String, String)>,
}

/// A UI without `new()`, which the caller writes from `signals`.
pub struct App {
    pub code: String,
    pub deps: Vec<std::path::PathBuf>,
    pub signals: Vec<Signal>,
}

/// Like `generate_file`, for `#[weft::app]`. With `own`, the struct has a second field: `own`, an
/// `Rc` of the type of that name, which holds what the program itself keeps in the UI.
pub fn generate_app(name: &str, path: &std::path::Path, own: Option<&str>) -> Result<App, String> {
    let c = weft_compiler::compile_file(path)?;
    let prog = &c.program;
    let signal = |s: &CustomSignal| Signal {
        name: s.name.clone(),
        method: snake(&s.name),
        params: s.params.iter().map(|(n, t)| (rust_name(&snake(n)), rust_type(t, name))).collect(),
    };
    let signals = prog.node(prog.root).custom_signals.iter().map(signal).collect();
    Ok(App { code: generate_with(name, prog, New::ByCaller { own }), deps: c.deps, signals })
}

pub fn generate(name: &str, prog: &Program) -> String {
    generate_with(name, prog, New::Simple)
}

/// Who writes `new()`.
enum New<'a> {
    Simple,
    ByCaller { own: Option<&'a str> },
}

fn generate_with(name: &str, prog: &Program, new: New) -> String {
    let mut g = Gen { prog, out: String::new(), slots: HashMap::new() };
    let root = prog.root;
    let mut body = String::new();
    // `theme Name: base { ... }` declarations
    for t in &prog.themes {
        let toks: Vec<String> = t
            .tokens
            .iter()
            .map(|(k, v)| match v {
                ThemeValue::Color(c) => format!("({k:?}, w::theme::TokenValue::Color({c:#010x}))"),
                ThemeValue::Real(r) => format!("({k:?}, w::theme::TokenValue::Real({r:?}f32))"),
            })
            .collect();
        body += &format!("        w::theme::register({:?}, {:?}, &[{}]);\n", t.name, t.base, toks.join(", "));
    }
    // Global `store` singletons: create and wire them before the root so `Store.prop` references
    // resolve. They are not added to the tree; the root keeps them.
    for &sid in &prog.stores {
        body += &g.create_node(sid);
        body += &g.wire_tree(sid);
    }
    // create root + static subtree
    body += &g.create_node(root);
    body += &g.wire_tree(root);
    for sid in &prog.stores {
        let _ = writeln!(body, "        n{root}.keep(n{sid}.clone());");
    }
    let root_ir = prog.node(root);
    // Handlers do not keep `own` alive: it is dropped with the UI struct, when `run` returns.
    let (own_field, own_weak, own_up, own_init) = match new {
        New::ByCaller { own: Some(ty) } => (
            format!("    own: ::std::rc::Rc<{ty}>,\n"),
            "let own = ::std::rc::Rc::downgrade(&self.own); ",
            " && let Some(own) = own.upgrade()",
            ", own",
        ),
        _ => (String::new(), "", "", ""),
    };

    let mut api = String::new();
    let mut models: Vec<&T> = Vec::new();
    for p in &root_ir.custom_props {
        find_models(&p.ty, &mut models);
        let n = &p.name;
        let f = snake(n);
        let get = rust_name(&f);
        let _ = match &p.ty {
            T::List(of) => {
                let rt = rust_type(of, name);
                writeln!(
                    api,
                    "    /// Property `{n}`, a list to read and change.\n    pub fn {get}(&self) -> ::weft::List<{rt}> {{ ::weft::List::new(self.root.prop({n:?}).unwrap()) }}\n    pub fn set_{f}(&self, v: impl ::weft::__rt::list::IntoList<{rt}>) {{ self.root.prop({n:?}).unwrap().set(v.into_list()); ::weft::__rt::flush(); }}"
                )
            }
            ty => {
                let rt = rust_type(ty, name);
                writeln!(
                    api,
                    "    /// Property `{n}`.\n    pub fn {get}(&self) -> {rt} {{ ::weft::__rt::list::Item::from_value(&self.root.prop({n:?}).unwrap().get_untracked()) }}\n    pub fn set_{f}(&self, v: impl Into<{rt}>) {{ let v: {rt} = v.into(); self.root.prop({n:?}).unwrap().set(::weft::__rt::list::Item::into_value(v)); ::weft::__rt::flush(); }}"
                )
            }
        };
    }
    for s in &root_ir.custom_signals {
        let snake = snake(&s.name);
        let mut params = String::new();
        let mut args = String::new();
        for (i, (_, t)) in s.params.iter().enumerate() {
            find_models(t, &mut models);
            let _ = write!(params, ", {}", rust_type(t, name));
            let _ = write!(args, ", ::weft::__rt::list::Item::from_value(a.get({i}).unwrap_or(&::weft::Value::Void))");
        }
        let _ = writeln!(
            api,
            "    /// Handle signal `{n}`.\n    pub fn on_{snake}(&self, f: impl Fn(&Self{params}) + 'static) {{ let me = ::std::rc::Rc::downgrade(&self.root); {own_weak}self.root.on({n:?}, move |a: &[::weft::__rt::Value]| {{ let _ = a; if let Some(root) = me.upgrade(){own_up} {{ f(&Self {{ root{own_init} }}{args}) }} }}); }}\n    /// Emit signal `{n}`.\n    pub fn emit_{snake}(&self, args: &[::weft::__rt::Value]) {{ self.root.emit({n:?}, args); ::weft::__rt::flush(); }}",
            n = s.name
        );
    }

    let (new, default) = match new {
        New::Simple => (
            "    pub fn new() -> Self {\n        Self { root: Self::build() }\n    }\n\n",
            format!("\n\nimpl Default for {name} {{\n    fn default() -> Self {{\n        Self::new()\n    }}\n}}"),
        ),
        New::ByCaller { .. } => ("", String::new()),
    };
    for m in &models {
        g.out += &model_struct(m, name);
    }
    let _ = writeln!(
        g.out,
        "/// UI generated by weft from `.weft` source.\n#[derive(Clone)]\npub struct {name} {{\n    root: ::weft::__rt::NodeRc,\n{own_field}}}\n\n\
         impl {name} {{\n{new}\
         #[allow(unused_variables, unused_mut, clippy::all)]\n    fn build() -> ::weft::__rt::NodeRc {{\n        use ::weft::__rt as w;\n{body}        w::flush();\n        n{root}\n    }}\n\n\
             /// The root element (for direct access to any property or child).\n    pub fn root(&self) -> &::weft::__rt::NodeRc {{\n        &self.root\n    }}\n\n\
             /// Open a window and run until it is closed.\n    pub fn run(self) {{\n        ::weft::run(self.root.clone());\n        ::weft::__keep(self);\n    }}\n{api}}}{default}"
    );
    g.out
}

/// The Rust expression for a type's default value (used for a custom property with no initializer).
fn type_default(t: &T) -> String {
    match t {
        T::Int => "w::Value::Int(0)".into(),
        T::Real => "w::Value::Real(0.0)".into(),
        T::Bool => "w::Value::Bool(false)".into(),
        T::String => "w::Value::str(\"\")".into(),
        T::Color => "w::Value::Color(0)".into(),
        T::Enum(v) => format!("w::Value::Enum({:?})", v[0]),
        T::Map(_) => "w::ops::map(Vec::new())".into(),
        T::Model(_, fields) => {
            let pairs: Vec<String> =
                fields.iter().map(|(n, ft)| format!("({n:?}.into(), {})", type_default(ft))).collect();
            format!("w::ops::map(vec![{}])", pairs.join(", "))
        }
        T::List(_) | T::Void => "w::ops::list(Vec::new())".into(),
    }
}

/// The Rust type that stands for `t` in the API of the UI struct `app`.
fn rust_type(t: &T, app: &str) -> String {
    match t {
        T::Int => "i64".into(),
        T::Real => "f64".into(),
        T::Bool => "bool".into(),
        T::String | T::Enum(_) => "String".into(),
        T::Color => "u32".into(),
        T::List(of) => format!("Vec<{}>", rust_type(of, app)),
        T::Model(model, _) => format!("{app}{model}"),
        T::Map(_) | T::Void => "::weft::Value".into(),
    }
}

/// Collect the models that `t` is made of.
fn find_models<'t>(t: &'t T, found: &mut Vec<&'t T>) {
    match t {
        T::List(of) => find_models(of, found),
        T::Model(_, fields) if !found.contains(&t) => {
            found.push(t);
            fields.iter().for_each(|(_, f)| find_models(f, found));
        }
        _ => {}
    }
}

/// A `model` as a Rust struct. The name starts with `app`, so UIs that share a model do not clash.
fn model_struct(model: &T, app: &str) -> String {
    let T::Model(name, fields) = model else { return String::new() };
    let ty = rust_type(model, app);
    let (mut decl, mut from, mut into) = (String::new(), String::new(), String::new());
    for (n, t) in fields.iter() {
        let f = rust_name(&snake(n));
        let _ = writeln!(decl, "    pub {f}: {},", rust_type(t, app));
        let _ = write!(from, "{f}: ::weft::__rt::list::Item::from_value(&v.get_key({n:?})), ");
        let _ = write!(into, "({n:?}.into(), ::weft::__rt::list::Item::into_value(self.{f})), ");
    }
    format!(
        "/// Model `{name}`.\n#[derive(Clone, Debug, Default, PartialEq)]\npub struct {ty} {{\n{decl}}}\n\n\
         impl ::weft::__rt::list::Item for {ty} {{\n    fn from_value(v: &::weft::Value) -> Self {{ Self {{ {from}}} }}\n    fn into_value(self) -> ::weft::Value {{ ::weft::__rt::ops::map(vec![{into}]) }}\n}}\n\n\
         impl From<::weft::Value> for {ty} {{\n    fn from(v: ::weft::Value) -> Self {{ ::weft::__rt::list::Item::from_value(&v) }}\n}}\n\n"
    )
}

/// `s` as a Rust identifier, also when it is a keyword.
fn rust_name(s: &str) -> String {
    const KEYWORDS: &[&str] = &[
        "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "do", "dyn", "else", "enum",
        "extern", "false", "final", "fn", "for", "gen", "if", "impl", "in", "let", "loop", "macro", "match", "mod",
        "move", "mut", "override", "priv", "pub", "ref", "return", "static", "struct", "trait", "true", "try", "type",
        "typeof", "unsafe", "unsized", "use", "virtual", "where", "while", "yield",
    ];
    match s {
        "self" | "super" | "crate" | "_" => format!("{s}_"),
        _ if KEYWORDS.contains(&s) => format!("r#{s}"),
        _ => s.into(),
    }
}

fn snake(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_uppercase() {
            out.push('_');
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

struct Gen<'p> {
    prog: &'p Program,
    out: String,
    /// `if`/`for` child (by address) -> slot number, assigned in creation order.
    slots: HashMap<usize, usize>,
}

/// Node and local variables referenced by an IR fragment.
#[derive(Default)]
struct Refs {
    nodes: BTreeSet<NodeId>,
    locals: BTreeSet<LocalId>,
}

impl Refs {
    fn expr(&mut self, e: &Expr) {
        match e {
            Expr::Const(_) => {}
            Expr::List(v) | Expr::Concat(v) | Expr::Call(_, v) => v.iter().for_each(|x| self.expr(x)),
            Expr::Map(pairs) => pairs.iter().for_each(|(_, x)| self.expr(x)),
            Expr::Prop(n, _) => {
                self.nodes.insert(*n);
            }
            Expr::Local(l) => {
                self.locals.insert(*l);
            }
            Expr::ToReal(x) | Expr::ParseColor(x) | Expr::Unary(_, x) | Expr::Len(x) => self.expr(x),
            Expr::Binary(_, _, a, b) | Expr::Index(a, b) => {
                self.expr(a);
                self.expr(b)
            }
            Expr::Ternary(c, a, b) => {
                self.expr(c);
                self.expr(a);
                self.expr(b)
            }
            Expr::Emit(n, _, v) => {
                self.nodes.insert(*n);
                v.iter().for_each(|x| self.expr(x))
            }
        }
    }
    fn stmts(&mut self, s: &[Stmt]) {
        for s in s {
            match s {
                Stmt::Expr(e) => self.expr(e),
                Stmt::Return => {}
                Stmt::If { cond, then, otherwise } => {
                    self.expr(cond);
                    self.stmts(then);
                    self.stmts(otherwise);
                }
                Stmt::Assign { node, value, .. } => {
                    self.nodes.insert(*node);
                    self.expr(value);
                }
            }
        }
    }
    /// Everything a subtree's bindings/handlers/children use.
    fn node(&mut self, p: &Program, id: NodeId) {
        let n = p.node(id);
        self.nodes.insert(id);
        for (_, e) in &n.bindings {
            self.expr(e);
        }
        for (_, t, _) in &n.two_way {
            self.nodes.insert(*t);
        }
        for h in &n.handlers {
            self.stmts(&h.body);
        }
        self.children(p, &n.children);
    }
    fn children(&mut self, p: &Program, cs: &[Child]) {
        for c in cs {
            match c {
                Child::Node(id) => self.node(p, *id),
                Child::If { cond, then, otherwise } => {
                    self.expr(cond);
                    self.children(p, then);
                    self.children(p, otherwise);
                }
                Child::For { model, filter, body, .. } => {
                    self.expr(model);
                    filter.iter().for_each(|f| self.expr(f));
                    self.children(p, body);
                }
                Child::Slot => {}
            }
        }
    }
}

/// Nodes and locals created inside a list of children (not visible outside).
fn defined(p: &Program, cs: &[Child], out: &mut Refs) {
    for c in cs {
        match c {
            Child::Node(id) => {
                out.nodes.insert(*id);
                // parameters of handlers live inside their closures
                out.locals.extend(p.node(*id).handlers.iter().flat_map(|h| h.params.iter().copied()));
                defined(p, &p.node(*id).children, out);
            }
            Child::If { then, otherwise, .. } => {
                defined(p, then, out);
                defined(p, otherwise, out);
            }
            Child::For { item, index, body, .. } => {
                out.locals.insert(*item);
                if let Some(i) = index {
                    out.locals.insert(*i);
                }
                defined(p, body, out);
            }
            Child::Slot => {}
        }
    }
}

/// What a closure captures. Elements are captured weakly, or the tree would hold itself: a closure
/// belongs to an element of the same tree. `upgrades` goes first in the closure.
fn captures(r: &Refs, skip: &Refs) -> String {
    let mut s = String::new();
    for n in r.nodes.difference(&skip.nodes) {
        let _ = write!(s, "let n{n} = ::std::rc::Rc::downgrade(&n{n}); ");
    }
    for l in r.locals.difference(&skip.locals) {
        let _ = write!(s, "let l{l} = l{l}.clone(); ");
    }
    s
}

/// The elements of `captures` again; if the UI is already gone, the closure returns `none`.
fn upgrades(r: &Refs, skip: &Refs, none: &str) -> String {
    let mut s = String::new();
    for n in r.nodes.difference(&skip.nodes) {
        let _ = write!(s, "let Some(n{n}) = n{n}.upgrade() else {{ return {none} }}; ");
    }
    s
}

/// What a binding gives when the UI is gone.
const NONE: &str = "Default::default()";

fn lit(c: &Const) -> String {
    match c {
        Const::Int(v) => format!("w::Value::Int({v})"),
        Const::Real(v) => format!("w::Value::Real({v:?})"),
        Const::Bool(v) => format!("w::Value::Bool({v})"),
        Const::Str(s) => format!("w::Value::str({s:?})"),
        Const::Color(c) => format!("w::Value::Color({c:#010x})"),
        Const::Enum(e) => format!("w::Value::Enum({e:?})"),
    }
}

impl Gen<'_> {
    /// `let nX = Node::with_id(...)`, user props, static children (recursively), dynamic slots.
    fn create_node(&mut self, id: NodeId) -> String {
        let n = self.prog.node(id);
        let mut s = format!(
            "        let n{id} = w::Node::with_id(w::schema::element({:?}).unwrap(), {:?}, {});\n",
            n.kind,
            n.written_as,
            match &n.id_name {
                Some(i) => format!("Some({i:?}.to_string())"),
                None => "None".into(),
            }
        );
        if n.kind == "FileDialog" {
            s += "        w::dialogs::use_system();\n";
        }
        for p in &n.custom_props {
            let init = type_default(&p.ty);
            let _ = writeln!(s, "        n{id}.add_prop({:?}, {init});", p.name);
        }
        s += &self.create_children(&format!("n{id}"), &n.children);
        s
    }

    fn create_children(&mut self, parent: &str, cs: &[Child]) -> String {
        let mut s = String::new();
        for c in cs {
            match c {
                Child::Node(cid) => {
                    s += &self.create_node(*cid);
                    let _ = writeln!(s, "        {parent}.add_child(n{cid}.clone());");
                }
                Child::If { .. } | Child::For { .. } => {
                    // Slot variables are numbered by position; wiring uses the same numbering.
                    let k = self.slot_id(c);
                    let _ = writeln!(
                        s,
                        "        let s{k}: w::Prop<w::NodeList> = w::Prop::new(w::NodeList::default());\n        {parent}.add_dynamic(s{k}.clone());"
                    );
                }
                Child::Slot => {}
            }
        }
        s
    }

    fn slot_id(&mut self, c: &Child) -> usize {
        let next = self.slots.len();
        *self.slots.entry(c as *const Child as usize).or_insert(next)
    }

    /// Bindings, links and handlers for a node and its static subtree; binds dynamic slots.
    fn wire_tree(&mut self, id: NodeId) -> String {
        let n = self.prog.node(id);
        let mut s = String::new();
        for (name, e) in &n.bindings {
            match e {
                Expr::Const(c) => {
                    let _ = writeln!(s, "        n{id}.prop({name:?}).unwrap().set({});", lit(c));
                }
                _ => {
                    let mut r = Refs::default();
                    r.expr(e);
                    let _ = writeln!(
                        s,
                        "        {{ let p = n{id}.prop({name:?}).unwrap(); {}p.bind(move || {{ {}{} }}); }}",
                        captures(&r, &Refs::default()),
                        upgrades(&r, &Refs::default(), NONE),
                        self.expr(e)
                    );
                }
            }
        }
        for (name, tn, tp) in &n.two_way {
            let _ = writeln!(s, "        n{id}.prop({name:?}).unwrap().link(&n{tn}.prop({tp:?}).unwrap());");
        }
        for (prop, ms, easing) in &n.animations {
            let _ = writeln!(s, "        n{id}.add_animation({prop:?}, {ms}, {easing:?});");
        }
        if let Some((kind, ms, easing)) = &n.enter {
            let _ = writeln!(s, "        n{id}.set_enter({ms}, {easing:?}, {kind:?});");
        }
        if let Some((kind, ms, easing)) = &n.exit {
            let _ = writeln!(s, "        n{id}.set_exit({ms}, {easing:?}, {kind:?});");
        }
        for cp in n.custom_props.iter().filter(|p| p.persist) {
            let _ = writeln!(s, "        n{id}.add_persist({:?});", cp.name);
        }
        let def_has_signal = |sig: &str| n.custom_signals.iter().any(|c| c.name == sig);
        for h in &n.handlers {
            let mut r = Refs::default();
            r.stmts(&h.body);
            let mut params = String::new();
            for (i, l) in h.params.iter().enumerate() {
                let _ = write!(params, "let l{l} = w::Prop::new(a.get({i}).cloned().unwrap_or_default()); ");
            }
            let mut skip = Refs::default();
            skip.locals.extend(h.params.iter().copied());
            let body = self.stmts(&h.body);
            let changed_prop = h.signal.strip_suffix("Changed").filter(|_| !def_has_signal(&h.signal));
            match changed_prop {
                Some(prop) if !is_builtin_signal(n.kind, &h.signal) => {
                    let _ = writeln!(
                        s,
                        "        {{ let target = n{id}.prop({prop:?}).unwrap(); {}target.on_change(move || {{ {}{body} }}); }}",
                        captures(&r, &skip),
                        upgrades(&r, &skip, "")
                    );
                }
                _ => {
                    let _ = writeln!(
                        s,
                        "        {{ let target = n{id}.clone(); {}target.on({:?}, move |a: &[w::Value]| {{ let _ = a; {}{params}{body} }}); }}",
                        captures(&r, &skip),
                        h.signal,
                        upgrades(&r, &skip, "")
                    );
                }
            }
        }
        // `onReady`: fire once, right after this node is wired.
        if n.handlers.iter().any(|h| h.signal == "ready") {
            let _ = writeln!(s, "        n{id}.emit(\"ready\", &[]);");
        }
        for c in &n.children {
            s += &self.wire_child(Some(id), c);
        }
        s
    }

    fn wire_child(&mut self, parent: Option<NodeId>, c: &Child) -> String {
        let pvar = parent.map_or("h".to_string(), |p| format!("n{p}"));
        match c {
            Child::Node(cid) => self.wire_tree(*cid),
            Child::If { cond, then, otherwise } => {
                let k = self.slot_id(c);
                let mut r = Refs::default();
                r.expr(cond);
                r.children(self.prog, then);
                r.children(self.prog, otherwise);
                let mut skip = Refs::default();
                defined(self.prog, then, &mut skip);
                defined(self.prog, otherwise, &mut skip);
                let a = self.template(then);
                let b = self.template(otherwise);
                format!(
                    "        {{ let par = ::std::rc::Rc::downgrade(&{pvar}); {}let cache: ::std::rc::Rc<::std::cell::RefCell<[Option<w::NodeRc>; 2]>> = Default::default();\n          s{k}.bind(move || {{ {}let which = if ({}).as_bool() {{ 0 }} else {{ 1 }}; let built = cache.borrow()[which].clone();\n            let body = built.unwrap_or_else(|| {{ let b: w::NodeRc = w::untracked(|| if which == 0 {{ {a} }} else {{ {b} }}); cache.borrow_mut()[which] = Some(b.clone()); b }});\n            w::NodeList(::std::rc::Rc::new(body.body(&par))) }}); }}\n",
                    captures(&r, &skip),
                    upgrades(&r, &skip, NONE),
                    self.expr(cond)
                )
            }
            Child::For { model, item, index, filter, body } => {
                let k = self.slot_id(c);
                let mut r = Refs::default();
                r.expr(model);
                if let Some(f) = filter {
                    r.expr(f);
                }
                r.children(self.prog, body);
                let mut skip = Refs::default();
                defined(self.prog, body, &mut skip);
                skip.locals.insert(*item);
                skip.locals.extend(*index);
                let t = self.template(body);
                let ix = match index {
                    Some(i) => format!("let l{i} = xp.clone();"),
                    None => String::new(),
                };
                if parent.is_some_and(|p| self.prog.lazy_rows(p)) {
                    let mut m = Refs::default();
                    m.expr(model);
                    let mut b = Refs::default();
                    b.children(self.prog, body);
                    return format!(
                        "        {{ let model = {{ {}move || {{ {}{} }} }}; let make = {{ {}move |ip: w::Prop<w::Value>, xp: w::Prop<w::Value>| -> w::NodeRc {{ {}let l{item} = ip.clone(); {ix}\n          {t} }} }};\n          w::lazy::bind_rows(&{pvar}, &s{k}, model, make); }}\n",
                        captures(&m, &Refs::default()),
                        upgrades(&m, &Refs::default(), NONE),
                        self.expr(model),
                        captures(&b, &skip),
                        upgrades(&b, &skip, "w::Node::new(w::schema::element(\"Column\").unwrap(), \"_\")"),
                    );
                }
                // Flatten all instances, or only those whose filter holds. The filter reads the
                // loop locals, so bind them from each instance's item/index props.
                let flatten = match filter {
                    Some(f) => {
                        let ixf = match index {
                            Some(i) => format!("let l{i} = xp.clone();"),
                            None => "let _ = xp;".to_string(),
                        };
                        format!(
                            "inst.iter().filter(|(ip, xp, _)| {{ let l{item} = ip.clone(); {ixf} ({}).as_bool() }}).flat_map(|(_, _, l)| l.body(&par)).collect()",
                            self.expr(f)
                        )
                    }
                    None => "inst.iter().flat_map(|(_, _, l)| l.body(&par)).collect()".to_string(),
                };
                format!(
                    "        {{ let par = ::std::rc::Rc::downgrade(&{pvar}); {}let inst: ::std::rc::Rc<::std::cell::RefCell<Vec<(w::Prop<w::Value>, w::Prop<w::Value>, w::NodeRc)>>> = Default::default();\n          s{k}.bind(move || {{ {}let items = w::ops::items(&{}); w::untracked(|| {{ let mut inst = inst.borrow_mut(); inst.truncate(items.len());\n            for (i, v) in items.iter().enumerate() {{ if let Some((ip, xp, _)) = inst.get(i) {{ ip.set(v.clone()); xp.set(w::Value::Int(i as i64)); continue; }}\n              if w::node::crowded() {{ break; }}\n              let ip = w::Prop::new(v.clone()); let xp = w::Prop::new(w::Value::Int(i as i64)); let l{item} = ip.clone(); {ix}\n              let body: w::NodeRc = {t};\n              inst.push((ip, xp, body)); }} }});\n            let inst = inst.borrow(); w::NodeList(::std::rc::Rc::new({flatten})) }}); }}\n",
                    captures(&r, &skip),
                    upgrades(&r, &skip, NONE),
                    self.expr(model)
                )
            }
            Child::Slot => String::new(),
        }
    }

    /// Code (an expression of type NodeRc) that creates and wires the body of an `if`/`for` in a holder.
    fn template(&mut self, cs: &[Child]) -> String {
        let mut s = String::from("{ let h = w::Node::new(w::schema::element(\"Column\").unwrap(), \"_\");\n");
        s += &self.create_children("h", cs);
        for c in cs {
            s += &self.wire_child(None, c);
        }
        s += "h }";
        s
    }

    fn stmts(&mut self, body: &[Stmt]) -> String {
        let mut s = String::new();
        for st in body {
            match st {
                Stmt::Expr(e) => {
                    let _ = write!(s, "let _ = {}; ", self.expr(e));
                }
                Stmt::Return => s += "return; ",
                Stmt::If { cond, then, otherwise } => {
                    let _ = write!(
                        s,
                        "if {} {{ {} }} else {{ {} }} ",
                        self.boolean(cond),
                        self.stmts(then),
                        self.stmts(otherwise)
                    );
                }
                Stmt::Assign { node, prop, op, ty, value } => {
                    let v = self.expr(value);
                    let new = match op {
                        AssignOp::Set => "v".to_string(),
                        _ if *ty == T::String => "w::Value::str(format!(\"{}{}\", p.get_untracked(), v))".into(),
                        _ => {
                            let c = match op {
                                AssignOp::Add => '+',
                                AssignOp::Sub => '-',
                                AssignOp::Mul => '*',
                                _ => '/',
                            };
                            format!("w::ops::num({c:?}, {}, &p.get_untracked(), &v)", *ty == T::Int)
                        }
                    };
                    let _ = write!(
                        s,
                        "{{ let p = n{node}.prop({prop:?}).unwrap(); let v = {v}; w::ops::assign(&p, {new}); }} "
                    );
                }
            }
        }
        s
    }

    /// Native f64 code for a numeric expression (avoids boxing intermediate results).
    fn real(&mut self, e: &Expr) -> String {
        match e {
            Expr::Const(Const::Real(v)) => format!("{v:?}f64"),
            Expr::Const(Const::Int(v)) => format!("{v}f64"),
            Expr::ToReal(x) => self.real(x),
            Expr::Binary(op @ (BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div), T::Real, a, b) => {
                format!("({} {} {})", self.real(a), arith_op(*op), self.real(b))
            }
            Expr::Binary(op @ (BinOp::Add | BinOp::Sub | BinOp::Mul), T::Int, a, b) => {
                format!("(({}) as f64)", self.int_op(*op, a, b))
            }
            _ => format!("({}).as_real()", self.expr(e)),
        }
    }

    fn int(&mut self, e: &Expr) -> String {
        match e {
            Expr::Const(Const::Int(v)) => format!("{v}i64"),
            Expr::Binary(op @ (BinOp::Add | BinOp::Sub | BinOp::Mul), T::Int, a, b) => self.int_op(*op, a, b),
            _ => format!("({}).as_int()", self.expr(e)),
        }
    }

    fn int_op(&mut self, op: BinOp, a: &Expr, b: &Expr) -> String {
        let f = match op {
            BinOp::Add => "wrapping_add",
            BinOp::Sub => "wrapping_sub",
            _ => "wrapping_mul",
        };
        format!("{}.{f}({})", self.int(a), self.int(b))
    }

    fn boolean(&mut self, e: &Expr) -> String {
        match e {
            Expr::Const(Const::Bool(b)) => b.to_string(),
            Expr::Unary(UnOp::Not, x) => format!("!{}", self.boolean(x)),
            Expr::Binary(BinOp::And, _, a, b) => format!("({} && {})", self.boolean(a), self.boolean(b)),
            Expr::Binary(BinOp::Or, _, a, b) => format!("({} || {})", self.boolean(a), self.boolean(b)),
            Expr::Binary(op @ (BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge), T::Int | T::Real, a, b) => {
                let o = match op {
                    BinOp::Lt => "<",
                    BinOp::Gt => ">",
                    BinOp::Le => "<=",
                    _ => ">=",
                };
                format!("({} {o} {})", self.real(a), self.real(b))
            }
            _ => format!("({}).as_bool()", self.expr(e)),
        }
    }

    fn expr(&mut self, e: &Expr) -> String {
        match e {
            Expr::Const(c) => lit(c),
            Expr::List(v) => {
                let items: Vec<String> = v.iter().map(|x| self.expr(x)).collect();
                format!("w::ops::list(vec![{}])", items.join(", "))
            }
            Expr::Map(pairs) => {
                let items: Vec<String> =
                    pairs.iter().map(|(k, v)| format!("(::std::rc::Rc::from({k:?}), {})", self.expr(v))).collect();
                format!("w::ops::map(vec![{}])", items.join(", "))
            }
            Expr::Prop(n, p) => format!("n{n}.get({p:?})"),
            Expr::Local(l) => format!("l{l}.get()"),
            Expr::Concat(parts) => {
                let (mut text, mut fmt) = (String::new(), String::new());
                let mut args = Vec::new();
                for p in parts {
                    match p {
                        Expr::Const(Const::Str(s)) => {
                            text += s;
                            fmt += &s.replace('{', "{{").replace('}', "}}")
                        }
                        other => {
                            fmt += "{}";
                            args.push(self.expr(other));
                        }
                    }
                }
                if args.is_empty() {
                    format!("w::Value::str({text:?})")
                } else {
                    format!("w::Value::str(format!({fmt:?}, {}))", args.join(", "))
                }
            }
            Expr::ToReal(x) => format!("w::Value::Real({})", self.real(x)),
            Expr::ParseColor(x) => format!("w::Value::Color(w::value::parse_color(({}).as_str()))", self.expr(x)),
            Expr::Unary(UnOp::Not, _) => format!("w::Value::Bool({})", self.boolean(e)),
            Expr::Unary(UnOp::Neg, x) => format!("w::ops::neg({})", self.expr(x)),
            Expr::Binary(op, ty, a, b) => match op {
                BinOp::And | BinOp::Or | BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge if *ty != T::String => {
                    format!("w::Value::Bool({})", self.boolean(e))
                }
                BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge => {
                    let o = match op {
                        BinOp::Lt => "<",
                        BinOp::Gt => ">",
                        BinOp::Le => "<=",
                        _ => ">=",
                    };
                    format!("w::Value::Bool(w::ops::cmp({o:?}, true, &{}, &{}))", self.expr(a), self.expr(b))
                }
                BinOp::Eq => format!("w::Value::Bool(w::ops::eq(&{}, &{}))", self.expr(a), self.expr(b)),
                BinOp::Ne => format!("w::Value::Bool(!w::ops::eq(&{}, &{}))", self.expr(a), self.expr(b)),
                BinOp::Add | BinOp::Sub | BinOp::Mul if *ty == T::Int => format!("w::Value::Int({})", self.int(e)),
                BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div => format!("w::Value::Real({})", self.real(e)),
                _ => format!("w::ops::num('%', {}, &{}, &{})", *ty == T::Int, self.expr(a), self.expr(b)),
            },
            Expr::Ternary(c, a, b) => {
                format!("if {} {{ {} }} else {{ {} }}", self.boolean(c), self.expr(a), self.expr(b))
            }
            Expr::Call(f, args) => {
                let a: Vec<String> = args.iter().map(|x| self.expr(x)).collect();
                match *f {
                    // `Debug { }` content is kept only in a debug build; a release binary drops it.
                    "__debug" => "w::Value::Bool(cfg!(debug_assertions))".into(),
                    _ => format!("w::builtins::call({f:?}, &[{}])", a.join(", ")),
                }
            }
            Expr::Emit(n, sig, args) => {
                let a: Vec<String> = args.iter().map(|x| self.expr(x)).collect();
                format!("{{ n{n}.emit({sig:?}, &[{}]); w::Value::Void }}", a.join(", "))
            }
            Expr::Len(x) => format!("w::ops::len(&{})", self.expr(x)),
            Expr::Index(l, i) => format!("w::ops::index(&{}, &{})", self.expr(l), self.expr(i)),
        }
    }
}

fn arith_op(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        _ => "/",
    }
}

fn is_builtin_signal(kind: &str, sig: &str) -> bool {
    // Built-in signals never end with "Changed" today; kept for future elements.
    let _ = (kind, sig);
    false
}
