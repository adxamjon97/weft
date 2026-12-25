//! Weft compiler: AST -> checked, typed IR (`ir::Program`).

mod check;
pub mod ir;
mod project;

pub use check::{compile, set_target, suggest_pub as suggest};
pub use project::{Compiled, Error, check, compile_component, compile_file, compile_source};
pub use weft_syntax::{Diagnostic, SourceFile, Span};

/// Parse and compile a source text in one step.
pub fn compile_str(src: &str) -> Result<ir::Program, Diagnostic> {
    let doc = weft_syntax::parse(src)?;
    compile(&doc)
}
