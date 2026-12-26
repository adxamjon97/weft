//! `weft fmt`: one style for every `.weft` file.
//!
//! - 2 spaces per level, never tabs;
//! - one member per line: `a: 1; b: 2` becomes two lines;
//! - every `{ ... }` block with content is opened on its own lines (`Badge {}` stays);
//! - an `if` or `for` around a single element is written `for x in list: Row {`, with one `}`;
//! - at most one blank line in a row, no trailing spaces, a newline at the end.
//!
//! Comments and strings (including `"""raw"""` text) are kept exactly as written.
//! The formatter works on the text, not on the AST, so it never loses a comment.

const INDENT: &str = "  ";
/// The parser refuses deeper code long before; without an end the spaces would fill the memory.
const MOST_INDENTS: usize = 200;

/// Format and write the code in `lang`, or in the file's own language (a file with any
/// Russian Weft word stays Russian, with `Начало … Конец` blocks).
pub fn format_lang(src: &str, lang: Option<crate::lang::Lang>) -> Result<String, crate::Diagnostic> {
    use crate::lang::{self, Lang};
    match lang {
        // No `--lang`: keep the file's own words, synonyms (`ha`/`rost`) and block style as written.
        None => Ok(format(src)),
        // `--lang en`: canonical English with braces.
        Some(Lang::En) => Ok(format(&lang::translate(src, Lang::En)?)),
        // `--lang ru|uz`: normalize through English, then write the canonical words of that language.
        Some(l) => lang::translate(&format(&lang::translate(src, Lang::En)?), l),
    }
}

/// Format `.weft` source written with braces. The result parses to the same program as the input.
pub fn format(src: &str) -> String {
    // A file with the line ends of Windows keeps them.
    if src.contains("\r\n") {
        return lay_out(&src.replace("\r\n", "\n")).replace('\n', "\r\n");
    }
    lay_out(src)
}

fn lay_out(src: &str) -> String {
    let mut f = Fmt { out: String::new(), depth: 0, brk: false, src_lines: 0, no_blank: true, line_start: true };
    let b = src.as_bytes();
    let mut i = 0;
    // Line breaks in the source at the start of the file are dropped.
    while i < b.len() {
        let c = b[i];
        match c {
            b'\n' => {
                f.src_lines += 1;
                f.line_start = true;
                i += 1;
            }
            b' ' | b'\t' | b'\r' => {
                // Leading whitespace is replaced by the indent; inner spacing is kept as one space.
                let s = i;
                while i < b.len() && matches!(b[i], b' ' | b'\t' | b'\r') {
                    i += 1;
                }
                if !f.line_start && i < b.len() && b[i] != b'\n' {
                    f.out.push_str(if src[s..i].contains(['\t', '\r']) { " " } else { &src[s..i] });
                }
            }
            // `import { A, B } from "x.weft"` stays on one line as written.
            b'i' if f.depth == 0 && f.line_start && src[i..].starts_with("import") => {
                let e = src[i..].find('\n').map_or(b.len(), |n| i + n);
                f.text(src[i..e].trim_end());
                i = e;
            }
            // `@preview "X" { ... }` on one line stays on one line (braces balanced).
            b'@' if f.depth == 0 && f.line_start => {
                let e = src[i..].find('\n').map_or(b.len(), |n| i + n);
                let line = &src[i..e];
                if balanced(line.as_bytes()) {
                    f.text(line.trim_end());
                    i = e;
                } else {
                    f.text("@");
                    i += 1;
                }
            }
            b'/' if b.get(i + 1) == Some(&b'/') => {
                let e = src[i..].find('\n').map_or(b.len(), |n| i + n);
                f.text(src[i..e].trim_end());
                i = e;
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                let e = src[i + 2..].find("*/").map_or(b.len(), |n| i + 2 + n + 2);
                f.text(&src[i..e]);
                i = e;
            }
            b'"' if src[i..].starts_with("\"\"\"") => {
                let e = src[i + 3..].find("\"\"\"").map_or(b.len(), |n| i + 3 + n + 3);
                f.text(&src[i..e]);
                i = e;
            }
            b'"' => {
                let e = string_end(b, i);
                f.text(&src[i..e]);
                i = e;
            }
            b'{' => {
                // `{}` (also `{ }`) stays as it is.
                let mut j = i + 1;
                while j < b.len() && matches!(b[j], b' ' | b'\t') {
                    j += 1;
                }
                if b.get(j) == Some(&b'}') {
                    f.text("{}");
                    i = j + 1;
                } else {
                    f.text("{");
                    f.depth += 1;
                    f.newline();
                    f.no_blank = true;
                    i += 1;
                }
            }
            b'}' => {
                f.newline();
                f.no_blank = true; // no blank line before `}`
                f.depth = f.depth.saturating_sub(1);
                f.text("}");
                i += 1;
                // `} else {` stays on one line.
                let mut j = i;
                while j < b.len() && matches!(b[j], b' ' | b'\t' | b'\r' | b'\n') {
                    j += 1;
                }
                // `else:` is an arm of a `switch`, after a value that ends with `}`.
                let word = src[j..].strip_prefix("else");
                if word.is_some_and(|r| {
                    !r.starts_with(|c: char| c.is_alphanumeric() || c == '_') && !r.trim_start().starts_with(':')
                }) {
                    f.out.push(' ');
                    f.text("else");
                    i = j + 4;
                } else if !continues(&src[i..]) {
                    f.newline();
                }
            }
            b';' => {
                f.newline();
                i += 1;
            }
            _ => {
                let ch = src[i..].chars().next().unwrap();
                if ch.is_alphabetic() || ch == '_' {
                    // A whole identifier. `Begin`/`Начало`/`Boşlaş` open a block, `End`/… close one.
                    let s = i;
                    for c in src[i..].chars() {
                        if c.is_alphanumeric() || c == '_' {
                            i += c.len_utf8();
                        } else {
                            break;
                        }
                    }
                    let word = &src[s..i];
                    // Only the non-English block words (`Начало`, `Boşlaş`, …) are laid out as blocks;
                    // ASCII `Begin`/`End` stay plain idents so `key End` in a test is not mistaken for one.
                    if !word.is_ascii() && crate::lang::OPEN_WORDS.contains(&word) {
                        f.text(word);
                        f.depth += 1;
                        f.newline();
                        f.no_blank = true;
                    } else if !word.is_ascii() && crate::lang::CLOSE_WORDS.contains(&word) {
                        f.newline();
                        f.no_blank = true;
                        f.depth = f.depth.saturating_sub(1);
                        f.text(word);
                        f.newline();
                    } else if word == "Assert" && one_line_block(b, i) {
                        // `Assert { cond }` stays on one line when it fits.
                        let mut j = i;
                        while matches!(b[j], b' ' | b'\t') {
                            j += 1;
                        }
                        let close = matching_brace(b, j);
                        f.text(word);
                        f.out.push(' ');
                        f.out.push_str(&src[j..close]);
                        i = close;
                    } else {
                        f.text(word);
                    }
                } else {
                    let mut buf = [0u8; 4];
                    f.text(ch.encode_utf8(&mut buf));
                    i += ch.len_utf8();
                }
            }
        }
    }
    let mut out = f.out.trim_end().to_string();
    out.push('\n');
    join_single(&out)
}

