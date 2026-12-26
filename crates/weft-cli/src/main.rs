//! `weft` — tool for `.weft` files.
//!
//!   weft check <file.weft>                  check for errors
//!   weft run <file.weft>                    open a window; reloads on every save, keeps state
//!   ... --component Card                    (run/render/check) show one component on its own
//!   ... --theme material                    (run/render) another theme
//!   weft render <file.weft> -o out.png      render to an image (no window needed)
//!   weft build --native <file.weft>        compile to a small, stripped native binary
//!            [--no-svg] [--features a,b] [-o bin]
//!   weft gen <file.weft> [Name]             print the generated Rust code
//!   weft fmt <file.weft|folder> [--check] [--lang en|ru|uz]   2-space style; --lang rewrites the code in English, Russian or Uzbek
//!   weft add [name...] [--force]            copy Weft Kit components into ./components/
//!   weft test [path] [--update] [name]      run *.test.weft UI tests headless
//!   weft mcp                                MCP server for AI assistants (stdin/stdout)
//!   weft docs [out]                         build the documentation site (in the repo root)
//!            [--scale 2] [--size 800x600]

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::SystemTime;

mod browser;
mod docs;
mod i18n;
mod kit;
mod licenses;
mod mcp;
mod platforms;
mod serve;
mod test;
mod web_live;

use weft_runtime::{Node, NodeRc, Ui, schema};

fn help() {
    eprintln!(
        "usage:\n  weft check <file.weft>\n  weft run <file.weft>\n  weft render <file.weft> -o <out.png> [--scale N] [--size WxH] [--time ms]\n  weft build --native <file.weft> [-o bin] [--no-svg] [--features a,b] [--no-build] [--debug]   (native binary; --debug = fast preview build)\n  weft build --web <file.weft> [-o out.html] [--size WxH]\n  weft build --web --live <file.weft>   (interactive: handlers, bindings run in the browser)\n  weft build --browser <file.weft|project folder> [-o folder]   (the program with its Rust as a page, WebAssembly)\n  weft build --target <name> <file.weft> [--no-build]   (desktop/linux/windows/macos/ios/android/web/lib/all)\n  weft serve <file.weft> [--port N]   (dev server: live web build, reloads on save)\n  weft targets   (list every build target)\n  weft cross-init <file.weft>   (Dockerfile + script for cross builds)\n  weft fmt <file.weft|folder> [--check] [--lang en|ru|uz]\n  weft gen <file.weft> [Name]\n  weft schema   (JSON for editors)\n  weft add [name...] [--force] [--lang en|ru|uz]   (Weft Kit components; no name: the list)\n  weft test [path] [--update] [name]   (*.test.weft)\n  weft mcp      (MCP server for AI assistants)\n  weft new <name>   (scaffold a starter app)\n  weft licenses [folder] [--target triple] [-o LICENSES.txt]   (license texts to ship with a program)\n  weft docs [out]   (documentation site, default ./site)\n\n  --component Name   with run/render/check: only that component (preview)\n  --theme name       with run/render: weft, material, fluent, cupertino (+ -dark)"
    );
}

/// The help for a command that makes no sense.
fn usage() -> ExitCode {
    help();
    ExitCode::from(2)
}

/// What is wrong with the command, in one line: the whole help would hide it.
fn misused(what: &str) -> ExitCode {
    eprintln!("error: {what}; `weft --help` lists the commands");
    ExitCode::from(2)
}

/// `.weft` files under `p` (or `p` itself).
fn weft_files(p: &Path, out: &mut Vec<PathBuf>) {
    if p.is_dir() {
        let Ok(rd) = std::fs::read_dir(p) else { return };
        let mut v: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        v.sort();
        for e in v {
            if e.is_dir() && !e.file_name().is_some_and(|n| n == "target" || n.to_string_lossy().starts_with('.')) {
                weft_files(&e, out);
            } else if e.extension().is_some_and(|x| x == "weft") {
                out.push(e);
            }
        }
    } else {
        out.push(p.to_path_buf());
    }
}

/// Format, written in `lang`, or in the file's own language (a mixed file becomes Russian
/// when any Weft word in it is Russian).
pub(crate) fn format_in(src: &str, lang: Option<weft_syntax::lang::Lang>) -> Result<String, String> {
    weft_syntax::fmt::format_lang(src, lang).map_err(|d| d.message)
}

/// `weft fmt` recommends at most this many characters per line (a soft warning).
const MAX_LINE: usize = 120;

