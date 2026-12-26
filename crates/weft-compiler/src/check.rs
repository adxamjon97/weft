use std::collections::HashMap;

use weft_schema::{self as schema, ElementDef};
use weft_syntax::ast::{self, ExprKind, Ident, Member};
use weft_syntax::{Diagnostic, Span};

use crate::ir::*;

type R<T> = Result<T, Diagnostic>;

fn err<X>(msg: impl Into<String>, span: Span) -> R<X> {
    Err(Diagnostic::new(msg, span))
}

/// Which component a name in a file means: `None` — no rule for this place (every component
/// is visible), `Some(None)` — not visible there, `Some(Some(real))` — that component.
pub(crate) type Resolve<'r> = &'r dyn Fn(u32, &str) -> Option<Option<String>>;

// Compile a parsed document into the IR. The document must have a root element.
thread_local! {
    /// The build target platform, used to resolve `platform { }` blocks at compile time.
    /// Set explicitly by the CLI (web/`--target`); otherwise inferred from the compile environment.
    static TARGET: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Set the build target platform for `platform { }` resolution. Names: windows, linux, macos,
/// android, ios, web, embedded, server; groups desktop, mobile, client.
pub fn set_target(t: &str) {
    TARGET.with(|c| *c.borrow_mut() = Some(t.to_string()));
}

/// The active target: an explicit `set_target`, else what rustc builds for (`include_weft!` runs
/// inside rustc, and cargo tells a macro the target in no other way), else this computer.
fn current_target() -> String {
    if let Some(t) = TARGET.with(|c| c.borrow().clone()) {
        return t;
    }
    let args: Vec<_> = std::env::args_os().map(|a| a.to_string_lossy().into_owned()).collect();
    triple(&args).map_or(std::env::consts::OS, os_of).to_string()
}

/// `--target x` or `--target=x` among the arguments of rustc.
fn triple(args: &[String]) -> Option<&str> {
    args.iter().enumerate().find_map(|(i, a)| match a.strip_prefix("--target")? {
        "" => args.get(i + 1).map(String::as_str),
        rest => rest.strip_prefix('='),
    })
}

/// The platform of a Rust target such as `x86_64-pc-windows-gnu`.
fn os_of(triple: &str) -> &'static str {
    const NAMES: [(&str, &str); 9] = [
        ("wasm", "web"),
        ("windows", "windows"),
        ("darwin", "macos"),
        ("macos", "macos"),
        ("ios", "ios"),
        ("android", "android"), // before linux: aarch64-linux-android
        ("linux", "linux"),
        ("bsd", "freebsd"),
        ("none", "embedded"),
    ];
    NAMES.iter().find(|(part, _)| triple.contains(part)).map_or(std::env::consts::OS, |n| n.1)
}

#[test]
fn platform_is_the_one_rustc_builds_for() {
    let of = |args: &str| triple(&args.split(' ').map(String::from).collect::<Vec<_>>()).map(os_of);
    assert_eq!(of("rustc a.rs --target x86_64-pc-windows-gnu -O"), Some("windows"));
    assert_eq!(of("rustc --target=aarch64-linux-android"), Some("android"));
    assert_eq!(of("rustc --target aarch64-apple-darwin"), Some("macos"));
    assert_eq!(of("rustc --target wasm32-unknown-unknown"), Some("web"));
    assert_eq!(of("rustc a.rs"), None);
    assert!(platform_matches("freebsd", "desktop"));
}

/// Does the build `target` satisfy a `platform` name (a concrete os or a group)?
fn platform_matches(target: &str, name: &str) -> bool {
    if target == name {
        return true;
    }
    match name {
        "desktop" => matches!(target, "windows" | "linux" | "macos" | "freebsd"),
        "mobile" => matches!(target, "android" | "ios"),
        "client" => target != "server",
        _ => false,
    }
}

/// The members of the first `platform` arm matching the current target, else the `else` members.
fn select_platform<'m>(arms: &'m [ast::PlatformArm], otherwise: &'m [Member]) -> &'m [Member] {
    let target = current_target();
    for arm in arms {
        if arm.names.iter().any(|n| platform_matches(&target, &n.name)) {
            return &arm.body;
        }
    }
    otherwise
}

pub fn compile(doc: &ast::Document) -> R<Program> {
    compile_scoped(doc, &|_, _| None)
}

/// Like `compile`, with per-file visibility of components (`import { A } from ...`).
pub(crate) fn compile_scoped(doc: &ast::Document, resolve: Resolve) -> R<Program> {
    let Some(root) = &doc.root else {
        return err("the file has no root element (e.g. `Window { ... }`)", Span::default());
    };
    if let Some(i) = doc.imports.first() {
        return err("`import` needs a file on disk (compile with `compile_file`)", i.span);
    }
    let mut c = Compiler {
        components: HashMap::new(),
        enums: HashMap::new(),
        models: HashMap::new(),
        stores: HashMap::new(),
        nodes: Vec::new(),
        parts: Vec::new(),
        shadow: HashMap::new(),
        scopes: Vec::new(),
        expanding: Vec::new(),
        next_local: 0,
        blocks: vec![None],
        node_block: Vec::new(),
        resolve,
        binding_of: None,
        depth: 0,
        exprs: 0,
        links: Vec::new(),
    };
    for comp in &doc.components {
        if schema::element(&comp.name.name).is_some() {
            return err(format!("`{}` is a built-in element name", comp.name.name), comp.name.span);
        }
        if c.components.insert(comp.name.name.clone(), comp).is_some() {
            return err(format!("component `{}` is declared twice", comp.name.name), comp.name.span);
        }
    }
    // Register `enum Name { ... }` declarations. Variant names are interned to `'static`
    // so they fit the schema's enum representation (`T::Enum(&'static [&'static str])`).
    for en in &doc.enums {
        if c.enums.contains_key(&en.name.name) {
            return err(format!("enum `{}` is declared twice", en.name.name), en.name.span);
        }
        let mut seen = std::collections::HashSet::new();
        for v in &en.variants {
            if !seen.insert(v.name.as_str()) {
                return err(format!("variant `{}` is listed twice in enum `{}`", v.name, en.name.name), v.span);
            }
        }
        let variants: Vec<&'static str> =
            en.variants.iter().map(|v| &*Box::leak(v.name.clone().into_boxed_str())).collect();
        let variants: &'static [&'static str] = Box::leak(variants.into_boxed_slice());
        c.enums.insert(en.name.name.clone(), variants);
    }
    // Register `model Name { type field ... }` declarations, in source order so a model may use
    // an earlier model or enum as a field type. At runtime a model is a string-keyed map; the
    // field names and types are interned to `'static` to fit `T::Model`.
    let mut model_sizes: HashMap<&str, usize> = HashMap::new();
    for md in &doc.models {
        if c.enums.contains_key(&md.name.name) || c.models.contains_key(&md.name.name) {
            return err(format!("`{}` is declared twice", md.name.name), md.name.span);
        }
        let mut seen = std::collections::HashSet::new();
        let mut size = 0;
        let mut fields: Vec<(&'static str, T)> = Vec::new();
        for (fty, fname) in &md.fields {
            if !seen.insert(fname.name.as_str()) {
                return err(format!("field `{}` is listed twice in model `{}`", fname.name, md.name.name), fname.span);
            }
            let t = c.ty(fty)?;
            size += model_sizes.get(model_in(&t)).unwrap_or(&1);
            if size > MAX_FIELDS {
                return err(
                    format!("model `{}` has more than {MAX_FIELDS} fields, with those of its models", md.name.name),
                    fname.span,
                );
            }
            let name: &'static str = Box::leak(fname.name.clone().into_boxed_str());
            fields.push((name, t));
        }
        let fields: &'static [(&'static str, T)] = Box::leak(fields.into_boxed_slice());
        let name: &'static str = Box::leak(md.name.name.clone().into_boxed_str());
        c.models.insert(md.name.name.clone(), T::Model(name, fields));
        model_sizes.insert(name, size);
    }
    // Register `store Name { property ... }` singletons. Each becomes a hidden `Store` node that
    // holds the store's properties; `Name.prop` resolves to that node's property from any scope,
    // so reads/writes reuse the ordinary reactive-property machinery in every backend.
    let mut store_ids: Vec<NodeId> = Vec::new();
    for st in &doc.stores {
        let n = &st.name.name;
        if schema::element(n).is_some() {
            return err(format!("`{n}` is a built-in element name"), st.name.span);
        }
        if c.components.contains_key(n)
            || c.enums.contains_key(n)
            || c.models.contains_key(n)
            || c.stores.contains_key(n)
        {
            return err(format!("`{n}` is declared twice"), st.name.span);
        }
        // A synthetic `Store { ...members }` element, leaked so it lives for the compile.
        let el: &'static ast::Element = Box::leak(Box::new(ast::Element {
            kind: Ident { name: "Store".into(), span: st.name.span },
            members: st.members.clone(),
            span: st.span,
        }));
        let scope = c.new_scope();
        let id = c.prealloc(el, scope, None, 0)?;
        c.scopes[scope].root = id;
        c.stores.insert(n.clone(), id);
        store_ids.push(id);
    }

    let scope = c.new_scope();
    let root_id = c.prealloc(root, scope, None, 0)?;
    c.scopes[scope].root = root_id;
    let mut locals = Vec::new();
    // Lower the store singletons first, so their initial bindings are set.
    for &sid in &store_ids {
        c.lower_node(sid, &mut locals)?;
    }
    c.lower_node(root_id, &mut locals)?;
    c.no_ring()?;
    c.no_long_chain()?;
    // A component shown by itself has slots that nobody filled.
    let children = std::mem::take(&mut c.nodes[root_id].children);
    c.nodes[root_id].children = c.fill_slot(children, &mut None);
    // What went into a slot inside another element has that one for a parent.
    let homes: Vec<(NodeId, NodeId)> = (0..c.nodes.len())
        .flat_map(|id| nodes_of(&c.nodes[id].children).into_iter().map(move |kid| (kid, id)))
        .collect();
    for (kid, home) in homes {
        c.nodes[kid].parent = Some(home);
    }
    Ok(Program { nodes: c.nodes, root: root_id, themes: Vec::new(), stores: store_ids })
}

