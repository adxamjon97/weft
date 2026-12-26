//! `weft licenses`: the license texts that have to go with a finished program.
//!
//! Nearly every license lets you do anything as long as its text is handed on. This collects the
//! texts of all crates linked into a program, and of the fonts inside Weft, in one file.

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

/// What was found for one program.
pub struct Notices {
    pub text: String,
    pub crates: usize,
    /// Crates that have to be looked at by hand: `name version (license)`.
    pub missing: Vec<String>,
}

/// Collect for the Cargo project in `dir`, built for `target` (none: this computer).
pub fn collect(dir: &Path, target: Option<&str>) -> Result<Notices, String> {
    if !dir.join("Cargo.toml").exists() {
        return Err(format!("no Cargo.toml in {}", dir.display()));
    }
    // What is linked: ordinary dependencies, and not macros, which only run during the build.
    let mut tree = vec!["tree", "--edges", "normal,no-proc-macro", "--prefix", "none", "--format", "{p}"];
    tree.extend(target.iter().flat_map(|t| ["--target", t]));
    let tree = cargo(dir, &tree)?;
    // `name v1.2.3`, and then perhaps where it is from.
    let linked = tree.lines().filter_map(|l| l.split_once(" v").map(|(n, v)| (n, v.split(' ').next().unwrap_or(v))));
    let meta = cargo(dir, &["metadata", "--format-version", "1"])?;
    notices(&linked.collect(), &serde_json::from_str(&meta).map_err(|e| e.to_string())?)
}

fn cargo(dir: &Path, args: &[&str]) -> Result<String, String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let out = Command::new(cargo).args(args).current_dir(dir).output();
    let out = out.map_err(|e| format!("cannot run cargo: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v[key].as_array().map(Vec::as_slice).unwrap_or(&[])
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("")
}

/// `linked`: name and version of every crate in the program.
fn notices(linked: &BTreeSet<(&str, &str)>, meta: &Value) -> Result<Notices, String> {
    let packages = list(meta, "packages").iter();
    let mut linked: Vec<&Value> =
        packages.filter(|p| linked.contains(&(text(p, "name"), text(p, "version")))).collect();
    linked.sort_by_key(|p| (text(p, "name"), text(p, "version")));

    // The same text once, with everything it is for.
    let mut by_text: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let (mut crates, mut missing) = (0, Vec::new());
    for p in linked {
        let dir = Path::new(text(p, "manifest_path")).parent().unwrap_or(Path::new("."));
        if text(p, "name") == "weft-ui-runtime" {
            let fonts = [("Inter", "Inter-OFL.txt"), ("JetBrains Mono", "JetBrainsMono-OFL.txt")];
            for (font, file) in fonts {
                let ofl = read(&dir.join("fonts").join(file)).ok_or(format!("no {file} in weft-ui-runtime"))?;
                by_text.entry(ofl).or_default().push(format!("{font} (font)"));
            }
        }
        // Local crates are the program itself, and Weft, which asks for nothing.
        if p["source"].is_null() || is_weft(p) {
            continue;
        }
        crates += 1;
        let name = format!("{} {}", text(p, "name"), text(p, "version"));
        let mut texts: Vec<String> = files(dir, text(p, "license")).iter().filter_map(|f| read(f)).collect();
        if texts.is_empty() {
            texts.extend(standard(p));
        }
        // These ask for nothing in a finished program.
        let free = ["BSL-1.0", "Zlib", "0BSD", "Unlicense", "CC0-1.0"].iter().any(|l| allows(p, l));
        if texts.is_empty() && !free {
            missing.push(format!("{name} ({})", p["license"].as_str().unwrap_or("no license named")));
        }
        for t in texts {
            by_text.entry(t).or_default().push(name.clone());
        }
    }

    let mut groups: Vec<(Vec<String>, String)> = by_text.into_iter().map(|(t, names)| (names, t)).collect();
    groups.sort();
    let mut out = String::from("This program contains the following software and fonts.\n");
    for (names, t) in groups {
        out += &format!("\n{}\n{}\n\n{t}\n", "=".repeat(80), names.join(", "));
    }
    Ok(Notices { text: out, crates, missing })
}

fn is_weft(p: &Value) -> bool {
    let name = text(p, "name");
    name == "weft-ui" || name.starts_with("weft-ui-")
}

fn read(p: &Path) -> Option<String> {
    let t = String::from_utf8_lossy(&std::fs::read(p).ok()?).replace("\r\n", "\n");
    Some(t.trim_matches(['\n', '\u{feff}']).trim_end().to_string()).filter(|t| !t.is_empty())
}

/// The license files of a crate. Where MIT is one of several to choose from, it is chosen: it is
/// the shortest, and asks for nothing but its text.
fn files(dir: &Path, license: &str) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let upper = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().to_uppercase();
    let mut all: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
    all.retain(|p| ["LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE"].iter().any(|s| upper(p).starts_with(s)));
    all.sort();
    let choice = !license.contains("AND") && (license.contains(" OR ") || license.contains('/'));
    if choice
        && license.contains("MIT")
        && let Some(mit) = all.iter().find(|p| upper(p).contains("MIT"))
    {
        return vec![mit.clone()];
    }
    all
}