fn fmt(target: &Path, check: bool, lang: Option<weft_syntax::lang::Lang>) -> ExitCode {
    let mut files = Vec::new();
    weft_files(target, &mut files);
    let mut changed = 0;
    for f in &files {
        let Ok(src) = std::fs::read_to_string(f) else {
            eprintln!("error: cannot read {}", f.display());
            return ExitCode::FAILURE;
        };
        let out = if f.to_string_lossy().ends_with(".test.weft") {
            weft_syntax::fmt::format(&src)
        } else {
            match format_in(&src, lang) {
                Ok(o) => o,
                Err(e) => {
                    eprintln!("error: {}: {e}", f.display());
                    return ExitCode::FAILURE;
                }
            }
        };
        // Soft line-length lint: a warning, never a failure (does not affect --check).
        for (n, line) in out.lines().enumerate() {
            let len = line.chars().count();
            if len > MAX_LINE {
                eprintln!("warning: {}:{}: line is {len} chars, over {MAX_LINE}", f.display(), n + 1);
            }
        }
        if out == src {
            continue;
        }
        changed += 1;
        if check {
            println!("needs formatting: {}", f.display());
        } else if let Err(e) = std::fs::write(f, out) {
            eprintln!("error: cannot write {}: {e}", f.display());
            return ExitCode::FAILURE;
        } else {
            println!("formatted: {}", f.display());
        }
    }
    if check && changed > 0 {
        return ExitCode::FAILURE;
    }
    if changed == 0 {
        println!("ok: {} file(s) already formatted", files.len());
    }
    ExitCode::SUCCESS
}

/// `--component Name`: show only that component of the project (preview).
static COMPONENT: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
/// `--theme material`: show the window in another theme.
static THEME: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();

fn read_stdin() -> String {
    let mut s = String::new();
    let _ = std::io::Read::read_to_string(&mut std::io::stdin(), &mut s);
    s
}

