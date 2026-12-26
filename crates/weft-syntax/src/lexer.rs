use crate::diag::{Diagnostic, Span};

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Ident(String),
    Int(i64),
    Real(f64),
    /// Raw string contents (escapes resolved except `\{` which is kept as a marker, see `StrPiece`).
    Str(Vec<StrPiece>),
    Color(u32),
    // punctuation
    LBrace,
    RBrace,
    LParen,
    RParen,
    LBracket,
    RBracket,
    Colon,
    Semi,
    Comma,
    Dot,
    Question,
    TwoWay, // <=>
    Assign,
    PlusEq,
    MinusEq,
    StarEq,
    SlashEq,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Not,
    EqEq,
    NotEq,
    Lt,
    Gt,
    Le,
    Ge,
    AndAnd,
    OrOr,
    At, // @
    Eof,
}

/// A piece of a string literal: plain text, or an interpolated `{expr}` (source span of the expression).
#[derive(Clone, Debug, PartialEq)]
pub enum StrPiece {
    Text(String),
    Expr(Span),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub tok: Tok,
    pub span: Span,
    /// A line break separates this token from the previous one.
    pub newline_before: bool,
}

pub fn lex(src: &str) -> Result<Vec<Token>, Diagnostic> {
    lex_range(src, 0, src.len())
}

