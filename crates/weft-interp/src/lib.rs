//! Interpreter: turns a compiled `ir::Program` into a live `weft_runtime` element tree.
//! Same runtime as generated code, so behaviour matches; used for `weft preview` and hot reload.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use weft_compiler::ir::{self, AssignOp, BinOp, Child, Const, Expr, NodeId, Program, Stmt, T, UnOp};
use weft_runtime::reactive::untracked;
use weft_runtime::value::parse_color;
use weft_runtime::{Node, NodeList, NodeRc, Prop, Value, builtins, ops, schema};

/// Compile `.weft` source and build its element tree. Errors are rendered with file/line/column.
pub fn load(name: &str, src: &str) -> Result<NodeRc, String> {
    let prog = weft_compiler::compile_str(src).map_err(|d| weft_compiler::SourceFile::new(name, src).render(&d))?;
    Ok(instantiate(Rc::new(prog)))
}

/// Compile a `.weft` file (with imports, `components/` and `file(...)`) and build its tree.
/// Also returns every file it was built from, for hot reload.
pub fn load_file(path: &std::path::Path) -> Result<(NodeRc, Vec<std::path::PathBuf>), String> {
    let c = weft_compiler::compile_file(path)?;
    Ok((instantiate(Rc::new(c.program)), c.deps))
}

/// Build the element tree of a compiled program.
pub fn instantiate(prog: Rc<Program>) -> NodeRc {
    for t in &prog.themes {
        let toks: Vec<(&str, weft_runtime::theme::TokenValue)> = t
            .tokens
            .iter()
            .map(|(k, v)| {
                let v = match v {
                    ir::ThemeValue::Color(c) => weft_runtime::theme::TokenValue::Color(*c),
                    ir::ThemeValue::Real(r) => weft_runtime::theme::TokenValue::Real(*r as f32),
                };
                (k.as_str(), v)
            })
            .collect();
        weft_runtime::theme::register(&t.name, &t.base, &toks);
    }
    let env = Env::new(None);
    let mut wire = Vec::new();
    // Global `store` singletons are built into the root env first, so `Store.prop` resolves from
    // any scope. They are not placed in the render tree; the root keeps them.
    let stores: Vec<NodeRc> = prog.stores.iter().map(|&id| build(&prog, id, &env, &mut wire)).collect();
    let root = build(&prog, prog.root, &env, &mut wire);
    for (n, id, env) in wire {
        connect(&prog, &n, id, &env);
    }
    for store in stores {
        root.keep(store);
    }
    weft_runtime::flush();
    root
}

/// Copy state (user properties of the root that are not bound) from `old` to `new` after a reload.
pub fn carry_state(old: &NodeRc, new: &NodeRc, prog_old_custom: &[String]) {
    for name in prog_old_custom {
        if let (Some(o), Some(n)) = (old.prop(name), new.prop(name))
            && !o.has_binding()
            && !n.has_binding()
        {
            let v = o.get_untracked();
            if std::mem::discriminant(&v) == std::mem::discriminant(&n.get_untracked()) {
                n.set(v);
            }
        }
    }
}

/// What the closures of a program see. Elements are held weakly, or the tree would hold itself.
struct Env {
    nodes: RefCell<HashMap<NodeId, Weak<Node>>>,
    locals: RefCell<HashMap<ir::LocalId, Prop<Value>>>,
    parent: Option<Rc<Env>>,
}

impl Env {
    fn new(parent: Option<Rc<Env>>) -> Rc<Env> {
        Rc::new(Env { nodes: RefCell::new(HashMap::new()), locals: RefCell::new(HashMap::new()), parent })
    }
    /// None if the UI is already gone.
    fn node(&self, id: NodeId) -> Option<NodeRc> {
        if let Some(n) = self.nodes.borrow().get(&id) {
            return n.upgrade();
        }
        self.parent.as_ref().expect("node in scope").node(id)
    }
    fn local(&self, id: ir::LocalId) -> Prop<Value> {
        if let Some(l) = self.locals.borrow().get(&id) {
            return l.clone();
        }
        self.parent.as_ref().expect("local in scope").local(id)
    }
}

fn default_of(t: &T) -> Value {
    match t {
        T::Int => Value::Int(0),
        T::Real => Value::Real(0.0),
        T::Bool => Value::Bool(false),
        T::String => Value::str(""),
        T::Color => Value::Color(0),
        T::Enum(v) => Value::Enum(v[0]),
        T::List(_) => Value::List(Rc::new(Vec::new())),
        T::Map(_) => Value::Map(Rc::new(Vec::new())),
        T::Model(_, fields) => {
            Value::Map(Rc::new(fields.iter().map(|(n, ft)| ((*n).into(), default_of(ft))).collect()))
        }
        T::Void => Value::Void,
    }
}

