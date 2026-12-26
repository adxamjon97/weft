use crate::ast::*;
use crate::diag::{Diagnostic, Span};
use crate::lexer::{StrPiece, Tok, Token, lex, lex_range};

type PResult<T> = Result<T, Diagnostic>;

/// Parse a whole `.weft` document.
pub fn parse(src: &str) -> PResult<Document> {
    let tokens = lex(src)?;
    let mut p = Parser { src, toks: tokens, pos: 0, depth: 0 };
    p.document()
}

/// Parse `src[start..end]` as a document, keeping spans relative to the whole `src`
/// (used to give every file of a project its own range in one shared text).
pub fn parse_range(src: &str, start: usize, end: usize) -> PResult<Document> {
    let tokens = lex_range(src, start, end)?;
    let mut p = Parser { src, toks: tokens, pos: 0, depth: 0 };
    p.document()
}

/// Parse a single expression (used by tools and tests).
pub fn parse_expr(src: &str) -> PResult<Expr> {
    let tokens = lex(src)?;
    let mut p = Parser { src, toks: tokens, pos: 0, depth: 0 };
    let e = p.expr()?;
    p.expect_eof()?;
    Ok(e)
}

struct Parser<'s> {
    src: &'s str,
    toks: Vec<Token>,
    pos: usize,
    /// How many elements, blocks and expressions are open here.
    depth: usize,
}

/// Deeper code would overflow the stack (1 MB in Windows), here or in a later stage.
const MAX_DEPTH: usize = 64;

fn describe(t: &Tok) -> String {
    match t {
        Tok::Ident(s) => format!("`{s}`"),
        Tok::Int(v) => format!("number `{v}`"),
        Tok::Real(v) => format!("number `{v}`"),
        Tok::Str(_) => "string".into(),
        Tok::Color(_) => "color".into(),
        Tok::Eof => "end of file".into(),
        other => format!("`{}`", punct(other)),
    }
}

fn punct(t: &Tok) -> &'static str {
    match t {
        Tok::LBrace => "{",
        Tok::RBrace => "}",
        Tok::LParen => "(",
        Tok::RParen => ")",
        Tok::LBracket => "[",
        Tok::RBracket => "]",
        Tok::Colon => ":",
        Tok::Semi => ";",
        Tok::Comma => ",",
        Tok::Dot => ".",
        Tok::Question => "?",
        Tok::TwoWay => "<=>",
        Tok::Assign => "=",
        Tok::PlusEq => "+=",
        Tok::MinusEq => "-=",
        Tok::StarEq => "*=",
        Tok::SlashEq => "/=",
        Tok::Plus => "+",
        Tok::Minus => "-",
        Tok::Star => "*",
        Tok::Slash => "/",
        Tok::Percent => "%",
        Tok::Not => "!",
        Tok::EqEq => "==",
        Tok::NotEq => "!=",
        Tok::Lt => "<",
        Tok::Gt => ">",
        Tok::Le => "<=",
        Tok::Ge => ">=",
        Tok::AndAnd => "&&",
        Tok::OrOr => "||",
        _ => "?",
    }
}

fn is_handler_name(name: &str) -> bool {
    name.strip_prefix("on").and_then(|r| r.chars().next()).is_some_and(char::is_uppercase)
}

fn is_type_name(name: &str) -> bool {
    name.chars().next().is_some_and(char::is_uppercase)
}