/// The properties that `e` reads.
fn props_in<'e>(e: &'e Expr, out: &mut Vec<(NodeId, &'e str)>) {
    match e {
        Expr::Const(_) | Expr::Local(_) => {}
        Expr::Prop(id, name) => out.push((*id, name)),
        Expr::Map(all) => all.iter().for_each(|(_, e)| props_in(e, out)),
        Expr::List(all) | Expr::Concat(all) | Expr::Call(_, all) | Expr::Emit(_, _, all) => {
            all.iter().for_each(|e| props_in(e, out));
        }
        Expr::ToReal(e) | Expr::ParseColor(e) | Expr::Unary(_, e) | Expr::Len(e) => props_in(e, out),
        Expr::Binary(_, _, a, b) | Expr::Index(a, b) => {
            props_in(a, out);
            props_in(b, out);
        }
        Expr::Ternary(a, b, c) => [a, b, c].into_iter().for_each(|e| props_in(e, out)),
    }
}

/// The name of the model that `t` is made of, or nothing.
fn model_in(t: &T) -> &'static str {
    match t {
        T::List(of) | T::Map(of) => model_in(of),
        T::Model(name, _) => name,
        _ => "",
    }
}

/// The elements directly among `children`, those in `if` and `for` too.
fn nodes_of(children: &[Child]) -> Vec<NodeId> {
    let of = |c: &Child| match c {
        Child::Node(n) => vec![*n],
        Child::If { then, otherwise, .. } => [nodes_of(then), nodes_of(otherwise)].concat(),
        Child::For { body, .. } => nodes_of(body),
        Child::Slot => vec![],
    };
    children.iter().flat_map(of).collect()
}

struct Scope {
    ids: HashMap<String, NodeId>,
    /// The node that owns this scope (component instance root or document root).
    root: NodeId,
}

struct Local {
    name: String,
    id: LocalId,
    ty: T,
}

/// One block of members applied to a node, with the id scope it was written in.
#[derive(Clone, Copy)]
struct Part<'a> {
    el: &'a ast::Element,
    scope: usize,
}

struct Compiler<'a> {
    components: HashMap<String, &'a ast::Component>,
    /// User-declared `enum Name { ... }`: name -> its variants (interned to `'static`).
    enums: HashMap<String, &'static [&'static str]>,
    /// User-declared `model Name { ... }`: name -> its `T::Model` (fields interned to `'static`).
    models: HashMap<String, T>,
    /// User-declared `store Name { ... }`: name -> its backing singleton node.
    stores: HashMap<String, NodeId>,
    nodes: Vec<Node>,
    parts: Vec<Vec<Part<'a>>>,
    /// (parent node, AST element address) -> child node
    shadow: HashMap<(NodeId, usize), NodeId>,
    scopes: Vec<Scope>,
    expanding: Vec<String>,
    next_local: u32,
    /// `if`/`for` blocks: parent block of each (block 0 is the static tree).
    blocks: Vec<Option<usize>>,
    node_block: Vec<usize>,
    resolve: Resolve<'a>,
    /// The property whose binding is being compiled: in `text: text` the right side means
    /// the enclosing component's `text`, not the element's own (which would be a cycle).
    binding_of: Option<(NodeId, String)>,
    /// Elements that are open here, with those of the components.
    depth: usize,
    /// How many expressions were compiled.
    exprs: usize,
    /// The places of `a <=> b`: the property on the left and the one on the right.
    links: Vec<(Place, Place, Span)>,
}

type Place = (NodeId, String);

/// Components in components multiply: a few lines can ask for more than any computer has.
const MAX_ELEMENTS: usize = 100_000;
const MAX_EXPRS: usize = 2_000_000;
/// Deeper trees would overflow the stack (1 MB in Windows) here, when built, in layout or in painting.
/// An element and a block of `if` or `for` count as one level, a component around its element as half.
const MAX_NESTED: usize = 80;
/// Every key is one step deeper.
const MAX_KEYS: usize = 200;
/// Properties that are read one through another: each is a call in a call at run time.
const MAX_CHAIN: usize = 250;
/// With the fields of the models that a model is made of.
const MAX_FIELDS: usize = 1000;

fn key(el: &ast::Element) -> usize {
    el as *const _ as usize
}

fn suggest<'x>(name: &str, options: impl Iterator<Item = &'x str>) -> String {
    // Comparing names takes the product of their lengths, and nobody mistypes a letter in this one.
    if name.len() > 100 {
        return String::new();
    }
    let options = options.filter(|o| o.len() <= 100);
    // a Russian name is compared with the Russian names of the options
    let ru = !name.is_ascii();
    let best = options
        .map(|o| if ru { weft_syntax::lang::word_in(o, weft_syntax::lang::Lang::Ru) } else { o.to_string() })
        // `size` is close to `font.size`
        .map(|o| {
            (if o.rsplit_once('.').is_some_and(|(_, last)| last == name) { 2 } else { edit_distance(name, &o) }, o)
        })
        .filter(|(d, _)| *d <= 2)
        .min();
    match best {
        Some((_, o)) => format!(" (did you mean `{o}`?)"),
        None => String::new(),
    }
}

fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for j in 0..b.len() {
            let cur = row[j + 1];
            row[j + 1] = (prev + (ca != b[j]) as usize).min(row[j] + 1).min(cur + 1);
            prev = cur;
        }
    }
    row[b.len()]
}

enum Resolved {
    Node(NodeId),
    Value(Expr, T),
}

impl<'a> Compiler<'a> {
    fn new_scope(&mut self) -> usize {
        self.scopes.push(Scope { ids: HashMap::new(), root: 0 });
        self.scopes.len() - 1
    }

    /// Properties linked in a ring would set each other without end.
    fn no_ring(&self) -> R<()> {
        // Of several links of one property the last one works.
        let to: HashMap<&Place, &Place> = self.links.iter().map(|(from, to, _)| (from, to)).collect();
        let mut seen = std::collections::HashSet::new();
        for (from, _, span) in &self.links {
            let mut path = std::collections::HashSet::new();
            let mut at = Some(from);
            while let Some(place) = at.filter(|p| !seen.contains(p)) {
                if !path.insert(place) {
                    return err("`<=>` links lead back to the same property", *span);
                }
                at = to.get(place).copied();
            }
            seen.extend(path);
        }
        Ok(())
    }

