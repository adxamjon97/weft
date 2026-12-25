//! Weft language front end: source text -> tokens -> AST, with located diagnostics.

pub mod ast;
pub mod diag;
pub mod fmt;
pub mod lang;
pub mod lexer;
pub mod parser;

pub use diag::{Diagnostic, SourceFile, Span};
pub use parser::{parse, parse_range};