impl<'s> Parser<'s> {
    fn peek(&self) -> &Token {
        &self.toks[self.pos]
    }
    fn peek_at(&self, n: usize) -> &Token {
        &self.toks[(self.pos + n).min(self.toks.len() - 1)]
    }
    fn next(&mut self) -> Token {
        let t = self.toks[self.pos].clone();
        if self.pos < self.toks.len() - 1 {
            self.pos += 1;
        }
        t
    }
    fn prev_span(&self) -> Span {
        self.toks[self.pos.saturating_sub(1)].span
    }
    fn at(&self, t: &Tok) -> bool {
        &self.peek().tok == t
    }
    fn at_ident(&self, kw: &str) -> bool {
        matches!(&self.peek().tok, Tok::Ident(s) if s == kw)
    }
    fn eat(&mut self, t: &Tok) -> bool {
        if self.at(t) {
            self.next();
            true
        } else {
            false
        }
    }
    /// Parse something that may contain itself.
    fn nested<T>(&mut self, parse: impl FnOnce(&mut Self) -> PResult<T>) -> PResult<T> {
        self.check_depth(self.depth)?;
        self.depth += 1;
        let r = parse(self);
        self.depth -= 1;
        r
    }
    fn check_depth(&self, depth: usize) -> PResult<()> {
        if depth < MAX_DEPTH {
            return Ok(());
        }
        let hint = "split it: a part into a component, a long expression into properties";
        Err(Diagnostic::new(format!("nested more than {MAX_DEPTH} levels deep; {hint}"), self.peek().span))
    }
    fn err_here<T>(&self, what: &str) -> PResult<T> {
        let t = self.peek();
        if t.tok == Tok::Eof
            && let Some(span) = self.unclosed()
        {
            return Err(Diagnostic::new("this block is never closed; add `}`", span));
        }
        Err(Diagnostic::new(format!("expected {what}, found {}", describe(&t.tok)), t.span))
    }
    /// The block without its `}`: the first one whose `}` stands further left than the block itself,
    /// or else the last one that is open at the end.
    fn unclosed(&self) -> Option<Span> {
        let indent = |s: Span| {
            let line = &self.src[..s.start as usize];
            let line = &self.src[line.rfind('\n').map_or(0, |n| n + 1)..];
            line.len() - line.trim_start_matches([' ', '\t']).len()
        };
        let (mut open, mut shifted) = (Vec::new(), None);
        for (i, t) in self.toks.iter().enumerate() {
            match t.tok {
                Tok::LBrace => open.push(match self.toks[..i].last() {
                    Some(name) if !t.newline_before => name.span.to(t.span),
                    _ => t.span,
                }),
                Tok::RBrace => {
                    let block = open.pop()?;
                    if t.newline_before && indent(t.span) < indent(block) {
                        shifted = shifted.or(Some(block));
                    }
                }
                _ => {}
            }
        }
        let last = open.pop()?;
        shifted.or(Some(last))
    }
    fn expect(&mut self, t: &Tok) -> PResult<Span> {
        if self.at(t) { Ok(self.next().span) } else { self.err_here(&format!("`{}`", punct(t))) }
    }
    fn expect_eof(&mut self) -> PResult<()> {
        if self.at(&Tok::Eof) { Ok(()) } else { self.err_here("end of input") }
    }
    fn ident(&mut self, what: &str) -> PResult<Ident> {
        match &self.peek().tok {
            Tok::Ident(s) => {
                let name = s.clone();
                let span = self.next().span;
                Ok(Ident { name, span })
            }
            _ => self.err_here(what),
        }
    }

    /// After a member/statement: `;`, `}` or a line break must follow.
    fn end_of_item(&mut self) -> PResult<()> {
        let after_block = self.pos > 0 && self.toks[self.pos - 1].tok == Tok::RBrace;
        if self.eat(&Tok::Semi)
            || after_block
            || self.at(&Tok::RBrace)
            || self.at(&Tok::Eof)
            || self.peek().newline_before
        {
            Ok(())
        } else {
            self.err_here("`;` or a new line")
        }
    }

    // ---------- document ----------