    fn no_long_chain(&self) -> R<()> {
        type At<'n> = (NodeId, &'n str);
        let mut reads: HashMap<At, Vec<At>> = HashMap::new();
        for (id, n) in self.nodes.iter().enumerate() {
            for (name, e) in &n.bindings {
                let mut all = Vec::new();
                props_in(e, &mut all);
                if !all.is_empty() {
                    reads.insert((id, name), all);
                }
            }
            reads.extend(n.two_way.iter().map(|(name, to, prop)| ((id, name.as_str()), vec![(*to, prop.as_str())])));
        }
        if reads.len() <= MAX_CHAIN {
            return Ok(());
        }
        // The length of the longest chain from each property; 0 while the search is in it.
        let mut long: HashMap<At, usize> = HashMap::new();
        for &from in reads.keys() {
            let mut path = vec![(from, 0)];
            while let Some((at, next)) = path.last_mut() {
                let all = reads.get(at).map_or(&[][..], |all| all);
                if *next == 0 && long.contains_key(at) {
                    path.pop();
                } else if let Some(to) = all.get(*next) {
                    long.entry(*at).or_insert(0);
                    *next += 1;
                    path.push((*to, 0));
                } else {
                    let n = 1 + all.iter().filter_map(|p| long.get(p)).max().unwrap_or(&0);
                    if n > MAX_CHAIN {
                        return err(
                            format!("`{}` reads more than {MAX_CHAIN} properties one through another", at.1),
                            self.nodes[at.0].span,
                        );
                    }
                    long.insert(*at, n);
                    path.pop();
                }
            }
        }
        Ok(())
    }

    fn def(&self, id: NodeId) -> &'static ElementDef {
        schema::element(self.nodes[id].kind).expect("kind is a built-in element")
    }

    // ---------- pass 1: allocate nodes, collect ids and declarations ----------

    fn prealloc(&mut self, el: &'a ast::Element, scope: usize, parent: Option<NodeId>, block: usize) -> R<NodeId> {
        if self.nodes.len() >= MAX_ELEMENTS {
            return err(format!("the program has more than {MAX_ELEMENTS} elements"), el.kind.span);
        }
        let by = if self.components.contains_key(&el.kind.name) { 1 } else { 2 };
        self.nested(by, el.kind.span, |c| c.prealloc_inner(el, scope, parent, block))
    }

    /// `f`, `by` halves of a level deeper.
    fn nested<X>(&mut self, by: usize, span: Span, f: impl FnOnce(&mut Self) -> R<X>) -> R<X> {
        if self.depth + by > 2 * MAX_NESTED {
            return err(format!("elements are more than {MAX_NESTED} levels deep, with those of the components"), span);
        }
        self.depth += by;
        let x = f(self);
        self.depth -= by;
        x
    }

    fn prealloc_inner(
        &mut self,
        el: &'a ast::Element,
        scope: usize,
        parent: Option<NodeId>,
        block: usize,
    ) -> R<NodeId> {
        let name = &el.kind.name;
        let found = match (self.resolve)(el.kind.span.start, name) {
            None => self.components.get(name.as_str()).copied(),
            Some(Some(real)) => self.components.get(real.as_str()).copied(),
            Some(None) if self.components.contains_key(name.as_str()) => {
                return err(
                    format!("component `{name}` is not imported in this file (add it to `import {{ ... }}`)"),
                    el.kind.span,
                );
            }
            Some(None) => None,
        };
        let id = if let Some(comp) = found {
            if self.expanding.contains(name) {
                return err(format!("component `{name}` contains itself"), el.kind.span);
            }
            self.expanding.push(name.clone());
            let inner = self.new_scope();
            let id = self.prealloc(&comp.body, inner, parent, block)?;
            self.scopes[inner].root = id;
            self.expanding.pop();
            self.nodes[id].written_as = name.clone();
            self.nodes[id].span = el.kind.span;
            id
        } else {
            let Some(def) = schema::element(name) else {
                let names = schema::ELEMENTS.iter().map(|e| e.name).chain(self.components.keys().map(|s| s.as_str()));
                return err(format!("unknown element `{name}`{}", suggest(name, names)), el.kind.span);
            };
            self.nodes.push(Node {
                kind: def.name,
                written_as: name.clone(),
                id_name: None,
                custom_props: Vec::new(),
                custom_signals: Vec::new(),
                bindings: Vec::new(),
                two_way: Vec::new(),
                animations: Vec::new(),
                enter: None,
                exit: None,
                handlers: Vec::new(),
                children: Vec::new(),
                parent,
                span: el.kind.span,
            });
            self.parts.push(Vec::new());
            self.node_block.push(block);
            self.nodes.len() - 1
        };
        self.parts[id].push(Part { el, scope });
        self.declare_members(id, &el.members, scope, block)?;
        Ok(id)
    }

    fn declare_members(&mut self, id: NodeId, members: &'a [Member], scope: usize, block: usize) -> R<()> {
        for m in members {
            match m {
                Member::Id(name) => {
                    if matches!(name.name.as_str(), "self" | "parent" | "true" | "false") {
                        return err(format!("`{}` is reserved", name.name), name.span);
                    }
                    if self.scopes[scope].ids.insert(name.name.clone(), id).is_some() {
                        return err(format!("id `{}` is used twice", name.name), name.span);
                    }
                    self.nodes[id].id_name = Some(name.name.clone());
                }
                Member::PropertyDecl { ty, name, persist, .. } => {
                    let ty = self.ty(ty)?;
                    if self.def(id).prop(&name.name).is_some()
                        || self.nodes[id].custom_props.iter().any(|p| p.name == name.name)
                    {
                        return err(format!("property `{}` already exists on this element", name.name), name.span);
                    }
                    self.nodes[id].custom_props.push(CustomProp { name: name.name.clone(), ty, persist: *persist });
                }
                Member::SignalDecl { name, params, .. } => {
                    let mut ps = Vec::new();
                    for (t, n) in params {
                        ps.push((n.name.clone(), self.ty(t)?));
                    }
                    self.nodes[id].custom_signals.push(CustomSignal { name: name.name.clone(), params: ps });
                }
                Member::Child(el) => {
                    if self.def(id).layout == schema::Layout::Leaf {
                        return err(format!("`{}` cannot have child elements", self.nodes[id].written_as), el.span);
                    }
                    let child = self.prealloc(el, scope, Some(id), block)?;
                    let (parent_kind, child_kind) = (self.nodes[id].kind, self.nodes[child].kind);
                    if parent_kind == "TabView" && child_kind != "Tab" {
                        return err(
                            format!("`TabView` holds only `Tab` elements, not `{}`", self.nodes[child].written_as),
                            el.span,
                        );
                    }
                    if child_kind == "Tab" && parent_kind != "TabView" {
                        return err("`Tab` must be inside a `TabView`", el.span);
                    }
                    self.shadow.insert((id, key(el)), child);
                }
                Member::If { then, otherwise, span, .. } => {
                    self.declare_block(id, then, scope, block, *span)?;
                    self.declare_block(id, otherwise, scope, block, *span)?;
                }
                Member::For { body, span, .. } => self.declare_block(id, body, scope, block, *span)?,
                Member::Debug { body, span } => self.declare_block(id, body, scope, block, *span)?,
                // `platform { }` is resolved at compile time: the selected arm's members are
                // declared in place (the same block), the rest are dropped entirely.
                Member::Platform { arms, otherwise, .. } => {
                    self.declare_members(id, select_platform(arms, otherwise), scope, block)?
                }
                Member::Binding { .. }
                | Member::TwoWay { .. }
                | Member::Handler { .. }
                | Member::Assert { .. }
                | Member::Animate { .. }
                | Member::Lifecycle { .. } => {}
            }
        }
        Ok(())
    }

    fn declare_block(&mut self, id: NodeId, body: &'a [Member], scope: usize, around: usize, span: Span) -> R<()> {
        self.blocks.push(Some(around));
        let block = self.blocks.len() - 1;
        self.nested(2, span, |c| c.declare_members(id, body, scope, block))
    }

    fn ty(&self, t: &ast::Type) -> R<T> {
        Ok(match t {
            ast::Type::List(inner) => T::List(Box::new(self.ty(inner)?)),
            ast::Type::Map(inner) => T::Map(Box::new(self.ty(inner)?)),
            ast::Type::Named(n) => match n.name.as_str() {
                "int" => T::Int,
                "real" => T::Real,
                "bool" => T::Bool,
                "string" => T::String,
                "color" => T::Color,
                other => {
                    if let Some(variants) = self.enums.get(other) {
                        T::Enum(variants)
                    } else if let Some(m) = self.models.get(other) {
                        m.clone()
                    } else {
                        let opts = ["int", "real", "bool", "string", "color", "list", "map"];
                        let hint = match suggest(other, opts.into_iter()) {
                            none if none.is_empty() => "; the built-in types are `int`, `real`, `bool`, `string`, `color`, `list<int>`, `map<int>`".into(),
                            hint => hint,
                        };
                        return err(format!("unknown type `{other}`{hint}"), n.span);
                    }
                }
            },
        })
    }

    // ---------- pass 2: bindings, handlers, child tree ----------

    fn lower_node(&mut self, id: NodeId, locals: &mut Vec<Local>) -> R<()> {
        let parts = self.parts[id].clone();
        // Part 0 is the element or the innermost component body, each later part what was written
        // on top of it, the instance last. The children of a part go to the `Slot {}` of the ones
        // before it, at any depth, and after everything when there is none.
        let mut children = Vec::new();
        for (i, part) in parts.iter().enumerate() {
            // A later part (the component instance) overrides bindings of an earlier one (the component body).
            let before = self.nodes[id].bindings.len();
            let mut kids = self.lower_members(id, &part.el.members, part.scope, locals)?;
            if i > 0 {
                let new: Vec<(String, Expr)> = self.nodes[id].bindings.split_off(before);
                self.nodes[id].bindings.retain(|(n, _)| !new.iter().any(|(m, _)| m == n));
                self.nodes[id].bindings.extend(new);
            }
            // A part without a slot of its own leaves this one open for the next part.
            if i + 1 < parts.len() && !self.has_slot(&kids) {
                kids.push(Child::Slot);
            }
            let mut kids = Some(kids);
            children = self.fill_slot(children, &mut kids);
            children.extend(kids.into_iter().flatten());
        }
        self.nodes[id].children = children;
        Ok(())
    }

    /// Put `kids` in the place of the first `Slot`; the other slots go away.
    fn fill_slot(&mut self, children: Vec<Child>, kids: &mut Option<Vec<Child>>) -> Vec<Child> {
        let mut out = Vec::with_capacity(children.len());
        for c in children {
            match c {
                Child::Slot => out.extend(kids.take().into_iter().flatten()),
                Child::Node(n) => {
                    let inner = std::mem::take(&mut self.nodes[n].children);
                    self.nodes[n].children = self.fill_slot(inner, kids);
                    out.push(c);
                }
                other => out.push(other), // `no_slot` has seen to `if` and `for`
            }
        }
        out
    }

    fn has_slot(&self, children: &[Child]) -> bool {
        children.iter().any(|c| match c {
            Child::Slot => true,
            Child::Node(n) => self.has_slot(&self.nodes[*n].children),
            _ => false,
        })
    }

    /// The children of an instance exist once and always, unlike what is in a block.
    fn no_slot(&self, children: &[Child], members: &[Member]) -> R<()> {
        if !self.has_slot(children) {
            return Ok(());
        }
        let span = members.iter().find_map(|m| if let Member::Child(el) = m { Some(el.kind.span) } else { None });
        err("`Slot` cannot be inside `if` or `for`", span.unwrap_or_default())
    }

    fn lower_members(
        &mut self,
        id: NodeId,
        members: &'a [Member],
        scope: usize,
        locals: &mut Vec<Local>,
    ) -> R<Vec<Child>> {
        let mut children = Vec::new();
        let mut bound: Vec<String> = Vec::new();
        for m in members {
            match m {
                Member::Id(_) | Member::SignalDecl { .. } => {}
                Member::PropertyDecl { name, init, .. } => {
                    if let Some(init) = init {
                        let ty = self.nodes[id].custom_props.iter().find(|p| p.name == name.name).unwrap().ty.clone();
                        let e = self.expr_as(init, &ty, id, scope, locals)?;
                        self.nodes[id].bindings.push((name.name.clone(), e));
                    }
                }
                Member::Binding { path, value, span } => {
                    let name = join(path);
                    if bound.contains(&name) {
                        return err(format!("`{name}` is set twice"), *span);
                    }
                    let ty = self.prop_type_for_write(id, &name, path_span(path))?;
                    self.binding_of = Some((id, name.clone()));
                    let e = self.expr_as(value, &ty, id, scope, locals);
                    self.binding_of = None;
                    let e = e?;
                    self.nodes[id].bindings.push((name.clone(), e));
                    bound.push(name);
                }
                Member::TwoWay { path, target, span } => {
                    let name = join(path);
                    let ty = self.prop_type(id, &name, path_span(path))?;
                    self.binding_of = Some((id, name.clone()));
                    let te = self.expr(target, None, id, scope, locals);
                    self.binding_of = None;
                    let (te, tt) = te?;
                    let Expr::Prop(tn, tp) = te else {
                        return err("`<=>` needs a property on the right, e.g. `value <=> root.speed`", target.span);
                    };
                    if tt != ty {
                        return err(
                            format!("`<=>` links properties of the same type: {} vs {}", ty.show(), tt.show()),
                            *span,
                        );
                    }
                    self.links.push(((id, name.clone()), (tn, tp.clone()), *span));
                    self.nodes[id].two_way.push((name, tn, tp));
                }
                Member::Animate { path, ms, easing, span } => {
                    let name = join(path);
                    // Only visual properties that do not affect layout can be eased.
                    const ANIMATABLE: &[&str] = &[
                        "opacity",
                        "color",
                        "background",
                        "border.color",
                        "border.width",
                        "radius",
                        "gradient.from",
                        "gradient.to",
                        "shadow.color",
                        "shadow2.color",
                    ];
                    if !ANIMATABLE.contains(&name.as_str()) {
                        return err(
                            format!("`{name}` cannot be animated; animate one of: {}", ANIMATABLE.join(", ")),
                            path_span(path),
                        );
                    }
                    // the property must exist on this element
                    self.prop_type(id, &name, path_span(path))?;
                    let dur = self.expr_as(ms, &T::Int, id, scope, locals)?;
                    let Expr::Const(Const::Int(d)) = dur else {
                        return err(
                            "`animate` needs a constant duration in milliseconds, e.g. `animate opacity: 200`",
                            *span,
                        );
                    };
                    if d <= 0 {
                        return err("an animation duration must be greater than zero", *span);
                    }
                    const EASINGS: &[&str] = &["linear", "easeIn", "easeOut", "easeInOut"];
                    let ease = match easing {
                        None => "linear".to_string(),
                        Some(e) => {
                            if !EASINGS.contains(&e.name.as_str()) {
                                return err(
                                    format!("unknown easing `{}`; use one of: {}", e.name, EASINGS.join(", ")),
                                    e.span,
                                );
                            }
                            e.name.clone()
                        }
                    };
                    self.nodes[id].animations.push((name, d as u32, ease));
                }
                Member::Lifecycle { on_exit, kind, ms, easing, span } => {
                    const KINDS: &[&str] = &["fade", "slide", "scale"];
                    if !KINDS.contains(&kind.name.as_str()) {
                        return err(
                            format!("unknown transition `{}`; use one of: {}", kind.name, KINDS.join(", ")),
                            kind.span,
                        );
                    }
                    let dur = self.expr_as(ms, &T::Int, id, scope, locals)?;
                    let Expr::Const(Const::Int(d)) = dur else {
                        return err(
                            "`enter`/`exit` needs a constant duration in milliseconds, e.g. `enter: fade 200`",
                            *span,
                        );
                    };
                    if d <= 0 {
                        return err("a transition duration must be greater than zero", *span);
                    }
                    const EASINGS: &[&str] = &["linear", "easeIn", "easeOut", "easeInOut"];
                    let ease = match easing {
                        None => "linear".to_string(),
                        Some(e) => {
                            if !EASINGS.contains(&e.name.as_str()) {
                                return err(
                                    format!("unknown easing `{}`; use one of: {}", e.name, EASINGS.join(", ")),
                                    e.span,
                                );
                            }
                            e.name.clone()
                        }
                    };
                    let slot = if *on_exit { &mut self.nodes[id].exit } else { &mut self.nodes[id].enter };
                    if slot.is_some() {
                        return err(
                            format!("`{}` is already set on this element", if *on_exit { "exit" } else { "enter" }),
                            *span,
                        );
                    }
                    *slot = Some((kind.name.clone(), d as u32, ease));
                }
                Member::Handler { name, params, body, span } => {
                    let h = self.handler(id, name, params, body, *span, scope, locals)?;
                    self.nodes[id].handlers.push(h);
                }
                Member::Child(el) if el.kind.name == "Slot" => {
                    // A `Slot {}` marks where the instance's children go; `lower_node` splices it.
                    children.push(Child::Slot);
                }
                Member::Child(el) => {
                    let child = self.shadow[&(id, key(el))];
                    self.lower_node(child, locals)?;
                    children.push(Child::Node(child));
                }
                Member::If { cond, then: then_members, otherwise: else_members, .. } => {
                    let cond = self.expr_as(cond, &T::Bool, id, scope, locals)?;
                    let then = self.lower_members(id, then_members, scope, locals)?;
                    let otherwise = self.lower_members(id, else_members, scope, locals)?;
                    self.no_slot(&then, then_members)?;
                    self.no_slot(&otherwise, else_members)?;
                    children.push(Child::If { cond, then: then.into(), otherwise: otherwise.into() });
                }
                Member::For { item, index, model, filter, body, .. } => {
                    let (model_e, model_t) = self.expr(model, None, id, scope, locals)?;
                    let item_t = match model_t {
                        T::List(t) => *t,
                        T::Int => T::Int,
                        other => {
                            return err(format!("`for` needs a list or a count, found {}", other.show()), model.span);
                        }
                    };
                    let item_id = self.local(locals, &item.name, item_t);
                    let index_id = index.as_ref().map(|i| self.local(locals, &i.name, T::Int));
                    // The filter sees the loop variables, so type it before they go out of scope.
                    let filter_e = match filter {
                        Some(f) => Some(self.expr_as(f, &T::Bool, id, scope, locals)?),
                        None => None,
                    };
                    let body_children = self.lower_members(id, body, scope, locals);
                    locals.truncate(locals.len() - 1 - index_id.is_some() as usize);
                    let body_children = body_children?;
                    self.no_slot(&body_children, body)?;
                    children.push(Child::For {
                        model: model_e,
                        item: item_id,
                        index: index_id,
                        filter: filter_e,
                        body: body_children.into(),
                    });
                }
                // `Debug { … }` desugars to `if __debug { … }`: the children render only when
                // `__debug` is true — always in the interp/web preview, `cfg!(debug_assertions)`
                // in a native build, so a release binary drops them.
                Member::Debug { body, .. } => {
                    let then = self.lower_members(id, body, scope, locals)?;
                    self.no_slot(&then, body)?;
                    children.push(Child::If {
                        cond: Expr::Call("__debug", vec![]),
                        then: then.into(),
                        otherwise: [].into(),
                    });
                }
                // `platform { }`: lower only the selected arm's members in place.
                Member::Platform { arms, otherwise, .. } => {
                    let mut kids = self.lower_members(id, select_platform(arms, otherwise), scope, locals)?;
                    children.append(&mut kids);
                }
                // `Assert { cond[, msg] }` desugars to `if assert(cond, msg) { }`: the `assert`
                // builtin checks `cond` (reactively) and always returns `false`, so nothing renders.
                Member::Assert { cond, msg, label, .. } => {
                    let c = self.expr_as(cond, &T::Bool, id, scope, locals)?;
                    let m = match msg {
                        Some(m) => self.expr_as(m, &T::String, id, scope, locals)?,
                        None => Expr::Const(Const::Str(label.clone())),
                    };
                    children.push(Child::If {
                        cond: Expr::Call("assert", vec![c, m]),
                        then: [].into(),
                        otherwise: [].into(),
                    });
                }
            }
        }
        Ok(children)
    }

    fn local(&mut self, locals: &mut Vec<Local>, name: &str, ty: T) -> LocalId {
        let id = self.next_local;
        self.next_local += 1;
        locals.push(Local { name: name.to_string(), id, ty });
        id
    }

    #[allow(clippy::too_many_arguments)]
    fn handler(
        &mut self,
        id: NodeId,
        name: &Ident,
        params: &[Ident],
        body: &[ast::Stmt],
        span: Span,
        scope: usize,
        locals: &mut Vec<Local>,
    ) -> R<Handler> {
        let base = &name.name[2..];
        let mut chars = base.chars();
        let first: String = chars.next().map(|f| f.to_lowercase().collect()).unwrap_or_default();
        let signal = format!("{first}{}", chars.as_str());
        let sig_params: Vec<T> = if let Some(s) = self.def(id).signal(&signal) {
            s.params.iter().map(|(_, t)| T::from_schema(*t)).collect()
        } else if let Some(s) = self.nodes[id].custom_signals.iter().find(|s| s.name == signal) {
            s.params.iter().map(|(_, t)| t.clone()).collect()
        } else if let Some(prop) = signal.strip_suffix("Changed")
            && self.prop_type(id, prop, name.span).is_ok()
        {
            Vec::new()
        } else if signal == "ready" {
            // `onReady`: a universal lifecycle hook, run once after the element is built.
            Vec::new()
        } else {
            let def = self.def(id);
            let mut names: Vec<String> = def.signals.iter().map(|s| handler_name(s.name)).collect();
            names.extend(self.nodes[id].custom_signals.iter().map(|s| handler_name(&s.name)));
            let list = if names.is_empty() { "none".to_string() } else { names.join(", ") };
            return err(
                format!(
                    "`{}` has no signal `{signal}`{}; available: {list}",
                    self.nodes[id].written_as,
                    suggest(&name.name, names.iter().map(|s| s.as_str()))
                ),
                name.span,
            );
        };
        if params.len() > sig_params.len() {
            return err(format!("`{}` passes {} parameter(s)", name.name, sig_params.len()), span);
        }
        let mark = locals.len();
        let ids: Vec<LocalId> = params.iter().zip(sig_params).map(|(p, t)| self.local(locals, &p.name, t)).collect();
        let body = self.stmts(body, id, scope, locals);
        locals.truncate(mark);
        Ok(Handler { signal, params: ids, body: body? })
    }

    fn stmts(&mut self, body: &[ast::Stmt], id: NodeId, scope: usize, locals: &mut Vec<Local>) -> R<Vec<Stmt>> {
        let mut out = Vec::new();
        for s in body {
            out.push(match s {
                ast::Stmt::Expr(e) => Stmt::Expr(self.expr(e, None, id, scope, locals)?.0),
                ast::Stmt::Return(Some(e), _) => return err("handlers do not return values", e.span),
                ast::Stmt::Return(None, _) => Stmt::Return,
                ast::Stmt::If { cond, then, otherwise, .. } => Stmt::If {
                    cond: self.expr_as(cond, &T::Bool, id, scope, locals)?,
                    then: self.stmts(then, id, scope, locals)?,
                    otherwise: self.stmts(otherwise, id, scope, locals)?,
                },
                ast::Stmt::Assign { target, op, value, .. } => {
                    let (te, tt) = self.expr(target, None, id, scope, locals)?;
                    let Expr::Prop(node, mut prop) = te else {
                        return err("only a property can be assigned", target.span);
                    };
                    if prop == "actualWidth" || prop == "actualHeight" {
                        prop = if prop == "actualWidth" { "width".into() } else { "height".into() };
                    }
                    // Built-in outputs cannot be set, but a user's own property of that name can.
                    let is_custom = self.nodes[node].custom_props.iter().any(|p| p.name == prop);
                    if schema::read_only(self.nodes[node].kind, &prop) && !is_custom {
                        return err(format!("`{prop}` is read-only"), target.span);
                    }
                    let value = match op {
                        ast::AssignOp::Set => self.expr_as(value, &tt, id, scope, locals)?,
                        _ => {
                            let ok = matches!(tt, T::Int | T::Real) || (tt == T::String && *op == ast::AssignOp::Add);
                            if !ok {
                                return err(format!("cannot use a compound assignment on {}", tt.show()), target.span);
                            }
                            let want = if *op == ast::AssignOp::Div { T::Real } else { tt.clone() };
                            if tt == T::Int && *op == ast::AssignOp::Div {
                                return err(
                                    "`/=` on an int property would lose the fraction; use `x = round(x / n)`",
                                    target.span,
                                );
                            }
                            self.expr_as(value, &want, id, scope, locals)?
                        }
                    };
                    Stmt::Assign { node, prop, op: *op, ty: tt, value }
                }
            });
        }
        Ok(out)
    }

    // ---------- properties ----------

    fn prop_type(&self, id: NodeId, name: &str, span: Span) -> R<T> {
        if let Some(p) = self.def(id).prop(name) {
            return Ok(T::from_schema(p.ty));
        }
        if let Some(p) = self.nodes[id].custom_props.iter().find(|p| p.name == name) {
            return Ok(p.ty.clone());
        }
        let def = self.def(id);
        let names = def.all_props().map(|p| p.name).chain(self.nodes[id].custom_props.iter().map(|p| p.name.as_str()));
        err(format!("`{}` has no property `{name}`{}", self.nodes[id].written_as, suggest(name, names)), span)
    }

    fn prop_type_for_write(&self, id: NodeId, name: &str, span: Span) -> R<T> {
        // Built-in outputs cannot be bound, but a user's own property of the same name can.
        let is_custom = self.nodes[id].custom_props.iter().any(|p| p.name == name);
        if schema::read_only(self.nodes[id].kind, name) && !is_custom {
            return err(format!("`{name}` is read-only"), span);
        }
        if schema::element(self.nodes[id].kind).is_some_and(|d| d.gpu) && name == "renderer" {
            return Ok(T::String);
        }
        self.prop_type(id, name, span)
    }

    /// Longest dotted property name starting at `names[0]` on node `id`; returns (name, type, consumed).
    fn find_prop(&self, id: NodeId, names: &[&Ident]) -> Option<(String, T, usize)> {
        for n in (1..=names.len()).rev() {
            let joined: Vec<&str> = names[..n].iter().map(|i| i.name.as_str()).collect();
            let joined = joined.join(".");
            if let Ok(t) = self.prop_type(id, &joined, Span::default()) {
                return Some((joined, t, n));
            }
        }
        None
    }

    // ---------- expressions ----------

    fn expr_as(&mut self, e: &ast::Expr, want: &T, id: NodeId, scope: usize, locals: &[Local]) -> R<Expr> {
        let (x, t) = self.expr(e, Some(want), id, scope, locals)?;
        coerce(x, &t, want, e.span)
    }

    fn expr(&mut self, e: &ast::Expr, want: Option<&T>, id: NodeId, scope: usize, locals: &[Local]) -> R<(Expr, T)> {
        self.exprs += 1;
        if self.exprs > MAX_EXPRS {
            return err(
                "the program is too large: a `switch` in a `switch` or a component in a component repeats it",
                e.span,
            );
        }
        Ok(match &e.kind {
            ExprKind::Int(v) => (Expr::Const(Const::Int(*v)), T::Int),
            ExprKind::Real(v) => (Expr::Const(Const::Real(*v)), T::Real),
            ExprKind::Bool(v) => (Expr::Const(Const::Bool(*v)), T::Bool),
            ExprKind::Color(v) => (Expr::Const(Const::Color(*v)), T::Color),
            ExprKind::Str(parts) => {
                if let [ast::StrPart::Text(s)] = parts.as_slice() {
                    if let Some(T::Color) = want {
                        return match parse_color_str(s) {
                            Some(c) => Ok((Expr::Const(Const::Color(c)), T::Color)),
                            None => err(
                                format!("`{s}` is not a color; use #rgb, #rrggbb, #rrggbbaa or a name like \"white\""),
                                e.span,
                            ),
                        };
                    }
                    if let Some(T::Enum(vals)) = want {
                        return match vals.iter().find(|v| **v == s) {
                            Some(v) => Ok((Expr::Const(Const::Enum(v)), T::Enum(vals))),
                            None => err(format!("expected one of: {}", vals.join(", ")), e.span),
                        };
                    }
                    return Ok((Expr::Const(Const::Str(s.clone())), T::String));
                }
                let mut out = Vec::new();
                for p in parts {
                    match p {
                        ast::StrPart::Text(s) => out.push(Expr::Const(Const::Str(s.clone()))),
                        ast::StrPart::Expr(x) => {
                            let (xe, xt) = self.expr(x, None, id, scope, locals)?;
                            if matches!(xt, T::Void | T::List(_)) {
                                return err(format!("cannot put {} into text", xt.show()), x.span);
                            }
                            out.push(xe);
                        }
                    }
                }
                (Expr::Concat(out), T::String)
            }
            ExprKind::List(items) => {
                let item_want = match want {
                    Some(T::List(t)) => Some((**t).clone()),
                    _ => None,
                };
                let mut out = Vec::new();
                let mut ty = item_want.clone();
                for it in items {
                    let (x, t) = self.expr(it, ty.as_ref(), id, scope, locals)?;
                    match &ty {
                        Some(want) => out.push(coerce(x, &t, want, it.span)?),
                        None => {
                            ty = Some(t);
                            out.push(x);
                        }
                    }
                }
                let ty = ty.unwrap_or(T::Int);
                (Expr::List(out), T::List(Box::new(ty)))
            }
            ExprKind::Name(_) | ExprKind::Member(..) => match self.resolve(e, want, id, scope, locals)? {
                Resolved::Value(x, t) => (x, t),
                Resolved::Node(_) => {
                    return err("an element is not a value; use one of its properties", e.span);
                }
            },
            ExprKind::Index(list, idx) => {
                let (l, lt) = self.expr(list, None, id, scope, locals)?;
                match lt {
                    T::List(item) => {
                        let i = self.expr_as(idx, &T::Int, id, scope, locals)?;
                        (Expr::Index(Box::new(l), Box::new(i)), *item)
                    }
                    // `map[key]`: a string key, the value type comes out.
                    T::Map(item) => {
                        let i = self.expr_as(idx, &T::String, id, scope, locals)?;
                        (Expr::Index(Box::new(l), Box::new(i)), *item)
                    }
                    other => return err(format!("cannot index {}", other.show()), list.span),
                }
            }
            ExprKind::Call(callee, args) => self.call(callee, args, e.span, want, id, scope, locals)?,
            ExprKind::Unary(op, x) => match op {
                ast::UnOp::Not => (Expr::Unary(*op, Box::new(self.expr_as(x, &T::Bool, id, scope, locals)?)), T::Bool),
                ast::UnOp::Neg => {
                    let (xe, xt) = self.expr(x, want, id, scope, locals)?;
                    if !matches!(xt, T::Int | T::Real) {
                        return err(format!("cannot negate {}", xt.show()), x.span);
                    }
                    (Expr::Unary(*op, Box::new(xe)), xt)
                }
            },
            ExprKind::Binary(op, a, b) => self.binary(*op, a, b, e.span, id, scope, locals)?,
            ExprKind::Ternary(c, a, b) => {
                let c = self.expr_as(c, &T::Bool, id, scope, locals)?;
                let (ae, at) = self.expr(a, want, id, scope, locals)?;
                let (be, bt) = self.expr(b, want.or(Some(&at)), id, scope, locals)?;
                let t = unify(&at, &bt).ok_or_else(|| {
                    Diagnostic::new(
                        format!("both branches must have the same type: {} vs {}", at.show(), bt.show()),
                        e.span,
                    )
                })?;
                let ae = coerce(ae, &at, &t, a.span)?;
                let be = coerce(be, &bt, &t, b.span)?;
                (Expr::Ternary(Box::new(c), Box::new(ae), Box::new(be)), t)
            }
            // `{ … }` / `Json { … }`: build a JSON string from Weft values. The result is a
            // `string` (usable in bindings, http, storage); reading fields back comes with `model`.
            // `{ a: 1, b: 2 }` builds a `map<V>` when the context asks for one; otherwise it is
            // a JSON string (for `http`, storage, bindings).
            // `{ name: "Ann", age: 30 }` where a `model` is expected: every field must be present
            // and typed; unknown and duplicate keys are rejected. Built as a map (the model's
            // runtime shape), ordered by the model's field declaration order.
            ExprKind::Object(fields) if matches!(want, Some(T::Model(..))) => {
                let Some(T::Model(mname, decls)) = want else { unreachable!() };
                let mut seen = std::collections::HashSet::new();
                for (k, _) in fields {
                    if !seen.insert(k.name.as_str()) {
                        return err(format!("field `{}` is set twice", k.name), k.span);
                    }
                    if !decls.iter().any(|(n, _)| *n == k.name) {
                        return err(format!("model `{mname}` has no field `{}`", k.name), k.span);
                    }
                }
                let mut pairs = Vec::new();
                for (fname, fty) in decls.iter() {
                    let Some((_, val)) = fields.iter().find(|(k, _)| k.name == *fname) else {
                        return err(format!("missing field `{fname}` for model `{mname}`"), e.span);
                    };
                    let ve = self.expr_as(val, fty, id, scope, locals)?;
                    pairs.push(((*fname).to_string(), ve));
                }
                (Expr::Map(pairs), want.unwrap().clone())
            }
            ExprKind::Object(fields) if matches!(want, Some(T::Map(_))) => {
                let Some(T::Map(v)) = want else { unreachable!() };
                let mut pairs = Vec::new();
                let mut seen = std::collections::HashSet::new();
                for (k, val) in fields {
                    if !seen.insert(k.name.as_str()) {
                        return err(format!("key `{}` is set twice", k.name), k.span);
                    }
                    let ve = self.expr_as(val, v, id, scope, locals)?;
                    pairs.push((k.name.clone(), ve));
                }
                (Expr::Map(pairs), T::Map(v.clone()))
            }
            ExprKind::Object(_) => (Expr::Concat(self.json_encode(e, id, scope, locals)?), T::String),
            ExprKind::Switch { scrut, arms, default } => {
                self.switch(scrut, arms, default.as_deref(), e.span, want, id, scope, locals)?
            }
        })
    }

    /// Desugar `switch(x) { … }` into a ternary chain and lower that, so it reuses the
    /// normal type-unification and coercion. `else:` is the default; an `enum` scrutinee
    /// may omit it only when every case is covered (checked here).
    #[allow(clippy::too_many_arguments)]
    fn switch(
        &mut self,
        scrut: &ast::Expr,
        arms: &[ast::SwitchArm],
        default: Option<&ast::Expr>,
        span: Span,
        want: Option<&T>,
        id: NodeId,
        scope: usize,
        locals: &[Local],
    ) -> R<(Expr, T)> {
        if arms.is_empty() && default.is_none() {
            return err("`switch` needs at least one arm", span);
        }
        if arms.iter().map(|a| a.keys.len().max(1)).sum::<usize>() > MAX_KEYS {
            return err(format!("`switch` has more than {MAX_KEYS} keys; use a `map`"), span);
        }
        // The scrutinee's type decides how bare-name keys are read.
        let (_, st) = self.expr(scrut, None, id, scope, locals)?;
        // For a `string` scrutinee a bare key `error` means the string "error".
        let fix_key = |k: &ast::Expr| -> ast::Expr {
            if st == T::String
                && let ExprKind::Name(n) = &k.kind
            {
                ast::Expr { kind: ExprKind::Str(vec![ast::StrPart::Text(n.clone())]), span: k.span }
            } else {
                k.clone()
            }
        };
        // The fallback value, and the arms that still need a condition.
        let (base, cond_arms): (ast::Expr, &[ast::SwitchArm]) = match default {
            Some(d) => (d.clone(), arms),
            None => match &st {
                T::Enum(vals) => {
                    let mut covered: Vec<String> = Vec::new();
                    for arm in arms {
                        for k in &arm.keys {
                            match &k.kind {
                                ExprKind::Name(n) => covered.push(n.clone()),
                                // `Status.done` — a qualified enum value
                                ExprKind::Member(_, m) => covered.push(m.name.clone()),
                                ExprKind::Str(ps) => {
                                    if let [ast::StrPart::Text(s)] = ps.as_slice() {
                                        covered.push(s.clone());
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    let missing: Vec<&str> = vals.iter().copied().filter(|v| !covered.iter().any(|c| c == v)).collect();
                    if !missing.is_empty() {
                        return err(
                            format!("`switch` does not cover: {} (add them or an `else:`)", missing.join(", ")),
                            span,
                        );
                    }
                    let (last, rest) = arms.split_last().unwrap();
                    (last.value.clone(), rest)
                }
                _ => return err("`switch` needs an `else:` branch", span),
            },
        };
        // Right-fold the arms into nested ternaries: `cond ? value : rest`.
        let mut chain = base;
        for arm in cond_arms.iter().rev() {
            let mut cond: Option<ast::Expr> = None;
            for k in &arm.keys {
                let key = fix_key(k);
                let kspan = k.span;
                let eq = ast::Expr {
                    kind: ExprKind::Binary(ast::BinOp::Eq, Box::new(scrut.clone()), Box::new(key)),
                    span: kspan,
                };
                cond = Some(match cond {
                    None => eq,
                    Some(c) => ast::Expr { kind: ExprKind::Binary(ast::BinOp::Or, Box::new(c), Box::new(eq)), span },
                });
            }
            let cond = cond.ok_or_else(|| Diagnostic::new("a `switch` arm needs at least one key", span))?;
            chain = ast::Expr {
                kind: ExprKind::Ternary(Box::new(cond), Box::new(arm.value.clone()), Box::new(chain)),
                span,
            };
        }
        self.expr(&chain, want, id, scope, locals)
    }

    /// The `Concat` parts that render `e` as JSON. Recurses into object and list literals;
    /// scalars are encoded by type (strings quoted, numbers/bools as-is).
    fn json_encode(&mut self, e: &ast::Expr, id: NodeId, scope: usize, locals: &[Local]) -> R<Vec<Expr>> {
        let s = |t: &str| Expr::Const(Const::Str(t.to_string()));
        match &e.kind {
            ExprKind::Object(fields) => {
                let mut out = vec![s("{")];
                for (i, (key, value)) in fields.iter().enumerate() {
                    if i > 0 {
                        out.push(s(","));
                    }
                    out.push(s(&format!("{}:", json_quote(&key.name))));
                    out.extend(self.json_encode(value, id, scope, locals)?);
                }
                out.push(s("}"));
                Ok(out)
            }
            ExprKind::List(items) => {
                let mut out = vec![s("[")];
                for (i, it) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(s(","));
                    }
                    out.extend(self.json_encode(it, id, scope, locals)?);
                }
                out.push(s("]"));
                Ok(out)
            }
            _ => {
                let (xe, xt) = self.expr(e, None, id, scope, locals)?;
                match xt {
                    // A constant string can be escaped now; a dynamic one is quoted as-is for
                    // this first version (full runtime escaping comes with the `model` work).
                    T::String => match &xe {
                        Expr::Const(Const::Str(lit)) => Ok(vec![Expr::Const(Const::Str(json_quote(lit)))]),
                        _ => Ok(vec![Expr::Const(Const::Str("\"".into())), xe, Expr::Const(Const::Str("\"".into()))]),
                    },
                    T::Int | T::Real | T::Bool => Ok(vec![xe]),
                    // A color serializes as its `"#rrggbbaa"` string (backend-independent).
                    T::Color => match &xe {
                        Expr::Const(Const::Color(c)) => Ok(vec![Expr::Const(Const::Str(format!("\"#{c:08x}\"")))]),
                        _ => err("only a constant color can go into a Json value for now", e.span),
                    },
                    other => err(format!("{} is not allowed in a Json value yet", other.show()), e.span),
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn binary(
        &mut self,
        op: BinOp,
        a: &ast::Expr,
        b: &ast::Expr,
        span: Span,
        id: NodeId,
        scope: usize,
        locals: &[Local],
    ) -> R<(Expr, T)> {
        use BinOp::*;
        if matches!(op, And | Or) {
            let ae = self.expr_as(a, &T::Bool, id, scope, locals)?;
            let be = self.expr_as(b, &T::Bool, id, scope, locals)?;
            return Ok((Expr::Binary(op, T::Bool, Box::new(ae), Box::new(be)), T::Bool));
        }
        let (ae, at) = self.expr(a, None, id, scope, locals)?;
        let (be, bt) = self.expr(b, Some(&at), id, scope, locals)?;
        if op == Add && (at == T::String || bt == T::String) {
            return Ok((Expr::Concat(vec![ae, be]), T::String));
        }
        let numeric = |t: &T| matches!(t, T::Int | T::Real);
        match op {
            Add | Sub | Mul | Div | Rem => {
                if !numeric(&at) || !numeric(&bt) {
                    return err(format!("cannot apply arithmetic to {} and {}", at.show(), bt.show()), span);
                }
                let t = if op == Div || at == T::Real || bt == T::Real { T::Real } else { T::Int };
                let ae = coerce(ae, &at, &t, a.span)?;
                let be = coerce(be, &bt, &t, b.span)?;
                Ok((Expr::Binary(op, t.clone(), Box::new(ae), Box::new(be)), t))
            }
            Lt | Gt | Le | Ge | Eq | Ne => {
                let ordered = matches!(op, Lt | Gt | Le | Ge);
                let t = unify(&at, &bt)
                    .filter(|t| !ordered || numeric(t) || *t == T::String)
                    .ok_or_else(|| Diagnostic::new(format!("cannot compare {} and {}", at.show(), bt.show()), span))?;
                let ae = coerce(ae, &at, &t, a.span)?;
                let be = coerce(be, &bt, &t, b.span)?;
                Ok((Expr::Binary(op, t, Box::new(ae), Box::new(be)), T::Bool))
            }
            And | Or => unreachable!(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn call(
        &mut self,
        callee: &ast::Expr,
        args: &[ast::Expr],
        span: Span,
        want: Option<&T>,
        id: NodeId,
        scope: usize,
        locals: &[Local],
    ) -> R<(Expr, T)> {
        // `toJson` / `fromJson` are typed specially: `toJson` takes a value of any type and gives a
        // string; `fromJson` takes a string and gives whatever the context asks for (model/map/list).
        if let ExprKind::Name(n) = &callee.kind
            && !locals.iter().any(|l| &l.name == n)
        {
            match n.as_str() {
                "toJson" => {
                    if args.len() != 1 {
                        return err("`toJson` takes 1 argument(s)", span);
                    }
                    let (x, _) = self.expr(&args[0], None, id, scope, locals)?;
                    return Ok((Expr::Call("toJson", vec![x]), T::String));
                }
                // `dbg(x)` prints x and returns it unchanged, so it keeps x's type.
                "dbg" => {
                    if args.len() != 1 {
                        return err("`dbg` takes 1 argument(s)", span);
                    }
                    let (x, xt) = self.expr(&args[0], want, id, scope, locals)?;
                    return Ok((Expr::Call("dbg", vec![x]), xt));
                }
                "fromJson" => {
                    if args.len() != 1 {
                        return err("`fromJson` takes 1 argument(s)", span);
                    }
                    let out = match want {
                        Some(t) if matches!(t, T::Model(..) | T::Map(_) | T::List(_)) => t.clone(),
                        _ => {
                            return err(
                                "`fromJson` needs a typed context: assign it to a `model`, `map`, or `list`",
                                span,
                            );
                        }
                    };
                    let s = self.expr_as(&args[0], &T::String, id, scope, locals)?;
                    return Ok((Expr::Call("fromJson", vec![s]), out));
                }
                // `range(end)`, `range(start, end)` or `range(start, end, step)` → list<int>.
                "range" => {
                    if args.is_empty() || args.len() > 3 {
                        return err("`range` takes 1 to 3 argument(s)", span);
                    }
                    let mut out = Vec::new();
                    for a in args {
                        out.push(self.expr_as(a, &T::Int, id, scope, locals)?);
                    }
                    return Ok((Expr::Call("range", out), T::List(Box::new(T::Int))));
                }
                // `len(x)` → int, for a list or a string.
                "len" => {
                    if args.len() != 1 {
                        return err("`len` takes 1 argument(s)", span);
                    }
                    let (x, xt) = self.expr(&args[0], None, id, scope, locals)?;
                    match xt {
                        T::List(_) | T::String => return Ok((Expr::Call("len", vec![x]), T::Int)),
                        other => {
                            return err(format!("`len` needs a list or string, found {}", other.show()), args[0].span);
                        }
                    }
                }
                // `first(list)` / `last(list)` → the element type.
                "first" | "last" => {
                    if args.len() != 1 {
                        return err(format!("`{n}` takes 1 argument(s)"), span);
                    }
                    let (x, xt) = self.expr(&args[0], None, id, scope, locals)?;
                    let elem = match xt {
                        T::List(e) => *e,
                        other => return err(format!("`{n}` needs a list, found {}", other.show()), args[0].span),
                    };
                    let fname: &'static str = if n == "first" { "first" } else { "last" };
                    return Ok((Expr::Call(fname, vec![x]), elem));
                }
                "polyline" => {
                    let [values, low, high] = args else { return err("`polyline` takes 3 argument(s)", span) };
                    let (x, xt) = self.expr(values, None, id, scope, locals)?;
                    if !matches!(&xt, T::List(e) if matches!(**e, T::Int | T::Real)) {
                        return err(format!("`polyline` needs a list of numbers, found {}", xt.show()), values.span);
                    }
                    let low = self.expr_as(low, &T::Real, id, scope, locals)?;
                    let high = self.expr_as(high, &T::Real, id, scope, locals)?;
                    return Ok((Expr::Call("polyline", vec![x, low, high]), T::Void));
                }
                // List helpers, typed by their list argument's element type.
                "sum" | "avg" | "sorted" | "reversed" | "join" => {
                    let want_args = if n == "join" { 2 } else { 1 };
                    if args.len() != want_args {
                        return err(format!("`{n}` takes {want_args} argument(s)"), span);
                    }
                    let (x, xt) = self.expr(&args[0], None, id, scope, locals)?;
                    let elem = match xt {
                        T::List(e) => *e,
                        other => return err(format!("`{n}` needs a list, found {}", other.show()), args[0].span),
                    };
                    let ret = match n.as_str() {
                        "sum" => match elem {
                            T::Int => T::Int,
                            T::Real => T::Real,
                            other => {
                                return err(
                                    format!("`sum` needs a list of numbers, found list<{}>", other.show()),
                                    span,
                                );
                            }
                        },
                        "avg" => match elem {
                            T::Int | T::Real => T::Real,
                            other => {
                                return err(
                                    format!("`avg` needs a list of numbers, found list<{}>", other.show()),
                                    span,
                                );
                            }
                        },
                        "sorted" => match elem {
                            T::Int | T::Real | T::String => T::List(Box::new(elem)),
                            other => {
                                return err(
                                    format!(
                                        "`sorted` needs a list of numbers or strings, found list<{}>",
                                        other.show()
                                    ),
                                    span,
                                );
                            }
                        },
                        "reversed" => T::List(Box::new(elem)),
                        "join" => {
                            let sep = self.expr_as(&args[1], &T::String, id, scope, locals)?;
                            return Ok((Expr::Call("join", vec![x, sep]), T::String));
                        }
                        _ => unreachable!(),
                    };
                    let fname: &'static str = match n.as_str() {
                        "sum" => "sum",
                        "avg" => "avg",
                        "sorted" => "sorted",
                        "reversed" => "reversed",
                        _ => unreachable!(),
                    };
                    return Ok((Expr::Call(fname, vec![x]), ret));
                }
                // `append(list, x)` / `without(list, x)` → a new list with `x` added or removed.
                "append" | "without" => {
                    if args.len() != 2 {
                        return err(format!("`{n}` takes 2 argument(s)"), span);
                    }
                    let (x, xt) = self.expr(&args[0], None, id, scope, locals)?;
                    let elem = match xt {
                        T::List(e) => *e,
                        other => {
                            return err(format!("`{n}` needs a list, found {}", other.show()), args[0].span);
                        }
                    };
                    let y = self.expr_as(&args[1], &elem, id, scope, locals)?;
                    let fname: &'static str = if n == "append" { "append" } else { "without" };
                    return Ok((Expr::Call(fname, vec![x, y]), T::List(Box::new(elem))));
                }
                // `contains`/`indexOf` work on a list (membership / position) as well as a string
                // (substring). The first argument decides which; the second must match the element.
                "contains" | "indexOf" => {
                    if args.len() != 2 {
                        return err(format!("`{n}` takes 2 argument(s)"), span);
                    }
                    let (x, xt) = self.expr(&args[0], None, id, scope, locals)?;
                    let fname: &'static str = if n == "contains" { "contains" } else { "indexOf" };
                    let ret = if n == "contains" { T::Bool } else { T::Int };
                    match xt {
                        T::List(elem) => {
                            let y = self.expr_as(&args[1], &elem, id, scope, locals)?;
                            return Ok((Expr::Call(fname, vec![x, y]), ret));
                        }
                        T::String => {
                            let y = self.expr_as(&args[1], &T::String, id, scope, locals)?;
                            return Ok((Expr::Call(fname, vec![x, y]), ret));
                        }
                        other => {
                            return err(format!("`{n}` needs a list or string, found {}", other.show()), args[0].span);
                        }
                    }
                }
                _ => {}
            }
        }
        // Built-in function?
        if let ExprKind::Name(n) = &callee.kind
            && !locals.iter().any(|l| &l.name == n)
            && let Some(f) = schema::function(n)
        {
            if args.len() != f.params.len() {
                return err(format!("`{n}` takes {} argument(s)", f.params.len()), span);
            }
            let mut out = Vec::new();
            for (a, t) in args.iter().zip(f.params) {
                out.push(self.expr_as(a, &T::from_schema(*t), id, scope, locals)?);
            }
            let ret = f.ret.map(T::from_schema).unwrap_or(T::Void);
            return Ok((Expr::Call(f.name, out), ret));
        }
        // Signal emit: `reset()` or `root.reset()`.
        let (node, sig_name, sig_span) = match &callee.kind {
            ExprKind::Name(n) => match self.find_signal_in_scope(id, scope, n) {
                Some(node) => (node, n.clone(), callee.span),
                None => {
                    let names = schema::FUNCTIONS.iter().map(|f| f.name);
                    return err(format!("unknown function or signal `{n}`{}", suggest(n, names)), callee.span);
                }
            },
            ExprKind::Member(base, m) => match self.resolve(base, None, id, scope, locals)? {
                Resolved::Node(node) => (node, m.name.clone(), m.span),
                Resolved::Value(..) => {
                    return err("only signals and built-in functions can be called", callee.span);
                }
            },
            _ => {
                return err("only signals and built-in functions can be called", callee.span);
            }
        };
        let params: Vec<T> = if let Some(s) = self.def(node).signal(&sig_name) {
            s.params.iter().map(|(_, t)| T::from_schema(*t)).collect()
        } else if let Some(s) = self.nodes[node].custom_signals.iter().find(|s| s.name == sig_name) {
            s.params.iter().map(|(_, t)| t.clone()).collect()
        } else {
            return err(format!("`{}` has no signal `{sig_name}`", self.nodes[node].written_as), sig_span);
        };
        if args.len() != params.len() {
            return err(format!("`{sig_name}` takes {} argument(s)", params.len()), span);
        }
        let mut out = Vec::new();
        for (a, t) in args.iter().zip(&params) {
            out.push(self.expr_as(a, t, id, scope, locals)?);
        }
        Ok((Expr::Emit(node, sig_name, out), T::Void))
    }

    fn find_signal_in_scope(&self, id: NodeId, scope: usize, name: &str) -> Option<NodeId> {
        let mut cur = Some(id);
        while let Some(n) = cur {
            if self.nodes[n].custom_signals.iter().any(|s| s.name == name)
                || (n == id && self.def(n).signal(name).is_some())
            {
                return Some(n);
            }
            if n == self.scopes[scope].root {
                break;
            }
            cur = self.nodes[n].parent;
        }
        None
    }

    /// Resolve a name or member chain to a node or a value.
    fn resolve(&mut self, e: &ast::Expr, want: Option<&T>, id: NodeId, scope: usize, locals: &[Local]) -> R<Resolved> {
        // Flatten `a.b.c` into [a, b, c] when the chain starts with a plain name.
        let mut names: Vec<&Ident> = Vec::new();
        let mut cur = e;
        let head_name;
        loop {
            match &cur.kind {
                ExprKind::Member(base, m) => {
                    names.push(m);
                    cur = base;
                }
                ExprKind::Name(n) => {
                    head_name = n.clone();
                    break;
                }
                _ => {
                    // Member access on a computed value, e.g. `(list).length`.
                    let ExprKind::Member(base, m) = &e.kind else {
                        let (x, t) = self.expr(e, want, id, scope, locals)?;
                        return Ok(Resolved::Value(x, t));
                    };
                    let (b, bt) = self.expr(base, None, id, scope, locals)?;
                    return value_member(b, bt, m).map(|(x, t)| Resolved::Value(x, t));
                }
            }
        }
        names.reverse();
        let head = Ident { name: head_name.clone(), span: cur.span };
        let rest: Vec<&Ident> = names;

        // `Color.red` — a named color, the same set as the string names.
        if head_name == "Color" && rest.len() == 1 {
            return match NAMED_COLORS.iter().find(|(n, _)| *n == rest[0].name) {
                Some((_, c)) => Ok(Resolved::Value(Expr::Const(Const::Color(*c)), T::Color)),
                None => {
                    let names = NAMED_COLORS.iter().map(|(n, _)| *n);
                    err(format!("no color `{}`{}", rest[0].name, suggest(&rest[0].name, names)), rest[0].span)
                }
            };
        }

        // locals
        if let Some(l) = locals.iter().rev().find(|l| l.name == head_name) {
            return self.value_chain(Expr::Local(l.id), l.ty.clone(), &rest);
        }
        // `theme.primary`: a token of the current theme (resolved when drawing)
        if head_name == "theme"
            && !self.scopes[scope].ids.contains_key("theme")
            && self.find_prop(id, &[&head]).is_none()
        {
            let [token] = rest.as_slice() else {
                return err("write a theme token as `theme.name`, e.g. `theme.primary`", head.span);
            };
            let Some((is_color, c, r)) = schema::theme_token_value(&token.name) else {
                let hint = suggest(&token.name, schema::THEME_TOKENS.iter().map(|t| t.0));
                return err(format!("unknown theme token `{}`{hint}", token.name), token.span);
            };
            return Ok(if is_color {
                Resolved::Value(Expr::Const(Const::Color(c)), T::Color)
            } else {
                Resolved::Value(Expr::Const(Const::Real(r)), T::Real)
            });
        }
        // `EnumName.variant` -> an enum constant
        if let Some(vals) = self.enums.get(&head_name).copied() {
            let [variant] = rest.as_slice() else {
                return err(format!("write an enum value as `{head_name}.variant`"), head.span);
            };
            return match vals.iter().copied().find(|v| *v == variant.name) {
                Some(v) => Ok(Resolved::Value(Expr::Const(Const::Enum(v)), T::Enum(vals))),
                None => err(
                    format!("enum `{head_name}` has no variant `{}` (one of: {})", variant.name, vals.join(", ")),
                    variant.span,
                ),
            };
        }
        // `StoreName.prop` -> a global store's property (readable and writable from any scope).
        if let Some(&store_node) = self.stores.get(&head_name) {
            let Some((first, chain)) = rest.split_first() else {
                return err(format!("write a store property as `{head_name}.prop`"), head.span);
            };
            let Some(p) = self.nodes[store_node].custom_props.iter().find(|p| p.name == first.name) else {
                let names = self.nodes[store_node].custom_props.iter().map(|p| p.name.as_str());
                return err(
                    format!("store `{head_name}` has no property `{}`{}", first.name, suggest(&first.name, names)),
                    first.span,
                );
            };
            let (ty, name) = (p.ty.clone(), p.name.clone());
            return self.value_chain(Expr::Prop(store_node, name), ty, chain);
        }

        // node references
        let node = match head_name.as_str() {
            "self" => Some(id),
            "parent" => match self.nodes[id].parent {
                Some(p) => Some(p),
                None => return err("the root element has no parent", head.span),
            },
            _ => self.scopes[scope].ids.get(&head_name).copied(),
        };
        if let Some(target) = node
            && !self.block_visible(self.node_block[target], self.node_block[id])
        {
            return err(
                format!("`{head_name}` is inside an `if`/`for` block and cannot be used from outside it"),
                head.span,
            );
        }
        if let Some(node) = node {
            if rest.is_empty() {
                return Ok(Resolved::Node(node));
            }
            return self.node_chain(node, &rest);
        }
        // properties of this element, then custom properties of enclosing elements up to the scope root
        let mut all = vec![&head];
        all.extend(rest.iter().copied());
        let mut n = Some(id);
        while let Some(cur) = n {
            let found = if cur == id {
                self.find_prop(cur, &all).filter(|(name, _, used)| {
                    // `text: text` reads the enclosing `text` (see `binding_of`).
                    !(*used == all.len() && self.binding_of.as_ref().is_some_and(|(b, p)| *b == id && p == name))
                })
            } else {
                self.nodes[cur]
                    .custom_props
                    .iter()
                    .find(|p| p.name == head_name)
                    .map(|p| (p.name.clone(), p.ty.clone(), 1))
            };
            if let Some((name, ty, used)) = found {
                return self.value_chain(Expr::Prop(cur, name), ty, &all[used..]);
            }
            if cur == self.scopes[scope].root {
                break;
            }
            n = self.nodes[cur].parent;
        }
        // A bare color name where a color is expected: `color: red` (same set as `Color.red`).
        if rest.is_empty()
            && matches!(want, Some(T::Color))
            && let Some((_, c)) = NAMED_COLORS.iter().find(|(n, _)| *n == head_name)
        {
            return Ok(Resolved::Value(Expr::Const(Const::Color(*c)), T::Color));
        }
        // enum value
        if rest.is_empty()
            && let Some(T::Enum(vals)) = want
            && let Some(v) = vals.iter().find(|v| **v == head_name)
        {
            return Ok(Resolved::Value(Expr::Const(Const::Enum(v)), T::Enum(vals)));
        }
        if let Some(T::Enum(vals)) = want {
            return err(format!("expected one of: {}", vals.join(", ")), head.span);
        }
        let mut cands: Vec<&str> = self.scopes[scope].ids.keys().map(|s| s.as_str()).collect();
        cands.extend(locals.iter().map(|l| l.name.as_str()));
        cands.extend(self.def(id).all_props().map(|p| p.name));
        let mut n = self.nodes[id].parent;
        while let Some(cur) = n {
            cands.extend(self.nodes[cur].custom_props.iter().map(|p| p.name.as_str()));
            if cur == self.scopes[scope].root {
                break;
            }
            n = self.nodes[cur].parent;
        }
        let hint = match suggest(&head_name, cands.into_iter()) {
            none if none.is_empty() && matches!(want, Some(T::String)) && head_name.starts_with(char::is_uppercase) => {
                format!("; text is written in quotes: \"{head_name}\"")
            }
            hint => hint,
        };
        err(format!("unknown name `{head_name}`{hint}"), head.span)
    }

    /// Is block `target` the same as or an ancestor of block `from`?
    fn block_visible(&self, target: usize, from: usize) -> bool {
        let mut cur = Some(from);
        while let Some(b) = cur {
            if b == target {
                return true;
            }
            cur = self.blocks[b];
        }
        false
    }

    fn node_chain(&self, node: NodeId, rest: &[&Ident]) -> R<Resolved> {
        match self.find_prop(node, rest) {
            Some((name, ty, used)) => self.value_chain(Expr::Prop(node, name), ty, &rest[used..]),
            None => {
                let first = rest[0];
                self.prop_type(node, &first.name, first.span)?;
                unreachable!()
            }
        }
    }

    fn value_chain(&self, mut x: Expr, mut t: T, rest: &[&Ident]) -> R<Resolved> {
        // Reading `width`/`height` gives the size after layout (like QML), not the requested size.
        if let Expr::Prop(n, name) = &x
            && (name == "width" || name == "height")
            && self.nodes[*n].custom_props.iter().all(|p| &p.name != name)
        {
            let actual = if name == "width" { "actualWidth" } else { "actualHeight" };
            x = Expr::Prop(*n, actual.to_string());
        }
        for m in rest {
            (x, t) = value_member(x, t, m)?;
        }
        Ok(Resolved::Value(x, t))
    }
}

fn value_member(x: Expr, t: T, m: &Ident) -> R<(Expr, T)> {
    match (&t, m.name.as_str()) {
        (T::List(_) | T::Map(_) | T::String, "length") => Ok((Expr::Len(Box::new(x)), T::Int)),
        // `u.field` on a model: look up the field's type, read it by key at runtime.
        (T::Model(name, fields), field) => match fields.iter().find(|(n, _)| *n == field) {
            Some((_, ft)) => {
                Ok((Expr::Index(Box::new(x), Box::new(Expr::Const(Const::Str(field.to_string())))), ft.clone()))
            }
            None => {
                let has = fields.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ");
                err(format!("model `{name}` has no field `{field}` (fields: {has})"), m.span)
            }
        },
        _ => err(format!("{} has no member `{}`", t.show(), m.name), m.span),
    }
}

fn unify(a: &T, b: &T) -> Option<T> {
    match (a, b) {
        _ if a == b => Some(a.clone()),
        (T::Int, T::Real) | (T::Real, T::Int) => Some(T::Real),
        (T::String, T::Color) | (T::Color, T::String) => Some(T::Color),
        _ => None,
    }
}

fn coerce(x: Expr, have: &T, want: &T, span: Span) -> R<Expr> {
    if have == want {
        return Ok(x);
    }
    match (have, want) {
        (T::Int, T::Real) => Ok(match x {
            Expr::Const(Const::Int(v)) => Expr::Const(Const::Real(v as f64)),
            x => Expr::ToReal(Box::new(x)),
        }),
        (T::String, T::Color) => Ok(Expr::ParseColor(Box::new(x))),
        (_, T::String) if !matches!(have, T::Void | T::List(_)) => Ok(Expr::Concat(vec![x])),
        (T::List(a), T::List(b)) if matches!(x, Expr::List(ref v) if v.is_empty()) || a == b => Ok(x),
        _ => {
            let quoted = match (&x, want) {
                (Expr::Const(Const::Str(s)), T::Int | T::Real) => s.parse::<f64>().is_ok(),
                (Expr::Const(Const::Str(s)), T::Bool) => s == "true" || s == "false",
                _ => false,
            };
            let hint = if quoted { "; write it without quotes" } else { "" };
            err(format!("expected {}, found {}{hint}", want.show(), have.show()), span)
        }
    }
}

/// CSS-like named colors accepted in strings, e.g. `color: "white"`.
pub const NAMED_COLORS: &[(&str, u32)] = &[
    ("transparent", 0x00000000),
    ("black", 0x000000ff),
    ("white", 0xffffffff),
    ("gray", 0x808080ff),
    ("red", 0xff0000ff),
    ("green", 0x008000ff),
    ("blue", 0x0000ffff),
    ("yellow", 0xffff00ff),
    ("orange", 0xffa500ff),
    ("purple", 0x800080ff),
    ("cyan", 0x00ffffff),
    ("magenta", 0xff00ffff),
];

pub fn parse_color_str(s: &str) -> Option<u32> {
    if let Some((_, c)) = NAMED_COLORS.iter().find(|(n, _)| *n == s) {
        return Some(*c);
    }
    let hex = s.strip_prefix('#')?;
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(hex, 16).ok()?;
    let nib = |v: u32, n: u32| (0..n).rev().fold(0, |acc, k| (acc << 8) | (((v >> (k * 4)) & 0xf) * 0x11));
    Some(match hex.len() {
        3 => (nib(v, 3) << 8) | 0xff,
        4 => nib(v, 4),
        6 => (v << 8) | 0xff,
        8 => v,
        _ => return None,
    })
}

fn join(path: &[Ident]) -> String {
    path.iter().map(|i| i.name.as_str()).collect::<Vec<_>>().join(".")
}

/// A string as a JSON string literal, with quotes and the required escapes.
fn json_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn path_span(path: &[Ident]) -> Span {
    path[0].span.to(path[path.len() - 1].span)
}

fn handler_name(signal: &str) -> String {
    let mut c = signal.chars();
    let first: String = c.next().map(|f| f.to_uppercase().collect()).unwrap_or_default();
    format!("on{first}{}", c.as_str())
}

/// ` (did you mean `x`?)` for an unknown name, or nothing.
pub fn suggest_pub<'n>(name: &str, names: impl Iterator<Item = &'n str>) -> String {
    suggest(name, names)
}
