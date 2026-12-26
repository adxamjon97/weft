//! Universal build targets: one `weft build --target <name>` for every platform.
//!
//! Each target maps a Weft app to a Rust build (triple + crate type) plus the packaging a platform
//! needs. Targets that build with the host toolchain (desktop, lib) run here directly; cross targets
//! (linux, windows, android) go through `cross` (Docker) or an installed Rust target; Apple targets
//! (macos, ios) need a Mac with Xcode, so we scaffold the project and say what to run there.

use std::path::Path;
use std::process::{Command, ExitCode};

#[derive(Clone, Copy, PartialEq)]
pub enum Build {
    /// Build with the host toolchain, no `--target`.
    Host,
    /// `cargo build --target <triple>`, cross-compiled (via `cross`/Docker when available).
    Cross,
    /// A dynamic/static library for embedding in another app (host toolchain).
    Lib,
    /// Needs a Mac + Xcode: we scaffold and print the next step.
    Apple,
    /// Android: a shared library per ABI, driven by `cargo-ndk` + Gradle.
    Android,
    /// The web backend (handled by `weft build --web`), listed here for completeness.
    Web,
}

pub struct Platform {
    pub name: &'static str,
    pub triple: &'static str,
    pub crate_type: &'static str,
    pub build: Build,
    pub needs: &'static str,
    pub artifact: &'static str,
}

pub const PLATFORMS: &[Platform] = &[
    Platform {
        name: "desktop",
        triple: "",
        crate_type: "bin",
        build: Build::Host,
        needs: "nothing (host toolchain)",
        artifact: "native executable",
    },
    Platform {
        name: "linux",
        triple: "x86_64-unknown-linux-gnu",
        crate_type: "bin",
        build: Build::Cross,
        needs: "cross or the rustup target",
        artifact: "ELF executable",
    },
    Platform {
        name: "windows",
        triple: "x86_64-pc-windows-gnu",
        crate_type: "bin",
        build: Build::Cross,
        needs: "cross or the rustup target + mingw",
        artifact: ".exe",
    },
    Platform {
        name: "macos",
        triple: "aarch64-apple-darwin",
        crate_type: "bin",
        build: Build::Apple,
        needs: "a Mac with Xcode (or osxcross)",
        artifact: ".app bundle",
    },
    Platform {
        name: "ios",
        triple: "aarch64-apple-ios",
        crate_type: "staticlib",
        build: Build::Apple,
        needs: "a Mac with Xcode",
        artifact: "static lib + Xcode project",
    },
    Platform {
        name: "android",
        triple: "aarch64-linux-android",
        crate_type: "cdylib",
        build: Build::Android,
        needs: "Android NDK + cargo-ndk + Gradle",
        artifact: ".apk / .aab",
    },
    Platform {
        name: "web",
        triple: "",
        crate_type: "",
        build: Build::Web,
        needs: "nothing (the same as --web --live)",
        artifact: "self-contained .html",
    },
    Platform {
        name: "lib",
        triple: "",
        crate_type: "cdylib,staticlib",
        build: Build::Lib,
        needs: "nothing (host toolchain)",
        artifact: "shared/static lib + weft.h",
    },
];

pub fn find(name: &str) -> Option<&'static Platform> {
    PLATFORMS.iter().find(|p| p.name == name)
}

/// `weft targets`: print the matrix.
pub fn list() -> ExitCode {
    println!("Weft build targets (weft build --target <name>):\n");
    println!("  {:<9} {:<28} {:<16} NEEDS", "NAME", "RUST TRIPLE", "ARTIFACT");
    for p in PLATFORMS {
        let triple = if p.triple.is_empty() { "—" } else { p.triple };
        println!("  {:<9} {:<28} {:<16} {}", p.name, triple, p.artifact, p.needs);
    }
    println!("\n  all            desktop and lib, which build on any machine");
    println!("\nCross-compiling (linux/windows/android) uses `cross` (Docker) when installed.");
    println!("Run `weft cross-init <file.weft>` to write a Dockerfile + script for reproducible builds.");
    ExitCode::SUCCESS
}

