//! Compile-time macros. Both expand to a `pub struct` with a typed API (see `weft-codegen`).
//!
//! ```ignore
//! weft::include_weft!("ui/counter.weft");          // struct Counter
//! weft::include_weft!("ui/main.weft" as MainUi);   // struct MainUi
//! weft::weft!(Hello, r#"Window { Text { text: "Hi" } }"#);
//! ```
//!
//! `#[weft::app("ui/app.weft")] impl App { ... }` does the same and connects signals to functions.

use proc_macro::{Delimiter, Group, Ident, Span, TokenStream, TokenTree};

fn error(msg: &str) -> TokenStream {
    let msg = msg.strip_prefix("error: ").unwrap_or(msg); // the compiler writes it itself
    format!("compile_error!({msg:?});").parse().unwrap()
}

/// Value of a string literal token (`"..."` or `r#"..."#`).
fn string_lit(t: &TokenTree) -> Option<String> {
    let TokenTree::Literal(l) = t else { return None };
    let s = l.to_string();
    if let Some(rest) = s.strip_prefix('r') {
        let hashes = rest.chars().take_while(|c| *c == '#').count();
        let inner = &rest[hashes..];
        return Some(inner.strip_prefix('"')?.strip_suffix(&"#".repeat(hashes))?.strip_suffix('"')?.to_string());
    }
    let inner = s.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next()? {
            'n' => out.push('\n'),
            't' => out.push('\t'),
            'r' => out.push('\r'),
            '0' => out.push('\0'),
            '\n' => {
                // line continuation: skip leading whitespace
                while chars.clone().next().is_some_and(|c| c.is_whitespace()) {
                    chars.next();
                }
            }
            other => out.push(other),
        }
    }
    Some(out)
}

fn pascal(stem: &str) -> String {
    stem.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|p| !p.is_empty())
        .map(|p| {
            let mut cs = p.chars();
            let first = cs.next().unwrap().to_ascii_uppercase();
            std::iter::once(first).chain(cs).collect::<String>()
        })
        .collect()
}

/// `include_weft!("path.weft")` or `include_weft!("path.weft" as Name)`; path is relative to the crate root.
#[proc_macro]
pub fn include_weft(input: TokenStream) -> TokenStream {
    let toks: Vec<TokenTree> = input.into_iter().collect();
    let Some(rel) = toks.first().and_then(string_lit) else {
        return error("include_weft!: expected a file path string");
    };
    let name = match toks.get(1..) {
        Some([TokenTree::Ident(kw), TokenTree::Ident(n)]) if kw.to_string() == "as" => n.to_string(),
        Some([]) => {
            let stem = std::path::Path::new(&rel).file_stem().and_then(|s| s.to_str()).unwrap_or("Ui");
            pascal(stem)
        }
        _ => return error("include_weft!: expected `\"file.weft\"` or `\"file.weft\" as Name`"),
    };
    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    let path = std::path::Path::new(&dir).join(&rel);
    match weft_codegen::generate_file(&name, &path) {
        Ok((code, deps)) => with_tracking(code, &deps),
        Err(e) => error(&e),
    }
}

/// `include_bytes!` of every source file makes cargo rebuild when one of them changes.
fn with_tracking(code: String, deps: &[std::path::PathBuf]) -> TokenStream {
    let mut out = String::new();
    for d in deps {
        let abs = d.canonicalize().unwrap_or_else(|_| d.clone());
        out += &format!("const _: &[u8] = include_bytes!({:?});\n", abs.display().to_string());
    }
    (out + &code).parse().unwrap_or_else(|e| error(&format!("weft: generated code does not parse: {e}")))
}

/// `weft!(Name, r#"Window { ... }"#)`: inline UI source.
#[proc_macro]
pub fn weft(input: TokenStream) -> TokenStream {
    let toks: Vec<TokenTree> = input.into_iter().collect();
    let (Some(TokenTree::Ident(name)), Some(TokenTree::Punct(p)), Some(src)) = (toks.first(), toks.get(1), toks.get(2))
    else {
        return error("weft!: expected `Name, r#\"...\"#`");
    };
    if p.as_char() != ',' {
        return error("weft!: expected `,` after the name");
    }
    let Some(src) = string_lit(src) else { return error("weft!: expected a string literal") };
    let name = name.to_string();
    // `import` and `file(...)` inside `weft!` are relative to the crate root.
    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".into());
    match weft_codegen::generate_in(&name, &format!("weft!({name})"), &src, std::path::Path::new(&dir)) {
        Ok((code, deps)) => with_tracking(code, &deps),
        Err(e) => error(&e),
    }
}

