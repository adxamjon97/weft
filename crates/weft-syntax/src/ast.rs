use crate::diag::Span;

#[derive(Clone, Debug, PartialEq)]
pub struct Ident {
    pub name: String,
    pub span: Span,
}

/// A whole `.weft` file.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Document {
    pub imports: Vec<Import>,
    pub components: Vec<Component>,
    /// The root element (the file's main UI), if any.
    pub root: Option<Element>,
    /// `preview Card { ... }`: how to show a component in previews (ignored in a normal build).
    pub previews: Vec<Element>,
    /// `@preview "Name" { params }` decorations: named example variants of a component.
    pub preview_variants: Vec<Preview>,
    /// `theme Brand: material { primary: "#0f766e" }`
    pub themes: Vec<ThemeDecl>,
    /// `enum Role { admin user }`
    pub enums: Vec<EnumDecl>,
    /// `model User { string name  int age }`
    pub models: Vec<ModelDecl>,
    /// `store App { property int count: 0 }` — a global reactive singleton, readable and
    /// writable from any scope as `App.count`.
    pub stores: Vec<Store>,
}

/// `store App { property int count: 0 }`
#[derive(Clone, Debug, PartialEq)]
pub struct Store {
    pub name: Ident,
    pub members: Vec<Member>,
    pub span: Span,
}

/// `enum Role { admin user }` — a named set of variants, usable as a property type,
/// in `switch`, and as `Role.admin` in an expression.
#[derive(Clone, Debug, PartialEq)]
pub struct EnumDecl {
    pub name: Ident,
    pub variants: Vec<Ident>,
    pub span: Span,
}

/// `model User { string name  int age }` — a named record type. Each field has a type and a
/// name; usable as a property type, built with an object literal (`{ name: "Ann", age: 30 }`),
/// and read with typed field access (`u.name`).
#[derive(Clone, Debug, PartialEq)]
pub struct ModelDecl {
    pub name: Ident,
    pub fields: Vec<(Type, Ident)>,
    pub span: Span,
}

/// `@preview "Error" { kind: "error" }` — one named example of a component. `target` is the
/// component it previews; `each` spreads one parameter over several values.
#[derive(Clone, Debug, PartialEq)]
pub struct Preview {
    pub name: Option<String>,
    pub target: Ident,
    pub params: Vec<(Ident, Expr)>,
    pub each: Option<(Ident, Vec<Expr>)>,
    pub span: Span,
}

/// `theme Brand: material { token: value ... }` (base may also be a string: `"material-dark"`).
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeDecl {
    pub name: Ident,
    pub base: Ident,
    pub tokens: Vec<(Ident, Expr)>,
    pub span: Span,
}

/// `import "other.weft"` — brings that file's components into scope;
/// `import { A, B as C } from "other.weft"` — only those (B under the name C).
#[derive(Clone, Debug, PartialEq)]
pub struct Import {
    pub path: String,
    pub names: Option<Vec<(Ident, Option<Ident>)>>,
    pub span: Span,
}

/// `component Card: Rectangle { ... }`
#[derive(Clone, Debug, PartialEq)]
pub struct Component {
    pub name: Ident,
    pub body: Element,
    pub span: Span,
}

/// One arm of a `platform … { … }` chain: the platform names it covers (OR'd) and its members.
#[derive(Clone, Debug, PartialEq)]
pub struct PlatformArm {
    pub names: Vec<Ident>,
    pub body: Vec<Member>,
}

