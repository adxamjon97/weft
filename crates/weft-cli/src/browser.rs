//! `weft build --browser`: a native program (window, Rust and all) as a page. Cargo builds it for
//! WebAssembly, and beside it stands the page that shows it (`browser.html`, `browser.js`).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const TARGET: &str = "wasm32-unknown-unknown";

/// Build the program in `project` (a folder with `Cargo.toml`) into the folder `out`; its size.
pub fn build(project: &Path, out: &Path) -> Result<u64, String> {
    if !project.join("Cargo.toml").exists() {
        return Err(format!("no Cargo.toml in {}", project.display()));
    }
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let mut flags = std::env::var("RUSTFLAGS").unwrap_or_default();
    // Every browser of the last years has it, and drawing is several times faster.
    flags.push_str(" -Ctarget-feature=+simd128");
    let built = Command::new(cargo)
        .args(["build", "--release", "--target", TARGET, "--message-format=json-render-diagnostics"])
        .current_dir(project)
        .env("RUSTFLAGS", flags.trim_start())
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| format!("cannot run cargo: {e}\n  install Rust (https://rustup.rs) or set CARGO"))?;
    if !built.status.success() {
        return Err(format!("the build failed; if {TARGET} is missing: rustup target add {TARGET}"));
    }
    let program = program(&String::from_utf8_lossy(&built.stdout)).ok_or("the project has no program (src/main.rs)")?;
    let page = page(program.file_stem().map(|s| s.to_string_lossy()).as_deref().unwrap_or("Weft"));
    let write = || {
        std::fs::create_dir_all(out)?;
        std::fs::copy(&program, out.join("app.wasm"))?;
        std::fs::File::create(out.join("index.html"))?.write_all(page.as_bytes())?;
        Ok(std::fs::metadata(&program)?.len())
    };
    write().map_err(|e: std::io::Error| format!("cannot write {}: {e}", out.display()))
}

fn page(title: &str) -> String {
    include_str!("browser.html").replace("{title}", title).replace("{script}", include_str!("browser.js").trim_end())
}

/// The program among the messages of cargo.
fn program(messages: &str) -> Option<PathBuf> {
    messages.lines().filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok()).find_map(|m| {
        let is_program = m["target"]["kind"].as_array()?.iter().any(|k| k == "bin");
        let files = m["filenames"].as_array().filter(|_| is_program)?;
        files.iter().filter_map(|f| f.as_str()).find(|f| f.ends_with(".wasm")).map(PathBuf::from)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_program_is_found_among_the_messages() {
        let messages = r#"{"reason":"compiler-artifact","target":{"kind":["lib"]},"filenames":["/t/libx.rlib"]}
not json
{"reason":"compiler-artifact","target":{"kind":["bin"]},"filenames":["/t/app.wasm"]}
{"reason":"build-finished","success":true}"#;
        assert_eq!(program(messages), Some(PathBuf::from("/t/app.wasm")));
        assert_eq!(program(""), None);
    }

    #[test]
    fn the_page_is_filled_in() {
        let p = page("notes");
        assert!(p.contains("<title>notes</title>") && p.contains("app.wasm") && !p.contains("{script}"));
    }
}