/// `#[weft::app("ui/app.weft")] impl App { ... }`: creates `struct App` from the file and connects
/// every signal of its root to the function of the same name in this block.
///
/// ```ignore
/// #[weft::app("ui/app.weft")]                // signal add(string text)
/// impl App {
///     fn add(&self, text: String) {
///         self.tasks().push(text);
///     }
/// }
///
/// fn main() {
///     App::new().run();
/// }
/// ```
///
/// A signal without a function is a build error; `manual(add)` after the file leaves `add` to
/// `ui.on_add(...)`.
///
/// What else the functions need is listed as `field: Type`. `App::new` takes the values, and they
/// are dropped with the last `App`, so after `run` returns. Other modules see a field only if it is
/// written `pub db: Connection`.
///
/// ```ignore
/// #[weft::app("ui/app.weft", db: Connection, sent: Cell<u32>)]
/// impl App {
///     fn add(&self, text: String) {
///         self.db.insert(&text);
///         self.sent.set(self.sent.get() + 1);
///     }
/// }
///
/// fn main() {
///     App::new(Connection::open("tasks.db"), Cell::new(0)).run();
/// }
/// ```
#[proc_macro_attribute]
pub fn app(attr: TokenStream, item: TokenStream) -> TokenStream {
    connect(attr, item.clone()).unwrap_or_else(|(msg, span)| {
        let mut out = error_at(&msg, span);
        // Keep the block in view of the compiler and the editor.
        out.extend(item);
        out
    })
}

type Error = (String, Span);

/// What `#[weft::app(...)]` was given.
struct Args {
    file: String,
    /// Signals without a function.
    manual: Vec<Ident>,
    /// `db: Connection`: what the program keeps in the UI.
    fields: Vec<Field>,
}

struct Field {
    /// `pub`, `pub(crate)` or nothing.
    vis: TokenStream,
    name: Ident,
    ty: TokenStream,
}

fn connect(attr: TokenStream, item: TokenStream) -> Result<TokenStream, Error> {
    let Args { file, manual, fields } = app_args(attr)?;
    let (name, body) = impl_block(&item)?;
    let functions = functions(body);

    let own = format!("__{name}Own");
    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    let path = std::path::Path::new(&dir).join(&file);
    let ui = weft_codegen::generate_app(&name.to_string(), &path, (!fields.is_empty()).then_some(&*own))
        .map_err(|e| (e, Span::call_site()))?;

    for m in &manual {
        if !ui.signals.iter().any(|s| m.to_string() == s.method) {
            return Err((format!("`{file}` has no signal `{m}`"), m.span()));
        }
    }
    let mut problems = TokenStream::new();
    let mut calls = TokenStream::new();
    for s in &ui.signals {
        let found = functions.iter().find(|f| f.to_string().trim_start_matches("r#") == s.method);
        let by_hand = manual.iter().find(|m| m.to_string() == s.method);
        match (found, by_hand) {
            (Some(f), None) => {
                let args: String = (0..s.params.len()).map(|i| format!("a{i}, ")).collect();
                let call = format!("ui.on_{}(|ui, {args}| {{ let () = ui.{f}({args}); }});", s.method);
                // A wrong parameter is reported at the function, not at the attribute.
                calls.extend(at(code(&call), f.span()));
            }
            (None, Some(_)) => {}
            (Some(_), Some(m)) => {
                let msg = format!("`{m}` has a function in this block, so it cannot be `manual`");
                problems.extend(error_at(&msg, m.span()));
            }
            (None, None) => {
                let params: String = s.params.iter().map(|(n, t)| format!(", {n}: {t}")).collect();
                let msg = format!(
                    "signal `{}` of `{file}` has no function here; add `fn {}(&self{params}) {{}}`",
                    s.name, s.method
                );
                problems.extend(error_at(&msg, name.span()));
            }
        }
    }

    let mut out = with_tracking(ui.code, &ui.deps);
    let (mut declared, mut params) = (TokenStream::new(), TokenStream::new());
    for f in &fields {
        let mut typed: TokenStream = TokenTree::from(f.name.clone()).into();
        typed.extend([code(":"), f.ty.clone(), code(",")]);
        declared.extend([f.vis.clone(), typed.clone()]);
        params.extend(typed);
    }
    let names: String = fields.iter().map(|f| format!("{}, ", f.name)).collect();
    let mut new = if fields.is_empty() {
        code("let ui = Self { root: Self::build() };")
    } else {
        out.extend(code(&format!("#[doc(hidden)] #[allow(non_camel_case_types)] pub struct {own}")));
        out.extend([block(Delimiter::Brace, declared)]);
        out.extend(code(&format!(
            "impl ::std::ops::Deref for {name} {{ type Target = {own}; fn deref(&self) -> &{own} {{ &self.own }} }}"
        )));
        code(&format!("let ui = Self {{ root: Self::build(), own: ::std::rc::Rc::new({own} {{ {names} }}) }};"))
    };
    new.extend(calls);
    new.extend(code("ui"));
    // The types of the fields may be private to the module.
    let mut constructor = code("#[allow(private_interfaces, clippy::too_many_arguments)] pub fn new");
    constructor.extend([block(Delimiter::Parenthesis, params)]);
    constructor.extend(code("-> Self"));
    constructor.extend([block(Delimiter::Brace, new)]);
    out.extend(code(&format!("impl {name}")));
    out.extend([block(Delimiter::Brace, constructor)]);
    if fields.is_empty() {
        out.extend(code(&format!("impl Default for {name} {{ fn default() -> Self {{ Self::new() }} }}")));
    }
    out.extend(item);
    out.extend(problems);
    Ok(out)
}

