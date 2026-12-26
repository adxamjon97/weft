//! Resolved, typed program: what both the interpreter (hot reload) and the Rust code generator consume.

use std::rc::Rc;
pub use weft_syntax::ast::{AssignOp, BinOp, UnOp};

#[derive(Clone, Debug, PartialEq)]
pub enum T {
    Int,
    Real,
    Bool,
    String,
    Color,
    Enum(&'static [&'static str]),
    List(Box<T>),
    /// A string-keyed map with values of this type: `map<V>`.
    Map(Box<T>),
    /// A named record declared with `model`: its name and its typed fields. At runtime a model
    /// is a string-keyed map; the field list gives each field a static type.
    Model(&'static str, &'static [(&'static str, T)]),
    Void,
}

impl T {
    pub fn from_schema(t: weft_schema::Ty) -> T {
        use weft_schema::Ty;
        match t {
            Ty::Int => T::Int,
            Ty::Real => T::Real,
            Ty::Bool => T::Bool,
            Ty::String => T::String,
            Ty::Color => T::Color,
            Ty::Enum(v) => T::Enum(v),
            Ty::StringList => T::List(Box::new(T::String)),
        }
    }
    pub fn show(&self) -> String {
        match self {
            T::Int => "int".into(),
            T::Real => "real".into(),
            T::Bool => "bool".into(),
            T::String => "string".into(),
            T::Color => "color".into(),
            T::Enum(v) => v.join(" | "),
            T::List(t) => format!("list<{}>", t.show()),
            T::Map(t) => format!("map<{}>", t.show()),
            T::Model(name, _) => (*name).into(),
            T::Void => "nothing".into(),
        }
    }
}

/// Index of a node in `Program::nodes`.
pub type NodeId = usize;
/// Unique id of a local variable (handler parameter or `for` variable).
pub type LocalId = u32;

#[derive(Clone, Debug, PartialEq)]
pub enum Const {
    Int(i64),
    Real(f64),
    Bool(bool),
    Str(String),
    Color(u32),
    Enum(&'static str),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Const(Const),
    List(Vec<Expr>),
    /// A map literal: ordered key→value pairs.
    Map(Vec<(String, Expr)>),
    Prop(NodeId, String),
    Local(LocalId),
    /// String concatenation; every part is converted to text.
    Concat(Vec<Expr>),
    ToReal(Box<Expr>),
    /// Runtime "#rrggbb" string -> color.
    ParseColor(Box<Expr>),
    Unary(UnOp, Box<Expr>),
    /// The operand type (after int->real promotion) decides the operation.
    Binary(BinOp, T, Box<Expr>, Box<Expr>),
    Ternary(Box<Expr>, Box<Expr>, Box<Expr>),
    Call(&'static str, Vec<Expr>),
    Emit(NodeId, String, Vec<Expr>),
    Len(Box<Expr>),
    Index(Box<Expr>, Box<Expr>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Stmt {
    Expr(Expr),
    /// `target op= value`; for compound ops `ty` is the operand type.
    Assign {
        node: NodeId,
        prop: String,
        op: AssignOp,
        ty: T,
        value: Expr,
    },
    If {
        cond: Expr,
        then: Vec<Stmt>,
        otherwise: Vec<Stmt>,
    },
    Return,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CustomProp {
    pub name: String,
    pub ty: T,
    /// `@persist`: save this property's value and restore it on the next run.
    pub persist: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CustomSignal {
    pub name: String,
    pub params: Vec<(String, T)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Handler {
    pub signal: String,
    pub params: Vec<LocalId>,
    pub body: Vec<Stmt>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Child {
    Node(NodeId),
    If {
        cond: Expr,
        then: Rc<[Child]>,
        otherwise: Rc<[Child]>,
    },
    For {
        model: Expr,
        item: LocalId,
        index: Option<LocalId>,
        filter: Option<Expr>,
        body: Rc<[Child]>,
    },
    /// `Slot {}` placeholder inside a component body: where the instance's own children render.
    /// Spliced out by the compiler (`lower_node`); never reaches a backend.
    Slot,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// Built-in element type name (`Rectangle`, `Text`, ...).
    pub kind: &'static str,
    /// Name the user wrote (a component name, or the same as `kind`).
    pub written_as: String,
    pub id_name: Option<String>,
    pub custom_props: Vec<CustomProp>,
    pub custom_signals: Vec<CustomSignal>,
    /// Property values: a constant or a reactive binding.
    pub bindings: Vec<(String, Expr)>,
    /// `prop <=> target`
    pub two_way: Vec<(String, NodeId, String)>,
    /// `animate <prop>: <ms> <easing>` — visual props that ease to their new value over `ms`
    /// milliseconds. The third field is the easing curve name (`linear`, `easeIn`, `easeOut`,
    /// `easeInOut`).
    pub animations: Vec<(String, u32, String)>,
    /// `enter: <kind> <ms> <easing>` — how the element animates in when it first appears.
    /// `exit: ...` — how it animates out when it is removed. Fields: (kind, ms, easing).
    pub enter: Option<(String, u32, String)>,
    pub exit: Option<(String, u32, String)>,
    pub handlers: Vec<Handler>,
    pub children: Vec<Child>,
    pub parent: Option<NodeId>,
    /// Where it is written (for debugging: web source maps, `data-weft` attributes).
    pub span: weft_syntax::Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub nodes: Vec<Node>,
    pub root: NodeId,
    /// `theme Name: base { ... }` declarations, registered before the tree is built.
    pub themes: Vec<ThemeDef>,
    /// Backing nodes of `store Name { ... }` singletons. Built and kept alive by each backend so
    /// their reactive properties resolve from anywhere, but never placed in the render tree.
    pub stores: Vec<NodeId>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ThemeDef {
    pub name: String,
    pub base: String,
    pub tokens: Vec<(String, ThemeValue)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ThemeValue {
    Color(u32),
    Real(f64),
}

impl Program {
    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id]
    }
}

impl Program {
    /// Whether the rows of ListView `id` can be created only when they come into view: a
    /// `rowHeight` list filled by one plain `for`, whose rows do nothing while off screen.
    pub fn lazy_rows(&self, id: NodeId) -> bool {
        let list = self.node(id);
        let [Child::For { filter: None, body, .. }] = list.children.as_slice() else { return false };
        let [Child::Node(row)] = &**body else { return false };
        let sets_visible = |n: &Node| {
            n.bindings.iter().any(|(p, _)| p == "visible") || n.two_way.iter().any(|(p, _, _)| p == "visible")
        };
        list.kind == "ListView"
            && list.bindings.iter().any(|(p, _)| p == "rowHeight")
            && !sets_visible(self.node(*row))
            && self.passive(*row, *row)
    }

    /// Nothing under `id` acts without being on screen, and nothing hides `row`.
    fn passive(&self, id: NodeId, row: NodeId) -> bool {
        fn hides(body: &[Stmt], row: NodeId) -> bool {
            body.iter().any(|s| match s {
                Stmt::Assign { node, prop, .. } => *node == row && prop == "visible",
                Stmt::If { then, otherwise, .. } => hides(then, row) || hides(otherwise, row),
                _ => false,
            })
        }
        fn all(p: &Program, cs: &[Child], row: NodeId) -> bool {
            cs.iter().all(|c| match c {
                Child::Node(n) => p.passive(*n, row),
                Child::If { then, otherwise, .. } => all(p, then, row) && all(p, otherwise, row),
                Child::For { body, .. } => all(p, body, row),
                Child::Slot => true,
            })
        }
        let n = self.node(id);
        !matches!(n.kind, "Timer" | "Http" | "WebSocket" | "Dialog" | "FileDialog")
            && n.exit.is_none()
            && !n.custom_props.iter().any(|p| p.persist)
            && !n.handlers.iter().any(|h| h.signal == "ready" || h.signal.ends_with("Changed") || hides(&h.body, row))
            && all(self, &n.children, row)
    }
}