type Wire = Vec<(NodeRc, NodeId, Rc<Env>)>;
/// One `for` instance: item, index, and the holder of its nodes.
type Instance = (Prop<Value>, Prop<Value>, NodeRc);

/// Phase 1: create the node and its static subtree (so ids resolve regardless of order).
fn build(prog: &Rc<Program>, id: NodeId, env: &Rc<Env>, wire: &mut Wire) -> NodeRc {
    let ir = prog.node(id);
    let def = schema::element(ir.kind).expect("known element");
    if ir.kind == "FileDialog" {
        weft_runtime::dialogs::use_system();
    }
    let node = Node::with_id(def, ir.written_as.clone(), ir.id_name.clone());
    for p in &ir.custom_props {
        node.add_prop(&p.name, default_of(&p.ty));
    }
    env.nodes.borrow_mut().insert(id, Rc::downgrade(&node));
    wire.push((node.clone(), id, env.clone()));
    if prog.lazy_rows(id) {
        add_lazy_rows(prog, &node, &ir.children[0], env);
        return node;
    }
    for c in &ir.children {
        add_child(prog, &node, c, env, wire);
    }
    node
}

/// The `for` of a ListView that creates its rows as they come into view.
fn add_lazy_rows(prog: &Rc<Program>, list: &NodeRc, c: &Child, env: &Rc<Env>) {
    let Child::For { model, item, index, body, .. } = c else { return };
    let slot: Prop<NodeList> = Prop::new(NodeList::default());
    let (prog1, env1, model) = (prog.clone(), env.clone(), model.clone());
    let (prog, env, item, index, body) = (prog.clone(), env.clone(), *item, *index, body.clone());
    weft_runtime::lazy::bind_rows(
        list,
        &slot,
        move || eval(&prog1, &model, &env1),
        move |ip, xp| {
            let row = Env::new(Some(env.clone()));
            row.locals.borrow_mut().insert(item, ip);
            if let Some(ix) = index {
                row.locals.borrow_mut().insert(ix, xp);
            }
            build_body(&prog, &body, &row)
        },
    );
    list.add_dynamic(slot);
}

fn add_child(prog: &Rc<Program>, parent: &NodeRc, c: &Child, env: &Rc<Env>, wire: &mut Wire) {
    match c {
        Child::Node(cid) => {
            let n = build(prog, *cid, env, wire);
            parent.add_child(n);
        }
        Child::If { cond, then, otherwise } => {
            let slot: Prop<NodeList> = Prop::new(NodeList::default());
            let cache: Rc<RefCell<[Option<NodeRc>; 2]>> = Rc::new(RefCell::new([None, None]));
            let (prog2, env2, parent2) = (prog.clone(), env.clone(), Rc::downgrade(parent));
            let (cond, branches) = (cond.clone(), [then.clone(), otherwise.clone()]);
            slot.bind(move || {
                let which = if eval(&prog2, &cond, &env2).as_bool() { 0 } else { 1 };
                let built = cache.borrow()[which].clone();
                let body = built.unwrap_or_else(|| {
                    let b = untracked(|| build_body(&prog2, &branches[which], &env2));
                    cache.borrow_mut()[which] = Some(b.clone());
                    b
                });
                NodeList(Rc::new(body.body(&parent2)))
            });
            parent.add_dynamic(slot);
        }
        Child::For { model, item, index, filter, body } => {
            let slot: Prop<NodeList> = Prop::new(NodeList::default());
            let instances: Rc<RefCell<Vec<Instance>>> = Rc::new(RefCell::new(Vec::new()));
            let (prog2, env2, parent2) = (prog.clone(), env.clone(), Rc::downgrade(parent));
            let (model, item, index, body) = (model.clone(), *item, *index, body.clone());
            let filter = filter.clone();
            slot.bind(move || {
                let m = eval(&prog2, &model, &env2);
                let items = ops::items(&m);
                untracked(|| {
                    let mut inst = instances.borrow_mut();
                    inst.truncate(items.len());
                    for (i, v) in items.iter().enumerate() {
                        if let Some((ip, xp, _)) = inst.get(i) {
                            ip.set(v.clone());
                            xp.set(Value::Int(i as i64));
                            continue;
                        }
                        if weft_runtime::node::crowded() {
                            break;
                        }
                        let child_env = Env::new(Some(env2.clone()));
                        let ip = Prop::new(v.clone());
                        let xp = Prop::new(Value::Int(i as i64));
                        child_env.locals.borrow_mut().insert(item, ip.clone());
                        if let Some(ix) = index {
                            child_env.locals.borrow_mut().insert(ix, xp.clone());
                        }
                        let nodes = build_body(&prog2, &body, &child_env);
                        inst.push((ip, xp, nodes));
                    }
                });
                {
                    let inst = instances.borrow();
                    // Keep an instance's nodes only if the (optional) filter holds for its item.
                    let mut flat: Vec<NodeRc> = Vec::new();
                    for (ip, xp, nodes) in inst.iter() {
                        let keep = match &filter {
                            Some(f) => {
                                let fe = Env::new(Some(env2.clone()));
                                fe.locals.borrow_mut().insert(item, ip.clone());
                                if let Some(ix) = index {
                                    fe.locals.borrow_mut().insert(ix, xp.clone());
                                }
                                eval(&prog2, f, &fe).as_bool()
                            }
                            None => true,
                        };
                        if keep {
                            flat.extend(nodes.body(&parent2));
                        }
                    }
                    NodeList(Rc::new(flat))
                }
            });
            parent.add_dynamic(slot);
        }
        Child::Slot => {}
    }
}