    fn document(&mut self) -> PResult<Document> {
        let mut doc = Document::default();
        // Inline `@preview { ... }` decorations wait here for the `component` below them.
        let mut pending: Vec<Preview> = Vec::new();
        loop {
            while self.eat(&Tok::Semi) {}
            if self.at(&Tok::Eof) {
                if let Some(p) = pending.first() {
                    return Err(Diagnostic::new("`@preview` must sit above a `component`", p.span));
                }
                break;
            }
            if self.at_ident("import") {
                let s = self.next().span;
                // `import { A, B as C } from "x.weft"`: only these names
                let names = if self.eat(&Tok::LBrace) {
                    let mut names = Vec::new();
                    while !self.eat(&Tok::RBrace) {
                        let name = self.ident("a component name")?;
                        let alias = if self.at_ident("as") {
                            self.next();
                            Some(self.ident("a new name after `as`")?)
                        } else {
                            None
                        };
                        names.push((name, alias));
                        if !self.eat(&Tok::Comma) {
                            self.expect(&Tok::RBrace)?;
                            break;
                        }
                    }
                    if !self.at_ident("from") {
                        return self.err_here("`from` and a file path");
                    }
                    self.next();
                    Some(names)
                } else {
                    None
                };
                let path = match &self.peek().tok {
                    Tok::Str(pieces) => match pieces.as_slice() {
                        [StrPiece::Text(t)] => t.clone(),
                        _ => return self.err_here("a plain file path string"),
                    },
                    _ => return self.err_here("a file path string"),
                };
                let e = self.next().span;
                doc.imports.push(Import { path, names, span: s.to(e) });
            } else if self.at(&Tok::At) {
                let p = self.preview_decl()?;
                if p.target.name.is_empty() {
                    pending.push(p); // inline: attached to the next component
                } else {
                    doc.preview_variants.push(p);
                }
            } else if self.at_ident("component") {
                let s = self.next().span;
                let name = self.ident("component name")?;
                if !is_type_name(&name.name) {
                    return Err(Diagnostic::new("component names start with an uppercase letter", name.span));
                }
                self.expect(&Tok::Colon)?;
                let body = self.element()?;
                let span = s.to(body.span);
                // The `@preview`s above this component now know their target.
                for mut p in pending.drain(..) {
                    p.target = name.clone();
                    doc.preview_variants.push(p);
                }
                doc.components.push(Component { name, body, span });
            } else if self.at_ident("store")
                && matches!(self.toks.get(self.pos + 1).map(|t| &t.tok), Some(Tok::Ident(_)))
            {
                // `store App { property int count: 0 }` — a global reactive singleton.
                let s = self.next().span;
                let name = self.ident("store name")?;
                if !is_type_name(&name.name) {
                    return Err(Diagnostic::new("store names start with an uppercase letter", name.span));
                }
                self.expect(&Tok::LBrace)?;
                let members = self.members()?;
                let e = self.expect(&Tok::RBrace)?;
                doc.stores.push(Store { name, members, span: s.to(e) });
            } else if self.at_ident("theme")
                && matches!(self.toks.get(self.pos + 1).map(|t| &t.tok), Some(Tok::Ident(_)))
            {
                let s = self.next().span;
                let name = self.ident("theme name")?;
                self.expect(&Tok::Colon)?;
                let base = match &self.peek().tok {
                    Tok::Str(pieces) => match pieces.as_slice() {
                        [StrPiece::Text(t)] => {
                            let t = t.clone();
                            Ident { name: t, span: self.next().span }
                        }
                        _ => return self.err_here("a theme name"),
                    },
                    _ => self.ident("a base theme such as `material` or `\"material-dark\"`")?,
                };
                self.expect(&Tok::LBrace)?;
                let mut tokens = Vec::new();
                loop {
                    while self.eat(&Tok::Semi) {}
                    if self.at(&Tok::RBrace) {
                        break;
                    }
                    let key = self.ident("a theme token such as `primary`")?;
                    self.expect(&Tok::Colon)?;
                    let value = self.expr()?;
                    tokens.push((key, value));
                    self.end_of_item()?;
                }
                let e = self.expect(&Tok::RBrace)?;
                doc.themes.push(ThemeDecl { name, base, tokens, span: s.to(e) });
            } else if self.at_ident("enum")
                && matches!(self.toks.get(self.pos + 1).map(|t| &t.tok), Some(Tok::Ident(_)))
            {
                // `enum Role { admin user }` — variants separated by spaces, newlines or commas.
                let s = self.next().span;
                let name = self.ident("enum name")?;
                if !is_type_name(&name.name) {
                    return Err(Diagnostic::new("enum names start with an uppercase letter", name.span));
                }
                self.expect(&Tok::LBrace)?;
                let mut variants = Vec::new();
                loop {
                    while self.eat(&Tok::Semi) || self.eat(&Tok::Comma) {}
                    if self.at(&Tok::RBrace) {
                        break;
                    }
                    variants.push(self.ident("a variant name")?);
                }
                let e = self.expect(&Tok::RBrace)?;
                if variants.is_empty() {
                    return Err(Diagnostic::new("an enum needs at least one variant", s.to(e)));
                }
                doc.enums.push(EnumDecl { name, variants, span: s.to(e) });
            } else if self.at_ident("model")
                && matches!(self.toks.get(self.pos + 1).map(|t| &t.tok), Some(Tok::Ident(_)))
            {
                // `model User { string name  int age }` — fields are `type name`, separated
                // by spaces, newlines, semicolons or commas.
                let s = self.next().span;
                let name = self.ident("model name")?;
                if !is_type_name(&name.name) {
                    return Err(Diagnostic::new("model names start with an uppercase letter", name.span));
                }
                self.expect(&Tok::LBrace)?;
                let mut fields = Vec::new();
                loop {
                    while self.eat(&Tok::Semi) || self.eat(&Tok::Comma) {}
                    if self.at(&Tok::RBrace) {
                        break;
                    }
                    let fty = self.ty()?;
                    let fname = self.ident("a field name")?;
                    fields.push((fty, fname));
                }
                let e = self.expect(&Tok::RBrace)?;
                if fields.is_empty() {
                    return Err(Diagnostic::new("a model needs at least one field", s.to(e)));
                }
                doc.models.push(ModelDecl { name, fields, span: s.to(e) });
            } else if self.at_ident("preview") {
                // `preview StatCard { label: "Visits" }`: sample data for `weft run --component`.
                self.next();
                doc.previews.push(self.element()?);
            } else if self.at(&Tok::RBrace) {
                return Err(Diagnostic::new("every block is closed already; remove the extra `}`", self.peek().span));
            } else {
                let el = self.element()?;
                if doc.root.is_some() {
                    return Err(Diagnostic::new(
                        "a file has one root element; wrap them in a Column/Row or declare a `component`",
                        el.span,
                    ));
                }
                doc.root = Some(el);
            }
            self.end_of_item()?;
        }
        Ok(doc)
    }

    fn element(&mut self) -> PResult<Element> {
        let kind = self.ident("an element type such as `Rectangle`")?;
        if !is_type_name(&kind.name) {
            return Err(Diagnostic::new(
                format!("element types start with an uppercase letter: `{}`", kind.name),
                kind.span,
            ));
        }
        self.expect(&Tok::LBrace)?;
        let members = self.members()?;
        let end = self.expect(&Tok::RBrace)?;
        Ok(Element { span: kind.span.to(end), kind, members })
    }

