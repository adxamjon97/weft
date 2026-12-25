use std::fmt;

/// Byte range in a source file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Span {
    pub start: u32,
    pub end: u32,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Span { start: start as u32, end: end as u32 }
    }
    pub fn to(self, other: Span) -> Span {
        Span { start: self.start.min(other.start), end: self.end.max(other.end) }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub message: String,
    pub span: Span,
}

impl Diagnostic {
    pub fn new(message: impl Into<String>, span: Span) -> Self {
        Diagnostic { message: message.into(), span }
    }
}

/// A named source text; turns spans into line/column and renders diagnostics.
pub struct SourceFile<'a> {
    pub name: &'a str,
    pub text: &'a str,
}

impl<'a> SourceFile<'a> {
    pub fn new(name: &'a str, text: &'a str) -> Self {
        SourceFile { name, text }
    }

    /// 1-based line and column (column counted in characters).
    pub fn line_col(&self, offset: u32) -> (usize, usize) {
        let offset = (offset as usize).min(self.text.len());
        let before = &self.text[..offset];
        let line = before.matches('\n').count() + 1;
        let line_start = before.rfind('\n').map_or(0, |i| i + 1);
        let col = self.text[line_start..offset].chars().count() + 1;
        (line, col)
    }

    pub fn render(&self, d: &Diagnostic) -> String {
        Rendered { file: self, diag: d }.to_string()
    }
}

struct Rendered<'a, 'b> {
    file: &'a SourceFile<'b>,
    diag: &'a Diagnostic,
}

impl fmt::Display for Rendered<'_, '_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (line, col) = self.file.line_col(self.diag.span.start);
        let lang = crate::lang::detect(self.file.text);
        writeln!(f, "error: {}", crate::lang::localize(&self.diag.message, lang))?;
        writeln!(f, "  --> {}:{}:{}", self.file.name, line, col)?;
        let src_line = self.file.text.lines().nth(line - 1).unwrap_or("");
        let gutter = line.to_string();
        let pad = " ".repeat(gutter.len());
        writeln!(f, "{pad} |")?;
        writeln!(f, "{gutter} | {src_line}")?;
        let (end_line, end_col) = self.file.line_col(self.diag.span.end);
        let width = if end_line == line { end_col.saturating_sub(col).max(1) } else { 1 };
        write!(f, "{pad} | {}{}", " ".repeat(col - 1), "^".repeat(width))
    }
}