/// Build and wire the body of an `if`/`for`. The holder stays out of the tree and keeps nested
/// `if`/`for` alive; `Node::body` hands what it shows to the real parent.
fn build_body(prog: &Rc<Program>, children: &[Child], env: &Rc<Env>) -> NodeRc {
    let holder = Node::new(schema::element("Column").unwrap(), "_");
    let mut wire = Vec::new();
    for c in children {
        add_child(prog, &holder, c, env, &mut wire);
    }
    for (n, id, env) in wire {
        connect(prog, &n, id, &env);
    }
    holder
}

/// Phase 2: bindings, links and handlers.
fn connect(prog: &Rc<Program>, node: &NodeRc, id: NodeId, env: &Rc<Env>) {
    let ir = prog.node(id);
    for (name, e) in &ir.bindings {
        let Some(p) = node.prop(name) else { continue };
        match e {
            Expr::Const(c) => p.set(konst(c)),
            _ => {
                let (prog, env, e) = (prog.clone(), env.clone(), e.clone());
                p.bind(move || eval(&prog, &e, &env));
            }
        }
    }
    for (prop, ms, easing) in &ir.animations {
        node.add_animation(prop, *ms, easing);
    }
    if let Some((kind, ms, easing)) = &ir.enter {
        node.set_enter(*ms, easing, kind);
    }
    if let Some((kind, ms, easing)) = &ir.exit {
        node.set_exit(*ms, easing, kind);
    }
    for cp in ir.custom_props.iter().filter(|p| p.persist) {
        node.add_persist(&cp.name);
    }
    for (name, tn, tp) in &ir.two_way {
        if let (Some(a), Some(b)) = (node.prop(name), env.node(*tn).and_then(|t| t.prop(tp))) {
            a.link(&b);
        }
    }
    for h in &ir.handlers {
        let (prog2, env2, h2) = (prog.clone(), env.clone(), h.clone());
        let run = move |args: &[Value]| {
            let call_env = Env::new(Some(env2.clone()));
            for (l, v) in h2.params.iter().zip(args) {
                call_env.locals.borrow_mut().insert(*l, Prop::new(v.clone()));
            }
            exec(&prog2, &h2.body, &call_env);
        };
        let is_signal = node.def.signal(&h.signal).is_some() || ir.custom_signals.iter().any(|s| s.name == h.signal);
        match h.signal.strip_suffix("Changed").and_then(|p| node.prop(p)) {
            Some(prop) if !is_signal => prop.on_change(move || run(&[])),
            _ => node.on(&h.signal, run),
        }
    }
    // `onReady`: fire once, right after this node is built and wired.
    if ir.handlers.iter().any(|h| h.signal == "ready") {
        node.emit("ready", &[]);
    }
}

fn konst(c: &Const) -> Value {
    match c {
        Const::Int(v) => Value::Int(*v),
        Const::Real(v) => Value::Real(*v),
        Const::Bool(v) => Value::Bool(*v),
        Const::Str(s) => Value::str(s),
        Const::Color(c) => Value::Color(*c),
        Const::Enum(e) => Value::Enum(e),
    }
}