/// The dependency line of generated projects: a local path (WEFT_PATH, before publish), else the
/// version of this command from the registry. `more`: features, as `, features = [...]`.
pub fn weft_dep(more: &str) -> String {
    let from = match std::env::var("WEFT_PATH").ok().filter(|p| !p.is_empty()) {
        Some(p) => {
            // Accept either the workspace root or the crate dir.
            let root = Path::new(&p);
            let crate_dir = if root.join("crates/weft/Cargo.toml").exists() {
                root.join("crates/weft")
            } else {
                root.to_path_buf()
            };
            // Not `canonicalize`: on Windows it gives `\\?\C:\…`, which not every program takes.
            let abs = std::path::absolute(&crate_dir).unwrap_or(crate_dir);
            format!("path = {:?}", abs.display().to_string())
        }
        None => {
            format!("version = \"{}.{}\"", env!("CARGO_PKG_VERSION_MAJOR"), env!("CARGO_PKG_VERSION_MINOR"))
        }
    };
    format!("weft-ui = {{ {from}{more} }}")
}

/// A crate name made of a file or folder name.
pub fn crate_name(stem: &str) -> String {
    let name: String = stem.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    match name.trim_matches('_') {
        "" => "app".into(),
        n if n.starts_with(|c: char| c.is_ascii_digit()) => format!("app_{n}"),
        n => n.into(),
    }
}

/// The features of `weft-ui` that the elements of a program need and that are off by default.
fn needs(program: &weft_compiler::ir::Program) -> Vec<&'static str> {
    let has = |f: &dyn Fn(&str) -> bool| program.nodes.iter().any(|n| f(n.kind));
    let mut features = Vec::new();
    if has(&|k| k == "Http" || k == "WebSocket") {
        features.push("net");
    }
    if has(&|k| weft_schema::element(k).is_some_and(|e| e.gpu)) {
        features.push("gpu");
    }
    features
}

/// The sources of one `.weft` program, copied into a project.
pub struct Sources {
    /// The path for `include_weft!`.
    pub main: String,
    /// See [`needs`].
    pub features: Vec<&'static str>,
}

/// Copy `file` and every file it uses (`import`, `components/`, `file(...)`) into `build_dir/ui`.
pub fn copy_sources(file: &Path, build_dir: &Path) -> Result<Sources, String> {
    let from = file.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let full = |p: &Path| std::fs::canonicalize(p).map_err(|e| format!("error: cannot read {}: {e}", p.display()));
    let root = full(from)?;
    let to = build_dir.join("ui");
    // A component deleted since the last build must not stay.
    let _ = std::fs::remove_dir_all(&to);
    let compiled = weft_compiler::compile_file(file)?;
    for f in &compiled.deps {
        let f = full(f)?;
        let rel = f.strip_prefix(&root).map_err(|_| {
            format!("error: {} is outside of {}; make a project with `weft new` for that", f.display(), root.display())
        })?;
        let body = std::fs::read(&f).map_err(|e| format!("error: cannot read {}: {e}", f.display()))?;
        write_file(&to.join(rel), body)?;
    }
    let main = format!("ui/{}", file.file_name().unwrap_or_default().to_string_lossy());
    Ok(Sources { main, features: needs(&compiled.program) })
}

pub fn write_file(path: &Path, body: impl AsRef<[u8]>) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("error: cannot create {}: {e}", parent.display()))?;
    }
    std::fs::write(path, body).map_err(|e| format!("error: cannot write {}: {e}", path.display()))
}