/// The longest line that `join_single` makes, in characters.
const JOINED: usize = 100;

/// `for x in list {` around one element becomes `for x in list: Row {`, and `if` likewise when it
/// has no `else`. `text` is formatted already.
fn join_single(text: &str) -> String {
    let mut lines: Vec<String> = text.trim_end_matches('\n').split('\n').map(String::from).collect();
    // From the innermost block out, so a block that was joined is seen as it will stay.
    for start in (0..lines.len()).rev() {
        if let Some((close, head)) = single_element(&lines, start) {
            lines[start] = head;
            for l in &mut lines[start + 2..close] {
                *l = l.strip_prefix(INDENT).unwrap_or(l).to_string();
            }
            lines.remove(close);
            lines.remove(start + 1);
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    // Only if the text still parses: a file with an error in it stays as it was.
    if out != text && crate::parse(&out).is_ok() { out } else { text.to_string() }
}

/// If the block opened on line `start` is an `if` or `for` with one element in it and nothing else:
/// the line that closes the block, and the line that replaces `start` and the one after it.
fn single_element(lines: &[String], start: usize) -> Option<(usize, String)> {
    use crate::lang::{CLOSE_WORDS, OPEN_WORDS, to_en};
    let indent = |l: &str| l.len() - l.trim_start().len();
    let english = |w: &str| to_en(w).unwrap_or_else(|| w.to_string());
    let opens = |w: &str| w == "{" || OPEN_WORDS.contains(&w);
    let closes = |w: &str| w == "}" || CLOSE_WORDS.contains(&w);

    let (outer, inner) = (lines.get(start)?, lines.get(start + 1)?.trim());
    let (head, open) = outer.trim_end().rsplit_once(' ')?;
    if !opens(open) || !matches!(english(head.split_whitespace().next()?).as_str(), "if" | "for") {
        return None;
    }
    let (name, block) = inner.split_once(' ')?;
    if !name.chars().next()?.is_uppercase()
        || !name.chars().all(|c| c.is_alphanumeric() || c == '_')
        || matches!(english(name).as_str(), "Debug" | "Assert")
    {
        return None;
    }
    let close = start + 1 + lines[start + 1..].iter().position(|l| !l.is_empty() && indent(l) <= indent(outer))?;
    let last = if block == "{}" {
        start + 1
    } else if opens(block) {
        let end = |l: &String| !l.is_empty() && indent(l) <= indent(outer) + INDENT.len();
        start + 2 + lines[start + 2..].iter().position(end)?
    } else {
        return None;
    };
    // Text of several lines has its own indents.
    let plain = |l: &String| !l.contains("\"\"\"") && !l.contains("/*");
    if last + 1 != close || !closes(lines[close].trim()) || !lines[start..=close].iter().all(plain) {
        return None;
    }
    let after = lines.get(close + 1).and_then(|l| l.split_whitespace().next());
    if after.is_some_and(|w| english(w) == "else") {
        return None;
    }
    let joined = format!("{head}: {inner}");
    (joined.chars().count() <= JOINED).then_some((close, joined))
}

/// Does an expression go on after the `}` of a map or a `switch`: `{ a: 1 }.a`, `len({ a: 1 })`?
/// A line break here would end it.
fn continues(rest: &str) -> bool {
    let rest = rest.trim_start_matches([' ', '\t', '\r']);
    rest.starts_with(|c| ".,)]?:+-*/%=!<>&|".contains(c)) && !rest.starts_with("//") && !rest.starts_with("/*")
}

/// Are there as many `{` as `}` outside of the strings of a line?
fn balanced(b: &[u8]) -> bool {
    let (mut open, mut i) = (0, 0);
    while i < b.len() {
        match b[i] {
            b'"' => i = string_end(b, i) - 1,
            b'{' => open += 1,
            b'}' => open -= 1,
            _ => {}
        }
        i += 1;
    }
    open == 0
}

/// Does `b[i..]`, after spaces, begin a `{ … }` whose braces balance before the next newline?
fn one_line_block(b: &[u8], i: usize) -> bool {
    let mut j = i;
    while j < b.len() && matches!(b[j], b' ' | b'\t') {
        j += 1;
    }
    if b.get(j) != Some(&b'{') {
        return false;
    }
    let mut depth = 0;
    while j < b.len() {
        match b[j] {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return true;
                }
            }
            b'\n' => return false,
            _ => {}
        }
        j += 1;
    }
    false
}