    /// Members until (not including) `}`.
    fn members(&mut self) -> PResult<Vec<Member>> {
        let mut out = Vec::new();
        loop {
            while self.eat(&Tok::Semi) {}
            if self.at(&Tok::RBrace) || self.at(&Tok::Eof) {
                return Ok(out);
            }
            out.push(self.member()?);
            self.end_of_item()?;
        }
    }

    fn member(&mut self) -> PResult<Member> {
        self.nested(Self::member_inner)
    }

    fn member_inner(&mut self) -> PResult<Member> {
        let start = self.peek().span;
        let next_is_colon = self.peek_at(1).tok == Tok::Colon;
        if self.at_ident("id") && next_is_colon {
            self.next();
            self.next();
            return Ok(Member::Id(self.ident("an id name")?));
        }
        // `@persist` before a property: its value is saved and restored across runs.
        let persist = if self.at(&Tok::At) && matches!(&self.peek_at(1).tok, Tok::Ident(s) if s == "persist") {
            self.next();
            self.next();
            if !(self.at_ident("property") && matches!(self.peek_at(1).tok, Tok::Ident(_))) {
                return self.err_here("`property` after `@persist`");
            }
            true
        } else {
            false
        };
        if self.at_ident("property") && matches!(self.peek_at(1).tok, Tok::Ident(_)) {
            self.next();
            let ty = self.ty()?;
            let name = self.ident("property name")?;
            let init = if self.eat(&Tok::Colon) { Some(self.expr()?) } else { None };
            return Ok(Member::PropertyDecl { ty, name, init, persist, span: start.to(self.prev_span()) });
        }
        if self.at_ident("signal") && matches!(self.peek_at(1).tok, Tok::Ident(_)) {
            self.next();
            let name = self.ident("signal name")?;
            let mut params = Vec::new();
            if self.eat(&Tok::LParen) {
                while !self.at(&Tok::RParen) {
                    let ty = self.ty()?;
                    let n = self.ident("parameter name")?;
                    params.push((ty, n));
                    if !self.eat(&Tok::Comma) {
                        break;
                    }
                }
                self.expect(&Tok::RParen)?;
            }
            return Ok(Member::SignalDecl { name, params, span: start.to(self.prev_span()) });
        }
        // `animate opacity: 200` — a transition on a visual property.
        if self.at_ident("animate") && matches!(self.peek_at(1).tok, Tok::Ident(_)) {
            self.next();
            let mut path = vec![self.ident("a property name")?];
            while self.eat(&Tok::Dot) {
                path.push(self.ident("a property name")?);
            }
            self.expect(&Tok::Colon)?;
            let ms = self.expr()?;
            // Optional easing name on the same line as the duration: `animate opacity: 200 easeOut`.
            let easing = if matches!(self.peek().tok, Tok::Ident(_)) && !self.peek().newline_before {
                Some(self.ident("an easing name")?)
            } else {
                None
            };
            return Ok(Member::Animate { path, ms, easing, span: start.to(self.prev_span()) });
        }
        // `enter: fade 200` / `exit: fade 150 easeOut` — animate an element as it appears or leaves.
        if (self.at_ident("enter") || self.at_ident("exit")) && matches!(self.peek_at(1).tok, Tok::Colon) {
            let on_exit = self.at_ident("exit");
            self.next();
            self.expect(&Tok::Colon)?;
            let kind = self.ident("a transition kind (fade)")?;
            let ms = self.expr()?;
            let easing = if matches!(self.peek().tok, Tok::Ident(_)) && !self.peek().newline_before {
                Some(self.ident("an easing name")?)
            } else {
                None
            };
            return Ok(Member::Lifecycle { on_exit, kind, ms, easing, span: start.to(self.prev_span()) });
        }
        if self.at_ident("if") && !next_is_colon {
            return self.member_if();
        }
        if self.at_ident("for") && !next_is_colon {
            self.next();
            let item = self.ident("loop variable")?;
            let index = if self.eat(&Tok::Comma) { Some(self.ident("index variable")?) } else { None };
            if !self.at_ident("in") {
                return self.err_here("`in`");
            }
            self.next();
            let model = self.expr()?;
            // Optional `if <cond>`: keep only the items for which it is true.
            let filter = if self.at_ident("if") {
                self.next();
                Some(self.expr()?)
            } else {
                None
            };
            // `{ children }`, or `: child` for a single element.
            let (body, end) = self.member_branch()?;
            return Ok(Member::For { item, index, model, filter, body, span: start.to(end) });
        }

        // `platform windows { ... } else platform android or ios { ... } else { ... }`:
        // the compiler keeps only the first arm matching the build target.
        if self.at_ident("platform") && matches!(self.peek_at(1).tok, Tok::Ident(_)) {
            self.next(); // `platform`
            let mut arms = Vec::new();
            let mut otherwise = Vec::new();
            let mut names = vec![self.ident("a platform name")?];
            while self.at_ident("or") {
                self.next();
                names.push(self.ident("a platform name")?);
            }
            self.expect(&Tok::LBrace)?;
            let body = self.members()?;
            let mut end = self.expect(&Tok::RBrace)?;
            arms.push(PlatformArm { names, body });
            while self.at_ident("else") {
                self.next();
                if self.at_ident("platform") {
                    self.next();
                    let mut names = vec![self.ident("a platform name")?];
                    while self.at_ident("or") {
                        self.next();
                        names.push(self.ident("a platform name")?);
                    }
                    self.expect(&Tok::LBrace)?;
                    let body = self.members()?;
                    end = self.expect(&Tok::RBrace)?;
                    arms.push(PlatformArm { names, body });
                } else {
                    self.expect(&Tok::LBrace)?;
                    otherwise = self.members()?;
                    end = self.expect(&Tok::RBrace)?;
                    break;
                }
            }
            return Ok(Member::Platform { arms, otherwise, span: start.to(end) });
        }

        // `Debug { children }`: a dev-only group (stripped in release builds).
        if self.at_ident("Debug") && self.peek_at(1).tok == Tok::LBrace {
            self.next();
            self.expect(&Tok::LBrace)?;
            let body = self.members()?;
            let end = self.expect(&Tok::RBrace)?;
            return Ok(Member::Debug { body, span: start.to(end) });
        }
        // `Assert { cond }` / `Assert { cond, "msg" }`: a dev-only check that renders nothing.
        if self.at_ident("Assert") && self.peek_at(1).tok == Tok::LBrace {
            self.next();
            self.expect(&Tok::LBrace)?;
            while self.eat(&Tok::Semi) {}
            let cond = self.expr()?;
            let label = self.src[cond.span.start as usize..cond.span.end as usize].trim().to_string();
            let msg = if self.eat(&Tok::Comma) { Some(self.expr()?) } else { None };
            while self.eat(&Tok::Semi) {}
            let end = self.expect(&Tok::RBrace)?;
            return Ok(Member::Assert { cond, msg, label, span: start.to(end) });
        }

        // Child element: `Type {`
        if let Tok::Ident(name) = &self.peek().tok
            && is_type_name(name)
            && self.peek_at(1).tok == Tok::LBrace
        {
            return Ok(Member::Child(self.element()?));
        }

        // Property path.
        let first = self.ident("a property, element or declaration")?;
        if is_handler_name(&first.name) && matches!(self.peek().tok, Tok::Colon | Tok::LParen) {
            let mut params = Vec::new();
            if self.eat(&Tok::LParen) {
                while !self.at(&Tok::RParen) {
                    params.push(self.ident("parameter name")?);
                    if !self.eat(&Tok::Comma) {
                        break;
                    }
                }
                self.expect(&Tok::RParen)?;
            }
            self.expect(&Tok::Colon)?;
            let body = if self.at(&Tok::LBrace) { self.block()? } else { vec![self.stmt()?] };
            return Ok(Member::Handler { name: first, params, body, span: start.to(self.prev_span()) });
        }
        let mut path = vec![first];
        while self.eat(&Tok::Dot) {
            path.push(self.ident("property name after `.`")?);
        }
        if self.eat(&Tok::TwoWay) {
            let target = self.expr()?;
            return Ok(Member::TwoWay { path, target, span: start.to(self.prev_span()) });
        }
        if self.at(&Tok::LBrace) && path.len() == 1 {
            return Err(Diagnostic::new(
                format!("element types start with an uppercase letter: `{}`", path[0].name),
                path[0].span,
            ));
        }
        if !self.at(&Tok::Colon) {
            return self.err_here("`:` after the property name");
        }
        self.next();
        let value = self.expr()?;
        Ok(Member::Binding { path, value, span: start.to(self.prev_span()) })
    }