/// A JSON string literal.
fn js(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// Elements, their properties and signals, and built-in functions (for editor completion).
fn schema_json() -> String {
    let props = |ps: &mut dyn Iterator<Item = &schema::Prop>| {
        ps.map(|p| {
            let ty = match p.ty {
                schema::Ty::Enum(vs) => vs.join("|"),
                t => t.name().to_string(),
            };
            format!("{{\"name\":{},\"type\":{}}}", js(p.name), js(&ty))
        })
        .collect::<Vec<_>>()
        .join(",")
    };
    let els = schema::ELEMENTS
        .iter()
        .map(|e| {
            let sig = e.signals.iter().map(|s| js(s.name)).collect::<Vec<_>>().join(",");
            format!(
                "{{\"name\":{},\"props\":[{}],\"signals\":[{}],\"gpu\":{}}}",
                js(e.name),
                props(&mut e.all_props()),
                sig,
                e.gpu
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let fns = schema::FUNCTIONS.iter().map(|f| js(f.name)).collect::<Vec<_>>().join(",");
    let ru = weft_syntax::lang::WORDS
        .iter()
        .map(|(en, ru, _)| format!("{}:{}", js(en), js(ru)))
        .collect::<Vec<_>>()
        .join(",");
    let uz = weft_syntax::lang::WORDS
        .iter()
        .map(|(en, _, uz)| format!("{}:{}", js(en), js(uz)))
        .collect::<Vec<_>>()
        .join(",");
    format!("{{\"elements\":[{els}],\"functions\":[{fns}],\"russian\":{{{ru}}},\"uzbek\":{{{uz}}}}}")
}

fn compile(path: &Path) -> Result<weft_compiler::Compiled, String> {
    let compiled = match COMPONENT.get().cloned().flatten() {
        Some(name) => weft_compiler::compile_component(path, &name),
        None => weft_compiler::compile_file(path),
    }?;
    // Surface `// TODO:` comments as build-time warnings (never a failure).
    for (file, line, text) in compiled.sources.todo_comments() {
        if text.is_empty() {
            eprintln!("warning: {file}:{line}: TODO");
        } else {
            eprintln!("warning: {file}:{line}: TODO: {text}");
        }
    }
    Ok(compiled)
}

/// Scaffold a starter Weft app in a new directory.
fn scaffold(name: &str) -> Result<(), String> {
    let root = Path::new(name);
    if root.exists() {
        return Err(format!("`{name}` already exists"));
    }
    // `weft new apps/hello`: the last part is the name.
    let name = &*root.file_name().ok_or(format!("`{name}` is not a name"))?.to_string_lossy();
    let crate_name = platforms::crate_name(name);
    let files: [(&str, String); 5] = [
        (
            "Cargo.toml",
            format!(
                "[package]\nname = \"{crate_name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\npublish = false\n\n[dependencies]\n{dep}\n\n{RELEASE_PROFILE}",
                dep = platforms::weft_dep("")
            ),
        ),
        (
            "src/main.rs",
            "// Windows: no console beside the window of a release build.\n#![cfg_attr(not(debug_assertions), windows_subsystem = \"windows\")]\n\n// The UI is written in ui/app.weft and compiled to Rust at build time.\nweft::include_weft!(\"ui/app.weft\");\n\nfn main() {\n    App::new().run();\n}\n".to_string(),
        ),
        (
            "ui/app.weft",
            "Window {\n  title: \"{name}\"\n  width: 320\n  height: 200\n  align: center\n\n  property int count: 0\n\n  Column {\n    align: center\n    spacing: 12\n\n    Text {\n      text: \"Count: {count}\"\n      font.size: 20\n    }\n    Row {\n      spacing: 8\n      Button {\n        text: \"-\"\n        onClicked: count -= 1\n      }\n      Button {\n        text: \"+\"\n        primary: true\n        onClicked: count += 1\n      }\n    }\n  }\n}\n"
                .replace("{name}", name),
        ),
        ("\u{2e}gitignore", "/target\n.weft-build/\n".to_string()),
        (
            "README.md",
            format!(
                "# {name}\n\nA Weft app: the window is written in `ui/app.weft`, the program starts in `src/main.rs`.\n\n- `weft run ui/app.weft` - live preview: change the file, save, and the window follows\n- `cargo run` - build and run the program\n- `cargo build --release` - the program to hand out, in `target/release`\n- `weft build --web --live ui/app.weft -o app.html` - the window as a web page\n- `weft add` - ready components, copied into `ui/components`\n"
            ),
        ),
    ];
    for (rel, contents) in &files {
        let path = root.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
        std::fs::write(&path, contents).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    }
    Ok(())
}

/// The program around a single `.weft` file. On Windows a release build has no console window.
pub(crate) fn main_rs(ui: &str) -> String {
    format!(
        "#![cfg_attr(not(debug_assertions), windows_subsystem = \"windows\")]
weft::include_weft!({ui:?} as App);
fn main() {{ App::new().run(); }}
"
    )
}

/// The release profile of generated projects, the same as this workspace's own: small, except for
/// the crates that lay out and draw each frame.
pub(crate) const RELEASE_PROFILE: &str = r#"[profile.release]
opt-level = "z"
lto = true
codegen-units = 1
panic = "abort"
strip = true

# What runs on every frame: speed over size.
[profile.release.package.weft-ui-runtime]
opt-level = 3
[profile.release.package.tiny-skia]
opt-level = 3
[profile.release.package.tiny-skia-path]
opt-level = 3
"#;

/// Whether a nightly toolchain with the `rustc-codegen-cranelift` component is installed, so a
/// `--debug` build can use the Cranelift backend for a faster cold compile.
fn cranelift_available() -> bool {
    std::process::Command::new("rustup")
        .args(["component", "list", "--toolchain", "nightly", "--installed"])
        .output()
        .map(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).contains("rustc-codegen-cranelift"))
        .unwrap_or(false)
}

/// Compile a `.weft` file to a small, stripped native binary via `cargo build --release`.
///
/// Wraps the file in a throwaway crate (under `.weft-build/<stem>/` next to the
/// output) whose only source is a generated `main.rs` that embeds the UI with
/// `include_weft!`. The release profile is [`RELEASE_PROFILE`]. `--no-svg` drops the SVG backend (~1 MB smaller);
/// `--features a,b` overrides the feature set entirely; else `net` and `gpu` are added when the
/// program has elements that need them.
///
/// Where the `weft-ui` crate comes from: [`platforms::weft_dep`].
fn build_native(
    file: &Path,
    out: Option<PathBuf>,
    no_svg: bool,
    no_build: bool,
    features: Option<String>,
    debug: bool,
) -> ExitCode {
    // Fail early with a friendly compiler error instead of a cargo macro-panic.
    if let Err(e) = compile(file) {
        eprintln!("{e}");
        return ExitCode::FAILURE;
    }
    let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "app".into());
    let crate_name = platforms::crate_name(&stem);
    let out = out.unwrap_or_else(|| PathBuf::from(format!("{stem}{}", std::env::consts::EXE_SUFFIX)));
    // Throwaway crate lives beside the source file, under `.weft-build/`.
    let build_dir = file.parent().unwrap_or(Path::new(".")).join(".weft-build").join(&crate_name);

    let written = platforms::copy_sources(file, &build_dir).and_then(|ui| {
        let on = |list: Vec<&str>| format!(", default-features = false, features = {list:?}");
        let feat = match &features {
            Some(f) => on(f.split(',').map(str::trim).collect()),
            None if no_svg => on([&["window", "dialogs"], &ui.features[..]].concat()),
            None if ui.features.is_empty() => String::new(),
            None => format!(", features = {:?}", ui.features),
        };
        let cargo_toml = format!(
            "[package]\nname = \"{crate_name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\npublish = false\n\n[dependencies]\n{dep}\n\n{RELEASE_PROFILE}",
            dep = platforms::weft_dep(&feat)
        );
        platforms::write_file(&build_dir.join("src/main.rs"), main_rs(&ui.main))?;
        platforms::write_file(&build_dir.join("Cargo.toml"), cargo_toml)
    });
    if let Err(e) = written {
        eprintln!("{e}");
        return ExitCode::FAILURE;
    }

    if no_build {
        let hint = if debug { "cargo build" } else { "cargo build --release" };
        println!("wrote project {} ({hint} there, or `cargo run`)", build_dir.display());
        return ExitCode::SUCCESS;
    }
    // `--debug` builds with the plain debug profile (no LTO / opt-level z), which recompiles far
    // faster for a native preview; `--release` stays the default, shippable build. When `--debug`
    // and a nightly toolchain with the Cranelift backend are present, use it for an even quicker
    // cold compile (Cranelift trades runtime speed for compile speed — fine for a preview).
    let use_clif = debug && cranelift_available();
    let mode = if use_clif {
        "debug, Cranelift"
    } else if debug {
        "debug"
    } else {
        "release"
    };
    println!("building {} ({mode}, native)...", file.display());
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let mut cmd = if use_clif {
        // `rustup run nightly` works whether or not CARGO is the rustup proxy.
        let mut c = std::process::Command::new("rustup");
        c.args(["run", "nightly", "cargo", "build"]);
        let mut rf = std::env::var("RUSTFLAGS").unwrap_or_default();
        if !rf.is_empty() {
            rf.push(' ');
        }
        rf.push_str("-Zcodegen-backend=cranelift");
        c.env("RUSTFLAGS", rf);
        c
    } else {
        let mut c = std::process::Command::new(&cargo);
        c.arg("build");
        if !debug {
            c.arg("--release");
        }
        c
    };
    // The program is taken from here, whatever CARGO_TARGET_DIR says.
    let status = cmd.args(["--target-dir", "target"]).current_dir(&build_dir).status();
    match status {
        Ok(s) if s.success() => {}
        Ok(_) => return ExitCode::FAILURE,
        Err(e) => {
            eprintln!("error: cannot run cargo: {e}\n  install Rust (https://rustup.rs) or set CARGO");
            return ExitCode::FAILURE;
        }
    }
    let profile_dir = if debug { "target/debug" } else { "target/release" };
    let bin = build_dir.join(profile_dir).join(format!("{crate_name}{}", std::env::consts::EXE_SUFFIX));
    if let Err(e) = std::fs::copy(&bin, &out) {
        eprintln!("error: cannot copy {} to {}: {e}", bin.display(), out.display());
        return ExitCode::FAILURE;
    }
    let bytes = std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
    println!("wrote {} ({:.1} MB, native {mode})", out.display(), bytes as f64 / 1_048_576.0);
    ExitCode::SUCCESS
}

/// `weft build --browser <file.weft|folder> [-o folder]`.
fn build_browser(args: &[String]) -> ExitCode {
    let (from, out) = match args {
        [_, from] => (Path::new(from), "web"),
        [_, from, o, out] if o == "-o" => (Path::new(from), out.as_str()),
        _ => return usage(),
    };
    let project = if from.is_dir() {
        from.to_path_buf()
    } else {
        // The same project as for `--native`, built for the browser.
        let written = build_native(from, None, false, true, None, false);
        if written != ExitCode::SUCCESS {
            return written;
        }
        let stem = from.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        from.parent().unwrap_or(Path::new("")).join(".weft-build").join(platforms::crate_name(&stem))
    };
    println!("building {} (release, browser)...", from.display());
    match browser::build(&project, Path::new(out)) {
        Ok(size) => {
            println!("wrote {out}/index.html and app.wasm ({:.1} MB); serve the folder", size as f64 / 1_048_576.0);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn load(path: &Path) -> Result<NodeRc, String> {
    let root = compile(path).map(|c| weft_interp::instantiate(std::rc::Rc::new(c.program)))?;
    if let Some(theme) = THEME.get().cloned().flatten()
        && root.kind() == "Window"
    {
        if weft_runtime::theme::find(&theme).is_none() {
            return Err(format!(
                "error: unknown theme `{theme}` (built in: {})",
                weft_runtime::theme::BUILTIN.join(", ")
            ));
        }
        root.set("theme", theme.as_str());
    }
    Ok(root)
}

/// Names of the root's user properties (state that survives a reload) and the files to watch.
fn root_state(path: &Path) -> (Vec<String>, Vec<PathBuf>) {
    match compile(path) {
        Ok(c) => {
            let p = &c.program;
            (p.node(p.root).custom_props.iter().map(|c| c.name.clone()).collect(), c.deps)
        }
        Err(_) => (Vec::new(), Vec::new()),
    }
}

fn error_screen(msg: &str, w: f32, h: f32) -> NodeRc {
    let win = Node::new(schema::element("Window").unwrap(), "Window");
    win.set("title", "weft: error");
    win.set("width", w as f64);
    win.set("height", h as f64);
    win.set("padding", 16.0);
    win.set("background", weft_runtime::Value::Color(0x2b1111ff));
    let t = Node::new(schema::element("Text").unwrap(), "Text");
    t.set("text", msg);
    t.set("color", weft_runtime::Value::Color(0xffb4b4ff));
    t.set("wrap", true);
    win.add_child(t);
    win
}

fn mtime(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

/// Modification times of the entry file, its imports, shader files and the `components/` folder.
fn stamps(entry: &Path, deps: &[PathBuf]) -> Vec<Option<SystemTime>> {
    let mut v: Vec<Option<SystemTime>> =
        std::iter::once(entry).chain(deps.iter().map(|p| p.as_path())).map(mtime).collect();
    if let Some(dir) = entry.parent() {
        components_stamps(&dir.join("components"), &mut v);
    }
    v
}

/// New or removed files under `components/` also trigger a reload.
fn components_stamps(dir: &Path, out: &mut Vec<Option<SystemTime>>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut paths: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        out.push(mtime(&p));
        if p.is_dir() {
            components_stamps(&p, out);
        }
    }
}

fn run(path: PathBuf) -> ExitCode {
    let root = match load(&path) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{e}");
            error_screen(&e, 720.0, 400.0)
        }
    };
    let ui = Ui::new(root);
    let mut good: Option<NodeRc> = Some(ui.root.clone());
    let (mut state_names, mut deps) = root_state(&path);
    let mut last = stamps(&path, &deps);
    eprintln!("weft: watching {} and {} more file(s) (save to reload)", path.display(), deps.len().saturating_sub(1));
    let tick = Box::new(move |ui: &mut Ui| {
        let now = stamps(&path, &deps);
        if now == last {
            return false;
        }
        let started = std::time::Instant::now();
        match load(&path) {
            Ok(new) => {
                if let Some(old) = &good {
                    weft_interp::carry_state(old, &new, &state_names);
                }
                (state_names, deps) = root_state(&path);
                good = Some(new.clone());
                ui.replace_root(new);
                eprintln!("weft: reloaded in {} ms", started.elapsed().as_millis());
            }
            Err(e) => {
                eprintln!("{e}");
                ui.replace_root(error_screen(&e, ui.width, ui.height));
            }
        }
        last = stamps(&path, &deps);
        true
    });
    #[cfg(feature = "window")]
    weft_runtime::window::run_with(ui, Some(tick));
    #[cfg(not(feature = "window"))]
    {
        let _ = (ui, tick);
        eprintln!("error: this weft is built without windows (container/CI build); use `weft render` or `weft test`");
        return ExitCode::FAILURE;
    }
    #[allow(unreachable_code)]
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut component = None;
    if let Some(i) = args.iter().position(|a| a == "--component") {
        if i + 1 >= args.len() {
            return usage();
        }
        component = Some(args.remove(i + 1));
        args.remove(i);
    }
    let _ = COMPONENT.set(component.clone());
    let mut theme = None;
    if let Some(i) = args.iter().position(|a| a == "--theme") {
        if i + 1 >= args.len() {
            return usage();
        }
        theme = Some(args.remove(i + 1));
        args.remove(i);
    }
    let _ = THEME.set(theme);
    let mut lang = None;
    if let Some(i) = args.iter().position(|a| a == "--lang") {
        let Some(l) = args.get(i + 1).and_then(|l| weft_syntax::lang::Lang::parse(l)) else {
            eprintln!("error: `--lang` takes `en`, `ru` or `uz`");
            return ExitCode::FAILURE;
        };
        lang = Some(l);
        args.drain(i..i + 2);
    }
    // `weft docs --help` shows the help, not a folder named `--help`
    if args.len() > 1 && args[1..].iter().any(|a| a == "--help" || a == "-h") {
        help();
        return ExitCode::SUCCESS;
    }
    let flag = |args: &mut Vec<String>, f: &str| {
        let at = args.iter().position(|a| a == f);
        at.map(|i| args.remove(i)).is_some()
    };
    // `--name value`: removes both and returns the value.
    let flag_value = |args: &mut Vec<String>, f: &str| -> Option<String> {
        let at = args.iter().position(|a| a == f)?;
        if at + 1 < args.len() {
            let v = args.remove(at + 1);
            args.remove(at);
            Some(v)
        } else {
            args.remove(at);
            None
        }
    };
    let json = flag(&mut args, "--json");
    let stdin = flag(&mut args, "--stdin");
    let check_only = flag(&mut args, "--check");
    if args.first().is_some_and(|c| c == "schema") {
        println!("{}", schema_json());
        return ExitCode::SUCCESS;
    }
    if args.first().is_some_and(|c| c == "--help" || c == "-h" || c == "help") {
        help();
        return ExitCode::SUCCESS;
    }
    if args.first().is_some_and(|c| c == "--version" || c == "-V") {
        println!("weft {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if args.first().is_some_and(|c| c == "add") {
        // `weft add card media-card [--force]`: copy Kit components into ./components/
        let force = flag(&mut args, "--force");
        if args.len() == 1 {
            kit::print_list();
            return ExitCode::SUCCESS;
        }
        // `components/` belongs next to the program: in a project of `weft new` that is `ui/`.
        let ui = Path::new("ui/app.weft").exists() && !Path::new("components").exists();
        let dir = Path::new(if ui { "ui" } else { "." });
        for name in &args[1..] {
            match kit::add(name, dir, force, lang) {
                Ok(f) => println!("added {}", f.display()),
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::FAILURE;
                }
            }
        }
        return ExitCode::SUCCESS;
    }
    if args.first().is_some_and(|c| c == "test") {
        // `weft test [path] [--update] [filter]`
        let update = flag(&mut args, "--update");
        let target = PathBuf::from(args.get(1).cloned().unwrap_or_else(|| ".".into()));
        let filter = args.get(2).cloned();
        return if test::main(&target, update, filter.as_deref()) { ExitCode::SUCCESS } else { ExitCode::FAILURE };
    }
    if args.first().is_some_and(|c| c == "mcp") {
        // `weft mcp`: Model Context Protocol server on stdin/stdout for AI assistants.
        mcp::serve();
        return ExitCode::SUCCESS;
    }
    if args.first().is_some_and(|c| c == "targets") {
        // `weft targets`: list every build target and what it needs.
        return platforms::list();
    }
    if args.first().is_some_and(|c| c == "cross-init") {
        // `weft cross-init <file>`: write a Dockerfile + script for reproducible cross builds.
        let Some(file) = args.get(1).map(PathBuf::from) else { return usage() };
        return platforms::cross_init(&file);
    }
    if args.first().is_some_and(|c| c == "serve") {
        // `weft serve <file> [--port N]`: dev server for the web build with live reload on save.
        weft_compiler::set_target("web");
        let port = serve::parse_port(&args);
        let Some(file) = args.get(1).filter(|a| !a.starts_with("--")).map(PathBuf::from) else { return usage() };
        let build = |f: &std::path::Path| -> Result<String, String> {
            let root = load(f).map_err(|e| e.to_string())?;
            let w = root.len("width").unwrap_or(640.0);
            let h = root.len("height").unwrap_or(480.0);
            let c = compile(f).map_err(|e| e.to_string())?;
            web_live::generate(&c.program, w, h).map_err(|e| e.to_string())
        };
        return serve::serve(&file, port, &build);
    }
    if args.first().is_some_and(|c| c == "new") {
        // `weft new <name>`: scaffold a starter Weft app (Cargo project + ui/app.weft).
        let Some(name) = args.get(1) else {
            eprintln!("usage: weft new <name>");
            return ExitCode::FAILURE;
        };
        return match scaffold(name) {
            Ok(()) => {
                println!(
                    "created {name}/\n\nnext:\n  cd {name}\n  weft run ui/app.weft     # live preview: change the file and save\n  cargo run                # build and run the program"
                );
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        };
    }
    if args.first().is_some_and(|c| c == "licenses") {
        // `weft licenses [folder] [--target triple] [-o file]`: license texts to hand on with a program.
        let out = flag_value(&mut args, "-o").unwrap_or_else(|| "LICENSES.txt".into());
        let target = flag_value(&mut args, "--target");
        let dir = args.get(1).cloned().unwrap_or_else(|| ".".into());
        let written = licenses::collect(Path::new(&dir), target.as_deref())
            .and_then(|n| std::fs::write(&out, &n.text).map(|_| n).map_err(|e| format!("cannot write {out}: {e}")));
        return match written {
            Ok(n) => {
                println!("wrote {out} ({} libraries and the fonts)", n.crates);
                for m in &n.missing {
                    eprintln!("warning: no license text found for {m}; add it by hand");
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        };
    }
    if args.first().is_some_and(|c| c == "docs") {
        // `weft docs [out]`, run in the Weft repository: builds the documentation site.
        let out = PathBuf::from(args.get(1).cloned().unwrap_or_else(|| "site".into()));
        return match docs::build(Path::new("."), &out) {
            Ok(n) => {
                println!("wrote {} ({n} pages); open {}/index.html", out.display(), out.display());
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        };
    }
    if args.first().is_some_and(|c| c == "build") {
        // `weft build --web <file.weft> [-o out.html] [--size WxH]\n  weft build --web --live <file.weft>   (interactive: handlers, bindings run in the browser)`
        // First step of the web target: a self-contained static HTML page.
        let web = flag(&mut args, "--web");
        let mut live = flag(&mut args, "--live");
        if flag(&mut args, "--browser") {
            return build_browser(&args);
        }
        let native = flag(&mut args, "--native");
        let no_svg = flag(&mut args, "--no-svg");
        let no_build = flag(&mut args, "--no-build");
        // `--debug`: a fast native build (plain debug profile, Cranelift when available) for preview.
        let debug = flag(&mut args, "--debug");
        // `--target <name>` selects a platform (desktop/linux/windows/macos/ios/android/web/lib/all).
        let mut web = web;
        let target = flag_value(&mut args, "--target");
        if let Some(t) = target {
            if t == "web" {
                // The web backend: handled by the shared web path below.
                web = true;
                live = true;
            } else if t == "desktop" {
                let Some(file) = args.get(1).map(PathBuf::from) else { return usage() };
                return build_native(&file, None, no_svg, no_build, None, debug);
            } else if t == "all" {
                let Some(file) = args.get(1).map(PathBuf::from) else { return usage() };
                let mut code = ExitCode::SUCCESS;
                for p in platforms::PLATFORMS {
                    if matches!(p.build, platforms::Build::Host | platforms::Build::Lib) {
                        println!("\n=== {} ===", p.name);
                        if platforms::build(&file, p.name, no_build) != ExitCode::SUCCESS {
                            code = ExitCode::FAILURE;
                        }
                    }
                }
                println!("\n(cross/apple/android targets need their toolchains; run them individually.)");
                return code;
            } else {
                let Some(file) = args.get(1).map(PathBuf::from) else { return usage() };
                weft_compiler::set_target(&t);
                return platforms::build(&file, &t, no_build);
            }
        }
        // The web backend selects `platform web { }` arms.
        if web {
            weft_compiler::set_target("web");
        }
        if !web && !native {
            return misused(
                "`weft build` needs a target: `weft build --native app.weft` or `weft build --web app.weft`",
            );
        }
        if web && native {
            return misused("pass one of --native or --web, not both");
        }
        let mut out = None;
        let mut size = None;
        let mut features: Option<String> = None;
        let Some(file) = args.get(1).map(PathBuf::from) else {
            return misused("`weft build` needs a file: `weft build --native app.weft`");
        };
        let mut i = 2;
        while i < args.len() {
            match args[i].as_str() {
                "-o" => out = args.get(i + 1).cloned(),
                "--features" => features = args.get(i + 1).cloned(),
                "--size" => {
                    size = args.get(i + 1).and_then(|s| {
                        let (w, h) = s.split_once('x')?;
                        Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?))
                    })
                }
                other => return misused(&format!("`weft build` does not know `{other}`")),
            }
            i += 2;
        }
        if native {
            return build_native(&file, out.map(PathBuf::from), no_svg, no_build, features, debug);
        }
        let root = match load(&file) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::FAILURE;
            }
        };
        let (w, h) = size.unwrap_or_else(|| (root.len("width").unwrap_or(640.0), root.len("height").unwrap_or(480.0)));
        let html = if live {
            // Interactive page: compile the IR to HTML+CSS+JS the browser runs.
            match compile(&file) {
                Ok(c) => match web_live::generate(&c.program, w, h) {
                    Ok(html) => html,
                    Err(e) => {
                        eprintln!("error: {e}");
                        return ExitCode::FAILURE;
                    }
                },
                Err(e) => {
                    eprintln!("{e}");
                    return ExitCode::FAILURE;
                }
            }
        } else {
            weft_runtime::web::to_html(&root, w, h)
        };
        let out = out.unwrap_or_else(|| {
            file.with_extension("html")
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "app.html".into())
        });
        if let Err(e) = std::fs::write(&out, html) {
            eprintln!("error: cannot write {out}: {e}");
            return ExitCode::FAILURE;
        }
        println!("wrote {out} ({}x{}, web{})", w as i32, h as i32, if live { ", live" } else { "" });
        return ExitCode::SUCCESS;
    }
    let Some(cmd) = args.first() else { return usage() };
    let known = ["check", "run", "render", "fmt", "gen"];
    if !known.contains(&cmd.as_str()) {
        return misused(&format!("there is no command `{cmd}`"));
    }
    let Some(file) = args.get(1).map(PathBuf::from) else {
        return misused(&format!("`weft {cmd}` needs a file: `weft {cmd} app.weft`"));
    };
    match cmd.as_str() {
        // Editors: `weft check file.weft --json [--stdin]` (unsaved text on stdin).
        "check" if file.to_string_lossy().ends_with(".test.weft") => {
            let text = if stdin { Some(read_stdin()) } else { std::fs::read_to_string(&file).ok() };
            let r = test::validate(&file, &text.unwrap_or_default());
            match (r, json) {
                (Ok(_), true) => println!("[]"),
                (Err((line, msg)), true) => println!(
                    "[{{\"file\":{},\"line\":{line},\"col\":1,\"endLine\":{line},\"endCol\":200,\"message\":{}}}]",
                    js(&file.display().to_string()),
                    js(&msg)
                ),
                (Ok(n), false) => println!("ok: {} ({n} test(s))", file.display()),
                (Err((line, msg)), false) => {
                    eprintln!("error: {msg}\n  --> {}:{line}", file.display());
                    return ExitCode::FAILURE;
                }
            }
            ExitCode::SUCCESS
        }
        "check" if json => {
            let text = if stdin { Some(read_stdin()) } else { None };
            match weft_compiler::check(&file, text.as_deref(), component.as_deref()) {
                Ok(_) => println!("[]"),
                Err(e) => println!(
                    "[{{\"file\":{},\"line\":{},\"col\":{},\"endLine\":{},\"endCol\":{},\"message\":{}}}]",
                    js(&e.file),
                    e.line,
                    e.col,
                    e.end_line,
                    e.end_col,
                    js(&e.message)
                ),
            }
            ExitCode::SUCCESS
        }
        "fmt" if stdin => {
            let src = read_stdin();
            match format_in(&src, lang) {
                Ok(o) => print!("{o}"),
                Err(_) => print!("{}", weft_syntax::fmt::format(&src)),
            }
            ExitCode::SUCCESS
        }
        "check" => match compile(&file) {
            Ok(c) => {
                println!("ok: {} ({} elements, {} file(s))", file.display(), c.program.nodes.len(), c.deps.len());
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        },
        "run" => run(file),
        "fmt" => fmt(&file, check_only, lang),
        "gen" => {
            let name = args.get(2).cloned().unwrap_or_else(|| "Ui".into());
            match weft_codegen::generate_file(&name, &file) {
                Ok((code, _)) => {
                    println!("{code}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("{e}");
                    ExitCode::FAILURE
                }
            }
        }
        "render" => {
            let mut out = None;
            let mut scale = 1.0f32;
            let mut size = None;
            // Freeze the animation clock at this many ms to sample an `enter:` transition mid-way.
            // Without it, the frame is rendered settled (all enter transitions complete).
            let mut time_ms: Option<u64> = None;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "-o" => out = args.get(i + 1).cloned(),
                    "--scale" => scale = args.get(i + 1).and_then(|s| s.parse().ok()).unwrap_or(1.0),
                    "--time" => time_ms = args.get(i + 1).and_then(|s| s.parse().ok()),
                    "--size" => {
                        size = args.get(i + 1).and_then(|s| {
                            let (w, h) = s.split_once('x')?;
                            Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?))
                        })
                    }
                    other => return misused(&format!("`weft render` does not know `{other}`")),
                }
                i += 2;
            }
            let Some(out) = out else {
                return misused("`weft render` needs a picture to write: `weft render app.weft -o app.png`");
            };
            let root = match load(&file) {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("{e}");
                    return ExitCode::FAILURE;
                }
            };
            let mut ui = Ui::new(root);
            if let Some((w, h)) = size {
                ui.resize(w, h);
            }
            // First frame at t=0 seeds each element's `enter` start, then we sample at the chosen
            // time (or far in the future, so a plain render shows everything fully faded in).
            weft_runtime::freeze_clock(0);
            let _ = ui.snapshot(scale);
            weft_runtime::freeze_clock(time_ms.unwrap_or(60_000));
            let pm = ui.snapshot(scale);
            weft_runtime::unfreeze_clock();
            if let Err(e) = pm.save_png(&out) {
                eprintln!("error: cannot write {out}: {e}");
                return ExitCode::FAILURE;
            }
            println!("wrote {out} ({}x{})", pm.width(), pm.height());
            ExitCode::SUCCESS
        }
        _ => usage(),
    }
}

#[cfg(test)]
mod profile_tests {
    /// An app built by `weft build` is as fast as one built in this workspace.
    #[test]
    fn generated_projects_use_the_workspace_profile() {
        let settings = |s: &str| {
            let from = s.find("[profile.release]").unwrap();
            s[from..].lines().filter(|l| !l.is_empty() && !l.starts_with('#')).collect::<Vec<_>>().join("\n")
        };
        assert_eq!(settings(super::RELEASE_PROFILE), settings(include_str!("../../../Cargo.toml")));
    }
}
