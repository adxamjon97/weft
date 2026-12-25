//! `weft fmt` must never change what a program means.
use std::path::{Path, PathBuf};

use weft_compiler::compile_source;
fn format(src: &str) -> String {
    weft_syntax::fmt::format_lang(src, None).unwrap()
}

/// The program without source places, which move when the text is reformatted.
fn no_spans(mut p: weft_compiler::ir::Program) -> weft_compiler::ir::Program {
    for n in &mut p.nodes {
        n.span = Default::default();
    }
    p
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            files(&p, out);
        } else if p.extension().is_some_and(|x| x == "weft") && !p.to_string_lossy().ends_with(".test.weft") {
            out.push(p);
        }
    }
}

#[test]
fn examples_mean_the_same_after_fmt() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut all = Vec::new();
    files(&root, &mut all);
    assert!(all.len() >= 5);
    for f in all {
        let src = std::fs::read_to_string(&f).unwrap();
        let out = format(&src);
        assert_eq!(format(&out), out, "fmt is not idempotent on {}", f.display());
        let a = weft_syntax::parse(&src).unwrap();
        let b = weft_syntax::parse(&out).unwrap_or_else(|e| panic!("{}: {e:?}\n{out}", f.display()));
        assert_eq!(a.components.len(), b.components.len());
        if a.root.is_some() {
            let dir = f.parent().unwrap();
            let pa = no_spans(compile_source("a", &src, Some(dir)).unwrap().program);
            let pb = no_spans(compile_source("b", &out, Some(dir)).unwrap().program);
            assert!(pa == pb, "{} compiles differently after fmt", f.display());
        }
    }
}