    fn member_if(&mut self) -> PResult<Member> {
        self.nested(Self::member_if_inner)
    }

    fn member_if_inner(&mut self) -> PResult<Member> {
        let start = self.next().span;
        let cond = self.expr()?;
        let (then, mut end) = self.member_branch()?;
        let mut otherwise = Vec::new();
        if self.at_ident("else") {
            self.next();
            if self.at_ident("if") {
                let nested = self.member_if()?;
                end = self.prev_span();
                otherwise.push(nested);
            } else {
                let (branch, e) = self.member_branch()?;
                otherwise = branch;
                end = e;
            }
        }
        Ok(Member::If { cond, then, otherwise, span: start.to(end) })
    }

    /// An `if`/`else` branch in the element tree: either `{ members }`, or the
    /// single-child shortcut `: <one member>`.
    fn member_branch(&mut self) -> PResult<(Vec<Member>, Span)> {
        if self.eat(&Tok::Colon) {
            let m = self.member()?;
            Ok((vec![m], self.prev_span()))
        } else {
            self.expect(&Tok::LBrace)?;
            let v = self.members()?;
            let end = self.expect(&Tok::RBrace)?;
            Ok((v, end))
        }
    }

    /// `@preview ["Name"] [each k in [..]] [Component] { key: value … }`. A target component
    /// written before the `{` is the explicit form (a `*.preview.weft` file); without one the
    /// decoration attaches to the `component` below it (target left blank here).
    fn preview_decl(&mut self) -> PResult<Preview> {
        let start = self.next().span; // `@`
        if !self.at_ident("preview") {
            return self.err_here("`preview` after `@`");
        }
        self.next();
        let name = if let Tok::Str(pieces) = &self.peek().tok {
            match pieces.as_slice() {
                [StrPiece::Text(t)] => {
                    let t = t.clone();
                    self.next();
                    Some(t)
                }
                _ => return self.err_here("a plain preview name"),
            }
        } else {
            None
        };
        let mut each = None;
        if self.at_ident("each") {
            self.next();
            let key = self.ident("a parameter name")?;
            if !self.at_ident("in") {
                return self.err_here("`in`");
            }
            self.next();
            self.expect(&Tok::LBracket)?;
            let mut vals = Vec::new();
            while !self.at(&Tok::RBracket) {
                vals.push(self.expr()?);
                if !self.eat(&Tok::Comma) {
                    break;
                }
            }
            self.expect(&Tok::RBracket)?;
            each = Some((key, vals));
        }
        let mut target = Ident { name: String::new(), span: start };
        if let Tok::Ident(n) = &self.peek().tok
            && is_type_name(n)
        {
            target = self.ident("a component name")?;
        }
        self.expect(&Tok::LBrace)?;
        let mut params = Vec::new();
        loop {
            while self.eat(&Tok::Semi) {}
            if self.at(&Tok::RBrace) || self.at(&Tok::Eof) {
                break;
            }
            let key = self.ident("a property name")?;
            self.expect(&Tok::Colon)?;
            let value = self.expr()?;
            params.push((key, value));
            if !self.eat(&Tok::Comma) && !self.at(&Tok::RBrace) && !self.peek().newline_before {
                return self.err_here("`,`, a newline, or `}`");
            }
        }
        let end = self.expect(&Tok::RBrace)?;
        Ok(Preview { name, target, params, each, span: start.to(end) })
    }