/// Tokens of Rust code written here.
fn code(s: &str) -> TokenStream {
    s.parse().unwrap()
}

fn block(delimiter: Delimiter, inner: TokenStream) -> TokenTree {
    Group::new(delimiter, inner).into()
}

/// `"file.weft"`, then any of `manual(signal, ...)` and `field: Type`, all separated by commas.
fn app_args(attr: TokenStream) -> Result<Args, Error> {
    let bad = |span| {
        let msg = "weft::app: expected `\"file.weft\"`, then `field: Type` or `manual(signal, ...)`";
        Err((msg.to_string(), span))
    };
    let mut parts = split_commas(attr).into_iter();
    let first = parts.next().unwrap_or_default();
    let Some(file) = first.first().and_then(string_lit).filter(|_| first.len() == 1) else {
        return bad(first.first().map_or(Span::call_site(), TokenTree::span));
    };
    let mut args = Args { file, manual: Vec::new(), fields: Vec::new() };
    for part in parts {
        match &part[..] {
            [TokenTree::Ident(kw), TokenTree::Group(g)] if kw.to_string() == "manual" => {
                args.manual.extend(g.stream().into_iter().filter_map(|t| match t {
                    TokenTree::Ident(i) => Some(i),
                    _ => None,
                }));
            }
            _ => match field(&part) {
                Some(field) => args.fields.push(field),
                None => return bad(part[0].span()),
            },
        }
    }
    Ok(args)
}

/// `name: Type`, maybe with `pub` or `pub(...)` before it.
fn field(part: &[TokenTree]) -> Option<Field> {
    let vis = match part {
        [TokenTree::Ident(i), TokenTree::Group(_), ..] if i.to_string() == "pub" => 2,
        [TokenTree::Ident(i), ..] if i.to_string() == "pub" => 1,
        _ => 0,
    };
    let (vis, rest) = part.split_at(vis);
    match rest {
        [TokenTree::Ident(name), TokenTree::Punct(p), ty @ ..] if p.as_char() == ':' && !ty.is_empty() => {
            Some(Field { vis: vis.iter().cloned().collect(), name: name.clone(), ty: ty.iter().cloned().collect() })
        }
        _ => None,
    }
}

/// Split at the commas that are not inside `<...>`. Empty parts are left out.
fn split_commas(ts: TokenStream) -> Vec<Vec<TokenTree>> {
    let (mut parts, mut depth, mut arrow) = (vec![Vec::new()], 0, false);
    for t in ts {
        let c = match &t {
            TokenTree::Punct(p) => p.as_char(),
            _ => ' ',
        };
        match c {
            '<' => depth += 1,
            '>' if !arrow => depth -= 1,
            ',' if depth == 0 => {
                parts.push(Vec::new());
                continue;
            }
            _ => {}
        }
        arrow = c == '-'; // `->` closes nothing
        parts.last_mut().unwrap().push(t);
    }
    parts.retain(|p| !p.is_empty());
    parts
}

/// The type and the body of `impl Type { ... }`.
fn impl_block(item: &TokenStream) -> Result<(Ident, TokenStream), Error> {
    let toks: Vec<TokenTree> = item.clone().into_iter().collect();
    // Attributes and comments may come first.
    let start = toks.iter().position(|t| matches!(t, TokenTree::Ident(_))).unwrap_or(0);
    match &toks[start..] {
        [TokenTree::Ident(kw), TokenTree::Ident(name), TokenTree::Group(g)]
            if kw.to_string() == "impl" && g.delimiter() == Delimiter::Brace =>
        {
            Ok((name.clone(), g.stream()))
        }
        _ => {
            let span = toks.get(start).map_or(Span::call_site(), TokenTree::span);
            Err(("weft::app: expected `impl Name { ... }`; it creates `struct Name` itself".into(), span))
        }
    }
}

/// Names of the functions in the body of an `impl`.
fn functions(body: TokenStream) -> Vec<Ident> {
    let toks: Vec<TokenTree> = body.into_iter().collect();
    toks.windows(2)
        .filter_map(|w| match w {
            [TokenTree::Ident(kw), TokenTree::Ident(name)] if kw.to_string() == "fn" => Some(name.clone()),
            _ => None,
        })
        .collect()
}

/// The same tokens, standing at `span` in messages.
fn at(ts: TokenStream, span: Span) -> TokenStream {
    ts.into_iter()
        .map(|mut t| {
            if let TokenTree::Group(g) = &t {
                t = Group::new(g.delimiter(), at(g.stream(), span)).into();
            }
            t.set_span(span);
            t
        })
        .collect()
}

fn error_at(msg: &str, span: Span) -> TokenStream {
    at(error(msg), span)
}