/// Returns false when a `return` stopped execution.
fn exec(prog: &Rc<Program>, body: &[Stmt], env: &Rc<Env>) -> bool {
    for s in body {
        match s {
            Stmt::Expr(e) => {
                eval(prog, e, env);
            }
            Stmt::Return => return false,
            Stmt::If { cond, then, otherwise } => {
                let b = if eval(prog, cond, env).as_bool() { then } else { otherwise };
                if !exec(prog, b, env) {
                    return false;
                }
            }
            Stmt::Assign { node, prop, op, ty, value } => {
                let Some(p) = env.node(*node).and_then(|n| n.prop(prop)) else { continue };
                let v = eval(prog, value, env);
                let new = match op {
                    AssignOp::Set => v,
                    _ => {
                        let cur = p.get_untracked();
                        let bop = match op {
                            AssignOp::Add => BinOp::Add,
                            AssignOp::Sub => BinOp::Sub,
                            AssignOp::Mul => BinOp::Mul,
                            _ => BinOp::Div,
                        };
                        if *ty == T::String { Value::str(format!("{cur}{v}")) } else { arith(bop, ty, &cur, &v) }
                    }
                };
                weft_runtime::ops::assign(&p, new);
            }
        }
    }
    true
}

fn arith(op: BinOp, ty: &T, a: &Value, b: &Value) -> Value {
    let c = match op {
        BinOp::Add => '+',
        BinOp::Sub => '-',
        BinOp::Mul => '*',
        BinOp::Div => '/',
        _ => '%',
    };
    ops::num(c, *ty == T::Int, a, b)
}

#[allow(clippy::only_used_in_recursion)]
fn eval(prog: &Rc<Program>, e: &Expr, env: &Rc<Env>) -> Value {
    match e {
        Expr::Const(c) => konst(c),
        Expr::List(items) => Value::List(Rc::new(items.iter().map(|i| eval(prog, i, env)).collect())),
        Expr::Map(pairs) => {
            Value::Map(Rc::new(pairs.iter().map(|(k, v)| (Rc::from(k.as_str()), eval(prog, v, env))).collect()))
        }
        Expr::Prop(n, name) => env.node(*n).map(|n| n.get(name)).unwrap_or_default(),
        Expr::Local(l) => env.local(*l).get(),
        Expr::Concat(parts) => {
            let mut s = String::new();
            for p in parts {
                use std::fmt::Write;
                let _ = write!(s, "{}", eval(prog, p, env));
            }
            Value::str(s)
        }
        Expr::ToReal(x) => Value::Real(eval(prog, x, env).as_real()),
        Expr::ParseColor(x) => Value::Color(parse_color(eval(prog, x, env).as_str())),
        Expr::Unary(UnOp::Not, x) => Value::Bool(!eval(prog, x, env).as_bool()),
        Expr::Unary(UnOp::Neg, x) => ops::neg(eval(prog, x, env)),
        Expr::Binary(op, ty, a, b) => {
            match op {
                BinOp::And => return Value::Bool(eval(prog, a, env).as_bool() && eval(prog, b, env).as_bool()),
                BinOp::Or => return Value::Bool(eval(prog, a, env).as_bool() || eval(prog, b, env).as_bool()),
                _ => {}
            }
            let (x, y) = (eval(prog, a, env), eval(prog, b, env));
            match op {
                BinOp::Eq => Value::Bool(ops::eq(&x, &y)),
                BinOp::Ne => Value::Bool(!ops::eq(&x, &y)),
                BinOp::Lt => Value::Bool(ops::cmp("<", *ty == T::String, &x, &y)),
                BinOp::Gt => Value::Bool(ops::cmp(">", *ty == T::String, &x, &y)),
                BinOp::Le => Value::Bool(ops::cmp("<=", *ty == T::String, &x, &y)),
                BinOp::Ge => Value::Bool(ops::cmp(">=", *ty == T::String, &x, &y)),
                _ => arith(*op, ty, &x, &y),
            }
        }
        Expr::Ternary(c, a, b) => {
            if eval(prog, c, env).as_bool() {
                eval(prog, a, env)
            } else {
                eval(prog, b, env)
            }
        }
        Expr::Call(name, args) => {
            let a: Vec<Value> = args.iter().map(|x| eval(prog, x, env)).collect();
            builtins::call(name, &a)
        }
        Expr::Emit(n, sig, args) => {
            let a: Vec<Value> = args.iter().map(|x| eval(prog, x, env)).collect();
            if let Some(n) = env.node(*n) {
                n.emit(sig, &a);
            }
            Value::Void
        }
        Expr::Len(x) => ops::len(&eval(prog, x, env)),
        Expr::Index(l, i) => ops::index(&eval(prog, l, env), &eval(prog, i, env)),
    }
}