    fn ty(&mut self) -> PResult<Type> {
        self.nested(Self::ty_inner)
    }

    fn ty_inner(&mut self) -> PResult<Type> {
        let name = self.ident("a type such as `int`, `string`, `list<int>`")?;
        if name.name == "list" && self.eat(&Tok::Lt) {
            let inner = self.ty()?;
            self.expect(&Tok::Gt)?;
            return Ok(Type::List(Box::new(inner)));
        }
        if name.name == "map" && self.eat(&Tok::Lt) {
            let inner = self.ty()?;
            self.expect(&Tok::Gt)?;
            return Ok(Type::Map(Box::new(inner)));
        }
        Ok(Type::Named(name))
    }

    // ---------- statements ----------

    fn block(&mut self) -> PResult<Vec<Stmt>> {
        self.expect(&Tok::LBrace)?;
        let mut out = Vec::new();
        loop {
            while self.eat(&Tok::Semi) {}
            if self.at(&Tok::RBrace) {
                break;
            }
            if self.at(&Tok::Eof) {
                return self.err_here("`}`");
            }
            out.push(self.stmt()?);
            self.end_of_item()?;
        }
        self.expect(&Tok::RBrace)?;
        Ok(out)
    }

    fn stmt(&mut self) -> PResult<Stmt> {
        self.nested(Self::stmt_inner)
    }

    fn stmt_inner(&mut self) -> PResult<Stmt> {
        let start = self.peek().span;
        if self.at_ident("if") {
            self.next();
            let cond = self.expr()?;
            let then = self.stmt_branch()?;
            let mut otherwise = Vec::new();
            if self.at_ident("else") {
                self.next();
                otherwise = if self.at_ident("if") { vec![self.stmt()?] } else { self.stmt_branch()? };
            }
            return Ok(Stmt::If { cond, then, otherwise, span: start.to(self.prev_span()) });
        }
        if self.at_ident("return") {
            self.next();
            let value = if self.at(&Tok::Semi) || self.at(&Tok::RBrace) || self.peek().newline_before {
                None
            } else {
                Some(self.expr()?)
            };
            return Ok(Stmt::Return(value, start.to(self.prev_span())));
        }
        let target = self.expr()?;
        let op = match self.peek().tok {
            Tok::Assign => AssignOp::Set,
            Tok::PlusEq => AssignOp::Add,
            Tok::MinusEq => AssignOp::Sub,
            Tok::StarEq => AssignOp::Mul,
            Tok::SlashEq => AssignOp::Div,
            _ => return Ok(Stmt::Expr(target)),
        };
        if !matches!(target.kind, ExprKind::Name(_) | ExprKind::Member(..) | ExprKind::Index(..)) {
            return Err(Diagnostic::new("only a property can be assigned", target.span));
        }
        self.next();
        let value = self.expr()?;
        Ok(Stmt::Assign { span: target.span.to(value.span), target, op, value })
    }