/// `Type { members }`
#[derive(Clone, Debug, PartialEq)]
pub struct Element {
    pub kind: Ident,
    pub members: Vec<Member>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Member {
    /// `id: name`
    Id(Ident),
    /// `property int count: 0`, or `@persist property int count: 0` to save and restore it.
    PropertyDecl { ty: Type, name: Ident, init: Option<Expr>, persist: bool, span: Span },
    /// `signal reset(int a)`
    SignalDecl { name: Ident, params: Vec<(Type, Ident)>, span: Span },
    /// `width: 100`, `font.size: 20`
    Binding { path: Vec<Ident>, value: Expr, span: Span },
    /// `value <=> speed`
    TwoWay { path: Vec<Ident>, target: Expr, span: Span },
    /// `animate opacity: 200` — ease this visual property to its new value over N milliseconds.
    /// An optional easing name follows the duration: `animate opacity: 200 easeOut`.
    Animate { path: Vec<Ident>, ms: Expr, easing: Option<Ident>, span: Span },
    /// `enter: fade 200` / `exit: fade 150 easeOut` — animate this element when it appears
    /// (`enter`) or is removed (`exit`). `kind` names the transition (`fade`); `ms` is the
    /// duration; an optional easing name follows.
    Lifecycle { on_exit: bool, kind: Ident, ms: Expr, easing: Option<Ident>, span: Span },
    /// `onClicked: count += 1`, `onClicked: { ... }`, `onEdited(text): { ... }`
    Handler { name: Ident, params: Vec<Ident>, body: Vec<Stmt>, span: Span },
    /// Child element.
    Child(Element),
    /// `if cond { children } else { children }`
    If { cond: Expr, then: Vec<Member>, otherwise: Vec<Member>, span: Span },
    /// `for item in model { children }`, `for item, index in model { ... }`
    For { item: Ident, index: Option<Ident>, model: Expr, filter: Option<Expr>, body: Vec<Member>, span: Span },
    /// `Debug { children }` — children render only in a debug/dev build; stripped in release.
    Debug { body: Vec<Member>, span: Span },
    /// `platform windows { ... } else platform android or ios { ... } else { ... }` — the compiler
    /// keeps only the members of the first arm that matches the build target; the rest are dropped.
    Platform { arms: Vec<PlatformArm>, otherwise: Vec<Member>, span: Span },
    /// `Assert { cond }` or `Assert { cond, "msg" }` — a dev-only check that renders nothing.
    /// `label` is the source text of the condition, used as the message when none is given.
    Assert { cond: Expr, msg: Option<Expr>, label: String, span: Span },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Type {
    Named(Ident),
    List(Box<Type>),
    /// `map<V>` — a string-keyed map of values of type `V`.
    Map(Box<Type>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Stmt {
    Expr(Expr),
    Assign { target: Expr, op: AssignOp, value: Expr, span: Span },
    If { cond: Expr, then: Vec<Stmt>, otherwise: Vec<Stmt>, span: Span },
    Return(Option<Expr>, Span),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssignOp {
    Set,
    Add,
    Sub,
    Mul,
    Div,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
    And,
    Or,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Not,
}

#[derive(Clone, Debug, PartialEq)]
pub enum StrPart {
    Text(String),
    Expr(Expr),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExprKind {
    Int(i64),
    Real(f64),
    Bool(bool),
    Str(Vec<StrPart>),
    Color(u32),
    List(Vec<Expr>),
    Name(String),
    Member(Box<Expr>, Ident),
    Index(Box<Expr>, Box<Expr>),
    Call(Box<Expr>, Vec<Expr>),
    Unary(UnOp, Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    Ternary(Box<Expr>, Box<Expr>, Box<Expr>),
    /// An object literal: `{ key: value, … }` or `Json { … }`. Keys are identifiers.
    Object(Vec<(Ident, Expr)>),
    /// `switch(scrut) { key: value, … else: default }`. Each arm matches the scrutinee
    /// against one or more keys; `default` is the `else:` value (absent only for an
    /// exhaustive enum). Lowers to a ternary chain.
    Switch {
        scrut: Box<Expr>,
        arms: Vec<SwitchArm>,
        default: Option<Box<Expr>>,
    },
}

/// One arm of a `switch`: `key, key, …: value`.
#[derive(Clone, Debug, PartialEq)]
pub struct SwitchArm {
    pub keys: Vec<Expr>,
    pub value: Expr,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}