/// Index just past the `}` that closes the `{` at `j` (assumes it balances).
fn matching_brace(b: &[u8], j: usize) -> usize {
    let mut depth = 0;
    let mut k = j;
    while k < b.len() {
        match b[k] {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return k + 1;
                }
            }
            _ => {}
        }
        k += 1;
    }
    k
}

/// End (exclusive) of a `"..."` string starting at `i`, minding `\"` and `{ "nested" }`.
fn string_end(b: &[u8], i: usize) -> usize {
    let mut j = i + 1;
    let mut brace = 0;
    // The braces around each string that this one is in.
    let mut outer = Vec::new();
    while j < b.len() {
        match b[j] {
            b'\\' => j += 1,
            b'{' => brace += 1,
            b'}' if brace > 0 => brace -= 1,
            b'"' if brace > 0 => outer.push(std::mem::take(&mut brace)),
            b'"' => match outer.pop() {
                Some(n) => brace = n,
                None => return j + 1,
            },
            b'\n' => return j,
            _ => {}
        }
        j += 1;
    }
    b.len()
}

struct Fmt {
    out: String,
    depth: usize,
    /// A line break is required before the next text (after `{`, `;`, `}`).
    brk: bool,
    /// Line breaks in the source since the last text (two or more keep one blank line).
    src_lines: usize,
    /// No blank line here (right after `{`, right before `}`).
    no_blank: bool,
    line_start: bool,
}

impl Fmt {
    fn newline(&mut self) {
        self.brk = true;
        self.line_start = true;
    }

    fn text(&mut self, t: &str) {
        if (self.brk || self.src_lines > 0) && !self.out.is_empty() {
            let trimmed = self.out.trim_end_matches([' ', '\t']).len();
            self.out.truncate(trimmed);
            self.out.push('\n');
            if self.src_lines >= 2 && !self.no_blank {
                self.out.push('\n');
            }
        }
        if self.brk || self.src_lines > 0 {
            self.line_start = true;
        }
        self.brk = false;
        self.src_lines = 0;
        self.no_blank = false;
        if self.line_start {
            for _ in 0..self.depth.min(MOST_INDENTS) {
                self.out.push_str(INDENT);
            }
            self.line_start = false;
        }
        self.out.push_str(t);
    }
}