    /// An `if`/`else` branch in a handler: either `{ statements }`, or the single-
    /// statement shortcut `: <one statement>`.
    fn stmt_branch(&mut self) -> PResult<Vec<Stmt>> {
        if self.eat(&Tok::Colon) { Ok(vec![self.stmt()?]) } else { self.block() }
    }

    // ---------- expressions ----------

    pub(crate) fn expr(&mut self) -> PResult<Expr> {
        self.nested(Self::ternary)
    }

    fn ternary(&mut self) -> PResult<Expr> {
        let cond = self.binary(0)?;
        if self.at(&Tok::Question) && !self.peek().newline_before {
            self.next();
            let a = self.expr()?;
            self.expect(&Tok::Colon)?;
            let b = self.expr()?;
            let span = cond.span.to(b.span);
            return Ok(Expr { kind: ExprKind::Ternary(Box::new(cond), Box::new(a), Box::new(b)), span });
        }
        Ok(cond)
    }

    fn binop(&self) -> Option<(BinOp, u8)> {
        let t = self.peek();
        if t.newline_before {
            return None;
        }
        Some(match t.tok {
            Tok::OrOr => (BinOp::Or, 1),
            Tok::AndAnd => (BinOp::And, 2),
            Tok::EqEq => (BinOp::Eq, 3),
            Tok::NotEq => (BinOp::Ne, 3),
            Tok::Lt => (BinOp::Lt, 4),
            Tok::Gt => (BinOp::Gt, 4),
            Tok::Le => (BinOp::Le, 4),
            Tok::Ge => (BinOp::Ge, 4),
            Tok::Plus => (BinOp::Add, 5),
            Tok::Minus => (BinOp::Sub, 5),
            Tok::Star => (BinOp::Mul, 6),
            Tok::Slash => (BinOp::Div, 6),
            Tok::Percent => (BinOp::Rem, 6),
            _ => return None,
        })
    }

    fn binary(&mut self, min: u8) -> PResult<Expr> {
        let mut lhs = self.unary()?;
        let mut len = self.depth;
        while let Some((op, prec)) = self.binop() {
            if prec <= min {
                break;
            }
            self.check_depth(len)?;
            len += 1;
            self.next();
            let rhs = self.binary(prec)?;
            let span = lhs.span.to(rhs.span);
            lhs = Expr { kind: ExprKind::Binary(op, Box::new(lhs), Box::new(rhs)), span };
        }
        Ok(lhs)
    }

    fn unary(&mut self) -> PResult<Expr> {
        let op = match self.peek().tok {
            Tok::Minus => UnOp::Neg,
            Tok::Not => UnOp::Not,
            _ => return self.postfix(),
        };
        let s = self.next().span;
        let e = self.nested(Self::unary)?;
        let span = s.to(e.span);
        Ok(Expr { kind: ExprKind::Unary(op, Box::new(e)), span })
    }

    fn postfix(&mut self) -> PResult<Expr> {
        let mut e = self.primary()?;
        let mut len = self.depth;
        loop {
            if self.peek().newline_before {
                break;
            }
            self.check_depth(len)?;
            len += 1;
            match self.peek().tok {
                Tok::Dot => {
                    self.next();
                    let m = self.ident("member name after `.`")?;
                    let span = e.span.to(m.span);
                    e = Expr { kind: ExprKind::Member(Box::new(e), m), span };
                }
                Tok::LParen => {
                    self.next();
                    let mut args = Vec::new();
                    while !self.at(&Tok::RParen) {
                        args.push(self.expr()?);
                        if !self.eat(&Tok::Comma) {
                            break;
                        }
                    }
                    let end = self.expect(&Tok::RParen)?;
                    let span = e.span.to(end);
                    e = Expr { kind: ExprKind::Call(Box::new(e), args), span };
                }
                Tok::LBracket => {
                    self.next();
                    let idx = self.expr()?;
                    let end = self.expect(&Tok::RBracket)?;
                    let span = e.span.to(end);
                    e = Expr { kind: ExprKind::Index(Box::new(e), Box::new(idx)), span };
                }
                _ => break,
            }
        }
        Ok(e)
    }

