//! Embeds the component kit (`kit/<name>/<name>.weft`) so `weft add` works anywhere, and says where
//! the guide and the license texts are.
use std::fmt::Write;
use std::path::Path;

fn main() {
    // A published package holds copies. In the repository `kit` and `guide` here are links, which a
    // Windows checkout may not have, so the originals are read.
    let own = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo = own.join("../..");
    let (kit, guide, licenses) = if repo.join("crates/weft-cli").exists() {
        (repo.join("kit"), repo.join("docs/guide/en"), repo)
    } else {
        (own.join("kit"), own.join("guide"), own.to_path_buf())
    };
    println!("cargo:rustc-env=WEFT_KIT={}", kit.display());
    println!("cargo:rustc-env=WEFT_GUIDE={}", guide.display());
    println!("cargo:rustc-env=WEFT_LICENSES={}", licenses.display());
    println!("cargo:rerun-if-changed={}", kit.display());
    let mut names: Vec<String> = std::fs::read_dir(&kit)
        .unwrap_or_else(|e| panic!("no Weft Kit in {}: {e}", kit.display()))
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    let mut out = String::from("pub const KIT: &[(&str, &str)] = &[\n");
    for n in names {
        let f = kit.join(&n).join(format!("{n}.weft"));
        if f.is_file() {
            println!("cargo:rerun-if-changed={}", f.display());
            let _ = writeln!(out, "    ({n:?}, include_str!({:?})),", f.canonicalize().unwrap());
        }
    }
    out += "];\n";
    std::fs::write(Path::new(&std::env::var("OUT_DIR").unwrap()).join("kit.rs"), out).unwrap();
}