/// Build (or scaffold) `file` for `target`.
pub fn build(file: &Path, target: &str, no_build: bool) -> ExitCode {
    let Some(plat) = find(target) else {
        eprintln!("error: unknown target `{target}`. Run `weft targets` to list them.");
        return ExitCode::FAILURE;
    };
    let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "app".into());
    let crate_name = crate_name(&stem);
    let build_dir = file.parent().unwrap_or(Path::new(".")).join(".weft-build").join(format!("{crate_name}-{target}"));
    let Sources { main: ui, features } = match copy_sources(file, &build_dir) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };

    // The library entry point is the same for every lib-shaped target: one C ABI call that opens
    // the window and runs. Binary targets use a plain main.
    let is_lib = matches!(plat.build, Build::Lib | Build::Android) || plat.crate_type.contains("lib");
    let (src_name, src_body, lib_line) = if is_lib {
        (
            "src/lib.rs",
            format!(
                "weft::include_weft!({ui:?} as App);\n\n/// Open the window and run the app. C ABI, so any host language can call it.\n#[unsafe(no_mangle)]\npub extern \"C\" fn weft_run() {{\n    App::new().run();\n}}\n"
            ),
            format!(
                "\n[lib]\ncrate-type = [{}]\n",
                plat.crate_type.split(',').map(|s| format!("{s:?}")).collect::<Vec<_>>().join(", ")
            ),
        )
    } else {
        ("src/main.rs", crate::main_rs(&ui), String::new())
    };

    let cargo_toml = format!(
        "[package]\nname = \"{crate_name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\npublish = false\n\n[dependencies]\n{dep}\n{lib_line}\n{profile}",
        dep = weft_dep(&if features.is_empty() { String::new() } else { format!(", features = {features:?}") }),
        profile = crate::RELEASE_PROFILE,
    );

    for (p, body) in &[(build_dir.join("Cargo.toml"), cargo_toml), (build_dir.join(src_name), src_body)] {
        if let Err(e) = write_file(p, body) {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    }

    // A C header for anyone embedding the library.
    if is_lib {
        let header = "#ifndef WEFT_H\n#define WEFT_H\n#ifdef __cplusplus\nextern \"C\" {\n#endif\n\n/* Open a window and run the Weft app. Blocks until the window closes. */\nvoid weft_run(void);\n\n#ifdef __cplusplus\n}\n#endif\n#endif /* WEFT_H */\n";
        let _ = write_file(&build_dir.join("weft.h"), header);
    }

    match plat.build {
        Build::Apple => return scaffold_apple(plat, &build_dir, &crate_name),
        Build::Android => return scaffold_android(&build_dir, &crate_name),
        _ => {}
    }

    if no_build {
        println!("wrote project {}", build_dir.display());
        return ExitCode::SUCCESS;
    }

    println!("building {} for {target} ({})...", file.display(), plat.artifact);
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let mut cmd;
    if plat.build == Build::Cross && cross_available() {
        // `cross` runs the build inside a target-matched Docker image — no local toolchain needed.
        cmd = Command::new("cross");
        cmd.args(["build", "--release", "--target", plat.triple]);
    } else {
        cmd = Command::new(&cargo);
        cmd.args(["build", "--release"]);
        if !plat.triple.is_empty() {
            cmd.args(["--target", plat.triple]);
        }
    }
    // The message below says where the program is, whatever CARGO_TARGET_DIR says.
    let status = cmd.args(["--target-dir", "target"]).current_dir(&build_dir).status();
    match status {
        Ok(s) if s.success() => {
            println!(
                "built: {}/target/{}release/",
                build_dir.display(),
                if plat.triple.is_empty() { String::new() } else { format!("{}/", plat.triple) }
            );
            ExitCode::SUCCESS
        }
        Ok(_) => {
            if plat.build == Build::Cross && !cross_available() {
                eprintln!(
                    "\nhint: install the target with `rustup target add {}`, or install `cross` (https://github.com/cross-rs/cross) for a Docker-based build.",
                    plat.triple
                );
                eprintln!("      or run `weft cross-init {}` to generate a Dockerfile.", file.display());
            }
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("error: cannot run the build: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cross_available() -> bool {
    Command::new("cross").arg("--version").output().map(|o| o.status.success()).unwrap_or(false)
}

fn scaffold_apple(plat: &Platform, build_dir: &Path, crate_name: &str) -> ExitCode {
    let note = format!(
        "# {crate_name} — Apple ({name})\n\nBuilt from a Weft app. This needs a Mac with Xcode.\n\n1. Add the Rust target:   rustup target add {triple}\n2. Build the library:     cargo build --release --target {triple}\n3. Open the app in Xcode and link target/{triple}/release/ ({ctype}).\n\nFor macOS you can also build a plain binary with `--target macos` on a Mac.\niOS links the static library into an Xcode app that calls `weft_run()` (see weft.h).\n",
        name = plat.name,
        triple = plat.triple,
        ctype = plat.crate_type,
    );
    let _ = write_file(&build_dir.join("APPLE.md"), &note);
    println!("scaffolded Apple build at {}", build_dir.display());
    println!("Apple targets need a Mac with Xcode — see {}/APPLE.md.", build_dir.display());
    ExitCode::SUCCESS
}

fn scaffold_android(build_dir: &Path, crate_name: &str) -> ExitCode {
    let note = format!(
        "# {crate_name} — Android\n\nBuilt from a Weft app. This needs the Android NDK, `cargo-ndk`, and Gradle.\n\n1. Install tooling:   cargo install cargo-ndk  &&  rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android\n2. Build the .so:     cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -o ./jniLibs build --release\n3. Drop ./jniLibs into an Android app module and call `weft_run()` via JNI/NativeActivity.\n",
    );
    let _ = write_file(&build_dir.join("ANDROID.md"), &note);
    println!("scaffolded Android build at {}", build_dir.display());
    println!("Android needs the NDK + cargo-ndk — see {}/ANDROID.md.", build_dir.display());
    ExitCode::SUCCESS
}

/// `weft cross-init <file>`: write a Dockerfile + script for reproducible cross builds.
pub fn cross_init(file: &Path) -> ExitCode {
    let dir = file.parent().unwrap_or(Path::new("."));
    let dockerfile = "# Reproducible cross-compilation image for Weft apps.\n# Builds Linux, Windows and Android artifacts with one toolchain.\nFROM rust:1-bookworm\n\nRUN rustup target add \\\n      x86_64-unknown-linux-gnu \\\n      x86_64-pc-windows-gnu \\\n      aarch64-linux-android \\\n      armv7-linux-androideabi \\\n      x86_64-linux-android\n\nRUN apt-get update && apt-get install -y mingw-w64 && rm -rf /var/lib/apt/lists/*\nRUN cargo install cargo-ndk\n\nWORKDIR /app\nCMD [\"bash\"]\n";
    let script = "#!/usr/bin/env bash\n# Build a Weft app for several platforms inside the cross image.\n# Usage: ./weft-cross.sh app.weft\nset -euo pipefail\nAPP=\"${1:-app.weft}\"\ndocker build -t weft-cross -f Dockerfile.cross .\nfor T in linux windows android; do\n  echo \"== $T ==\"\n  docker run --rm -v \"$PWD:/app\" weft-cross \\\n    bash -c \"weft build --target $T /app/$APP || true\"\ndone\n";
    let ok1 = write_file(&dir.join("Dockerfile.cross"), dockerfile);
    let ok2 = write_file(&dir.join("weft-cross.sh"), script);
    match (ok1, ok2) {
        (Ok(()), Ok(())) => {
            println!("wrote {} and weft-cross.sh", dir.join("Dockerfile.cross").display());
            println!("run: bash weft-cross.sh {}", file.display());
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("error: could not write cross-build files");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_names_are_valid() {
        for (stem, name) in [("my app", "my_app"), ("2048", "app_2048"), ("касса", "app"), ("a.b-c", "a_b_c")] {
            assert_eq!(crate_name(stem), name);
        }
    }

    #[test]
    fn features_follow_the_elements() {
        let features = |file: &str| {
            let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(file);
            needs(&weft_compiler::compile_file(&file).unwrap().program)
        };
        assert_eq!(features("counter.weft"), [""; 0]);
        assert_eq!(features("http_demo.weft"), ["net"]);
        assert_eq!(features("shader.weft"), ["gpu"]);
    }

    /// A program of several files is copied whole, and an old copy leaves nothing behind.
    #[test]
    fn sources_are_copied() {
        let dir = std::env::temp_dir().join(format!("weft-sources-{}", std::process::id()));
        write_file(&dir.join("ui/old.weft"), "").unwrap();
        let tips = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/tips/main.weft");
        assert_eq!(copy_sources(&tips, &dir).unwrap().main, "ui/main.weft");
        assert!(weft_compiler::compile_file(&dir.join("ui/main.weft")).is_ok());
        assert!(!dir.join("ui/old.weft").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