/// Can the crate be used under `license` alone?
fn allows(p: &Value, license: &str) -> bool {
    let all = text(p, "license");
    !all.contains("AND") && all.split([' ', '/', '(', ')']).any(|w| w == license)
}

/// The usual text for a crate that names its license but does not include it.
fn standard(p: &Value) -> Option<String> {
    if allows(p, "MIT") {
        let authors: Vec<&str> = list(p, "authors").iter().filter_map(Value::as_str).collect();
        let who = if authors.is_empty() { format!("the {} authors", text(p, "name")) } else { authors.join(", ") };
        return Some(include_str!(concat!(env!("WEFT_LICENSES"), "/LICENSE-MIT")).trim_end().lines().fold(
            String::new(),
            |mut s, l| {
                if !s.is_empty() {
                    s.push('\n');
                }
                s += &if l.starts_with("Copyright") { format!("Copyright (c) {who}") } else { l.to_string() };
                s
            },
        ));
    }
    allows(p, "Apache-2.0")
        .then(|| include_str!(concat!(env!("WEFT_LICENSES"), "/LICENSE-APACHE")).trim_end().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn collects_the_texts() {
        let dir = std::env::temp_dir().join(format!("weft-licenses-{}", std::process::id()));
        for (f, t) in
            [("a/LICENSE-MIT", "mit of a\r\n"), ("a/LICENSE-APACHE", "apache of a"), ("d/COPYING", "mit of a")]
        {
            let f = dir.join(f);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, t).unwrap();
        }
        let package = |name: &str, license: &str| {
            json!({ "name": name, "version": "1.0.0", "license": license, "authors": ["Ann"],
                "source": if name == "app" { Value::Null } else { "registry".into() },
                "manifest_path": dir.join(name).join("Cargo.toml") })
        };
        let meta = json!({ "packages": [package("app", ""), package("a", "MIT OR Apache-2.0"), package("b", "MIT"),
            package("c", "Odd-1.0"), package("d", "ISC"), package("e", "Zlib"), package("not-linked", "MIT")] });
        let linked = ["app", "a", "b", "c", "d", "e"].map(|n| (n, "1.0.0")).into();
        let n = notices(&linked, &meta).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!((n.crates, n.missing), (5, vec!["c 1.0.0 (Odd-1.0)".to_string()]));
        assert!(n.text.contains("a 1.0.0, d 1.0.0\n\nmit of a\n"), "one text once: {}", n.text);
        assert!(n.text.contains("b 1.0.0\n\n") && n.text.contains("Copyright (c) Ann\n"), "{}", n.text);
        assert!(!n.text.contains("apache of a") && !n.text.contains("not-linked"));
    }
}