    fn primary(&mut self) -> PResult<Expr> {
        let t = self.peek().clone();
        let kind = match t.tok {
            Tok::Int(v) => ExprKind::Int(v),
            Tok::Real(v) => ExprKind::Real(v),
            Tok::Color(v) => ExprKind::Color(v),
            Tok::Ident(ref s) if s == "true" => ExprKind::Bool(true),
            Tok::Ident(ref s) if s == "false" => ExprKind::Bool(false),
            // `Json { … }`: an object literal with an explicit tag.
            Tok::Ident(ref s) if s == "Json" && self.peek_at(1).tok == Tok::LBrace => {
                self.next();
                return self.object_literal(t.span);
            }
            // `switch(x) { … }`: a value chosen by matching `x`.
            Tok::Ident(ref s) if s == "switch" && self.peek_at(1).tok == Tok::LParen => {
                self.next();
                return self.switch_expr(t.span);
            }
            Tok::Ident(ref s) => ExprKind::Name(s.clone()),
            Tok::Str(ref pieces) => {
                let mut parts = Vec::new();
                for p in pieces {
                    match p {
                        StrPiece::Text(s) => parts.push(StrPart::Text(s.clone())),
                        StrPiece::Expr(sp) => {
                            let toks = lex_range(self.src, sp.start as usize, sp.end as usize)?;
                            let mut sub = Parser { src: self.src, toks, pos: 0, depth: self.depth };
                            let e = sub.expr()?;
                            if !sub.at(&Tok::Eof) {
                                return sub.err_here("`}` to close the interpolation");
                            }
                            parts.push(StrPart::Expr(e));
                        }
                    }
                }
                ExprKind::Str(parts)
            }
            Tok::LParen => {
                self.next();
                let e = self.expr()?;
                let end = self.expect(&Tok::RParen)?;
                return Ok(Expr { kind: e.kind, span: t.span.to(end) });
            }
            Tok::LBracket => {
                self.next();
                let mut items = Vec::new();
                while !self.at(&Tok::RBracket) {
                    items.push(self.expr()?);
                    if !self.eat(&Tok::Comma) {
                        break;
                    }
                }
                let end = self.expect(&Tok::RBracket)?;
                return Ok(Expr { kind: ExprKind::List(items), span: t.span.to(end) });
            }
            // A bare object literal `{ key: value, … }` in expression position.
            Tok::LBrace => return self.object_literal(t.span),
            _ => return self.err_here("an expression"),
        };
        self.next();
        Ok(Expr { kind, span: t.span })
    }

    /// `{ key: value, … }` — pairs separated by a comma or a newline. `start` is the
    /// span of the opening `{` (or the `Json` tag). The `{` is still the current token.
    fn object_literal(&mut self, start: Span) -> PResult<Expr> {
        self.expect(&Tok::LBrace)?;
        let mut fields = Vec::new();
        loop {
            while self.eat(&Tok::Semi) {}
            if self.at(&Tok::RBrace) || self.at(&Tok::Eof) {
                break;
            }
            let key = self.ident("a field name")?;
            self.expect(&Tok::Colon)?;
            let value = self.expr()?;
            fields.push((key, value));
            if !self.eat(&Tok::Comma) && !self.at(&Tok::RBrace) && !self.peek().newline_before {
                return self.err_here("`,`, a newline, or `}`");
            }
        }
        let end = self.expect(&Tok::RBrace)?;
        Ok(Expr { kind: ExprKind::Object(fields), span: start.to(end) })
    }

    /// `switch(scrut) { key, …: value  …  else: default }`. `start` is the span of the
    /// `switch` keyword, already consumed; the `(` is the current token.
    fn switch_expr(&mut self, start: Span) -> PResult<Expr> {
        self.expect(&Tok::LParen)?;
        let scrut = self.expr()?;
        self.expect(&Tok::RParen)?;
        self.expect(&Tok::LBrace)?;
        let mut arms = Vec::new();
        let mut default = None;
        loop {
            while self.eat(&Tok::Semi) {}
            if self.at(&Tok::RBrace) || self.at(&Tok::Eof) {
                break;
            }
            if self.at_ident("else") {
                self.next();
                self.expect(&Tok::Colon)?;
                default = Some(Box::new(self.expr()?));
            } else {
                let mut keys = vec![self.switch_key()?];
                while self.eat(&Tok::Comma) {
                    if self.at(&Tok::Colon) {
                        break;
                    }
                    keys.push(self.switch_key()?);
                }
                self.expect(&Tok::Colon)?;
                let value = self.expr()?;
                arms.push(SwitchArm { keys, value });
            }
            if !self.eat(&Tok::Comma) && !self.at(&Tok::RBrace) && !self.peek().newline_before {
                return self.err_here("`,`, a newline, or `}`");
            }
        }
        let end = self.expect(&Tok::RBrace)?;
        Ok(Expr { kind: ExprKind::Switch { scrut: Box::new(scrut), arms, default }, span: start.to(end) })
    }

    /// One key of a `switch` arm: a literal or a bare name (an enum case, or a string
    /// value's text). A unary expression, so a `:` or `,` ends it.
    fn switch_key(&mut self) -> PResult<Expr> {
        self.unary()
    }
}