/// Lex `src[start..end]`, keeping spans relative to the whole `src`.
pub fn lex_range(src: &str, start: usize, end: usize) -> Result<Vec<Token>, Diagnostic> {
    let b = src.as_bytes();
    // The mark that some editors put at the start of a file is not a part of the text.
    let mut i = start + if src[start..end].starts_with('\u{feff}') { 3 } else { 0 };
    let mut out = Vec::new();
    let mut nl = false;
    while i < end {
        let c = b[i];
        match c {
            b'\n' => {
                nl = true;
                i += 1;
                continue;
            }
            b' ' | b'\t' | b'\r' => {
                i += 1;
                continue;
            }
            b'/' if i + 1 < end && b[i + 1] == b'/' => {
                while i < end && b[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
            b'/' if i + 1 < end && b[i + 1] == b'*' => {
                let s = i;
                i += 2;
                loop {
                    if i + 1 >= end {
                        return Err(Diagnostic::new("unterminated block comment", Span::new(s, s + 2)));
                    }
                    if b[i] == b'\n' {
                        nl = true;
                    }
                    if b[i] == b'*' && b[i + 1] == b'/' {
                        i += 2;
                        break;
                    }
                    i += 1;
                }
                continue;
            }
            _ => {}
        }
        let s = i;
        let first = src[i..end].chars().next().unwrap_or('\0');
        let tok = if first.is_alphabetic() || first == '_' {
            // identifiers may be Russian (`Кнопка`, `счёт`): see `lang`
            for ch in src[i..end].chars() {
                if !(ch.is_alphanumeric() || ch == '_') {
                    break;
                }
                i += ch.len_utf8();
            }
            let word = &src[s..i];
            if crate::lang::OPEN_WORDS.contains(&word) {
                Tok::LBrace
            } else if crate::lang::CLOSE_WORDS.contains(&word) {
                Tok::RBrace
            } else {
                Tok::Ident(crate::lang::to_en(word).unwrap_or_else(|| word.to_string()))
            }
        } else if c.is_ascii_digit() {
            while i < end && (b[i].is_ascii_digit() || b[i] == b'_') {
                i += 1;
            }
            let mut real = false;
            if i + 1 < end && b[i] == b'.' && b[i + 1].is_ascii_digit() {
                real = true;
                i += 1;
                while i < end && (b[i].is_ascii_digit() || b[i] == b'_') {
                    i += 1;
                }
            }
            let text: String = src[s..i].chars().filter(|&c| c != '_').collect();
            if real {
                match text.parse::<f64>() {
                    Ok(v) if v.is_finite() => Tok::Real(v),
                    _ => return Err(Diagnostic::new("number is too large", Span::new(s, i))),
                }
            } else {
                match text.parse() {
                    Ok(v) => Tok::Int(v),
                    Err(_) => {
                        return Err(Diagnostic::new("integer literal is too large", Span::new(s, i)));
                    }
                }
            }
        } else if c == b'#' {
            i += 1;
            for ch in src[i..end].chars().take_while(|c| c.is_alphanumeric()) {
                i += ch.len_utf8();
            }
            match parse_color(&src[s + 1..i]) {
                Some(v) => Tok::Color(v),
                None => {
                    return Err(Diagnostic::new(
                        "color must be #rgb, #rgba, #rrggbb or #rrggbbaa",
                        Span::new(s, i.max(s + 1)),
                    ));
                }
            }
        } else if c == b'"' && src[i..end].starts_with(r#"""""#) {
            // """raw, multi-line text""": no escapes, no interpolation (shader code, templates)
            let body = i + 3;
            let Some(close) = src[body..end].find(r#"""""#) else {
                return Err(Diagnostic::new(r#"unterminated `"""` string"#, Span::new(i, i + 3)));
            };
            i = body + close + 3;
            // The same text whichever line ends the file has.
            Tok::Str(vec![StrPiece::Text(src[body..body + close].replace("\r\n", "\n"))])
        } else if c == b'"' {
            let (pieces, next) = lex_string(src, i, end)?;
            i = next;
            Tok::Str(pieces)
        } else {
            let two = if i + 1 < end { src.get(i..i + 2).unwrap_or("") } else { "" };
            let three = if i + 2 < end { src.get(i..i + 3).unwrap_or("") } else { "" };
            let (t, len) = if three == "<=>" {
                (Tok::TwoWay, 3)
            } else {
                match two {
                    "+=" => (Tok::PlusEq, 2),
                    "-=" => (Tok::MinusEq, 2),
                    "*=" => (Tok::StarEq, 2),
                    "/=" => (Tok::SlashEq, 2),
                    "==" => (Tok::EqEq, 2),
                    "!=" => (Tok::NotEq, 2),
                    "<=" => (Tok::Le, 2),
                    ">=" => (Tok::Ge, 2),
                    "&&" => (Tok::AndAnd, 2),
                    "||" => (Tok::OrOr, 2),
                    _ => {
                        let t = match c {
                            b'{' => Tok::LBrace,
                            b'}' => Tok::RBrace,
                            b'(' => Tok::LParen,
                            b')' => Tok::RParen,
                            b'[' => Tok::LBracket,
                            b']' => Tok::RBracket,
                            b':' => Tok::Colon,
                            b';' => Tok::Semi,
                            b',' => Tok::Comma,
                            b'.' => Tok::Dot,
                            b'?' => Tok::Question,
                            b'=' => Tok::Assign,
                            b'+' => Tok::Plus,
                            b'-' => Tok::Minus,
                            b'*' => Tok::Star,
                            b'/' => Tok::Slash,
                            b'%' => Tok::Percent,
                            b'!' => Tok::Not,
                            b'<' => Tok::Lt,
                            b'>' => Tok::Gt,
                            b'@' => Tok::At,
                            _ => {
                                let ch = src[i..].chars().next().unwrap();
                                let hint = if ch == '\'' { "; a string is written in double quotes" } else { "" };
                                return Err(Diagnostic::new(
                                    format!("unexpected character `{ch}`{hint}"),
                                    Span::new(i, i + ch.len_utf8()),
                                ));
                            }
                        };
                        (t, 1)
                    }
                }
            };
            i += len;
            t
        };
        out.push(Token { tok, span: Span::new(s, i), newline_before: nl });
        nl = false;
    }
    out.push(Token { tok: Tok::Eof, span: Span::new(end, end), newline_before: true });
    Ok(out)
}

fn parse_color(hex: &str) -> Option<u32> {
    let v = u32::from_str_radix(hex, 16).ok()?;
    let expand = |v: u32, n: u32| -> u32 {
        // nibble-per-channel -> byte-per-channel
        let mut out = 0;
        for k in (0..n).rev() {
            let nib = (v >> (k * 4)) & 0xf;
            out = (out << 8) | (nib * 0x11);
        }
        out
    };
    Some(match hex.len() {
        3 => (expand(v, 3) << 8) | 0xff,
        4 => expand(v, 4),
        6 => (v << 8) | 0xff,
        8 => v,
        _ => return None,
    })
}

/// Lex a string literal starting at the opening quote. Returns pieces and the index after the closing quote.
fn lex_string(src: &str, open: usize, end: usize) -> Result<(Vec<StrPiece>, usize), Diagnostic> {
    let b = src.as_bytes();
    let mut i = open + 1;
    let mut pieces = Vec::new();
    let mut text = String::new();
    loop {
        if i >= end || b[i] == b'\n' {
            return Err(Diagnostic::new("unterminated string", Span::new(open, i)));
        }
        match b[i] {
            b'"' => {
                i += 1;
                break;
            }
            b'\\' => {
                let esc = src[i + 1..].chars().next().unwrap_or(' ');
                let r = match esc {
                    'n' => '\n',
                    't' => '\t',
                    '"' => '"',
                    '\\' => '\\',
                    '{' => '{',
                    '}' => '}',
                    _ => {
                        return Err(Diagnostic::new(
                            format!("unknown escape `\\{esc}`"),
                            Span::new(i, i + 1 + esc.len_utf8()),
                        ));
                    }
                };
                text.push(r);
                i += 1 + esc.len_utf8();
            }
            b'{' => {
                let s = i;
                let mut depth = 1;
                i += 1;
                while i < end && depth > 0 {
                    match b[i] {
                        b'{' => depth += 1,
                        b'}' => depth -= 1,
                        b'"' | b'\n' => break,
                        _ => {}
                    }
                    i += 1;
                }
                if depth != 0 {
                    return Err(Diagnostic::new(
                        "unclosed `{` in string (write `\\{` for a literal brace)",
                        Span::new(s, s + 1),
                    ));
                }
                if !text.is_empty() {
                    pieces.push(StrPiece::Text(std::mem::take(&mut text)));
                }
                if src[s + 1..i - 1].trim().is_empty() {
                    return Err(Diagnostic::new("empty `{}` in string", Span::new(s, i)));
                }
                pieces.push(StrPiece::Expr(Span::new(s + 1, i - 1)));
            }
            _ => {
                let ch = src[i..].chars().next().unwrap();
                text.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    if !text.is_empty() || pieces.is_empty() {
        pieces.push(StrPiece::Text(text));
    }
    Ok((pieces, i))
}
