use std::path::{Path, PathBuf};

use weft_compiler::compile_file;

/// A fresh folder with the given files (path, text).
fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    for (p, text) in files {
        let p = dir.join(p);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    dir
}

#[test]
fn components_folder_is_auto_imported() {
    let dir = project(
        "auto",
        &[
            ("main.weft", "Window {\n    Card {\n        title: \"hi\"\n    }\n    Badge {}\n}\n"),
            ("components/card/card.weft", "component Card: Rectangle {\n    property string title\n}\n"),
            ("components/card/card.logic.weft", "this is not UI and must be skipped"),
            ("components/badge.weft", "component Badge: Text {\n    text: \"new\"\n}\n"),
        ],
    );
    let c = compile_file(&dir.join("main.weft")).unwrap();
    assert_eq!(c.deps.len(), 3);
}

#[test]
fn explicit_import_and_shader_file() {
    let dir = project(
        "import",
        &[
            ("main.weft", "import \"ui/header\"\nWindow {\n    Header {}\n}\n"),
            ("ui/header.weft", "component Header: Shader {\n    source: file(\"../shaders/s.wgsl\")\n}\n"),
            ("shaders/s.wgsl", "fn shade(in: ShadeIn) -> vec4<f32> { return vec4<f32>(1.0); }"),
        ],
    );
    let c = compile_file(&dir.join("main.weft")).unwrap();
    assert_eq!(c.deps.len(), 3);
    let shader = c.program.nodes.iter().find(|n| n.kind == "Shader").expect("shader node");
    let dbg = format!("{:?}", shader);
    assert!(dbg.contains("fn shade"), "shader text inlined: {dbg}");
}

#[test]
fn error_points_into_the_imported_file() {
    let dir = project(
        "err",
        &[
            ("main.weft", "import \"card\"\nWindow {\n    Card {}\n}\n"),
            ("card.weft", "component Card: Rectangle {\n    colour: \"red\"\n}\n"),
        ],
    );
    let e = compile_file(&dir.join("main.weft")).err().unwrap();
    assert!(e.contains("card.weft:2:5"), "{e}");
    assert!(e.contains("color"), "suggests the right name: {e}");
}

#[test]
fn missing_import_and_file() {
    let dir = project("missing", &[("main.weft", "import \"nope\"\nWindow {}\n")]);
    let e = compile_file(&dir.join("main.weft")).err().unwrap();
    assert!(e.contains("cannot find `nope`") && e.contains("main.weft:1:1"), "{e}");

    let dir =
        project("missing2", &[("main.weft", "Window {\n    Shader {\n        source: file(\"x.wgsl\")\n    }\n}\n")]);
    let e = compile_file(&dir.join("main.weft")).err().unwrap();
    assert!(e.contains("cannot read `x.wgsl`") && e.contains("main.weft:3:17"), "{e}");
}

#[test]
fn imported_file_with_root_is_an_error() {
    let dir = project("root", &[("main.weft", "import \"other\"\nWindow {}\n"), ("other.weft", "Window {}\n")]);
    let e = compile_file(&dir.join("main.weft")).err().unwrap();
    assert!(e.contains("may only declare components") && e.contains("other.weft:1:1"), "{e}");
}

#[test]
fn import_cycle_is_fine() {
    let dir = project(
        "cycle",
        &[
            ("main.weft", "import \"a\"\nWindow {\n    A {}\n}\n"),
            ("a.weft", "import \"b\"\ncomponent A: Row {\n    B {}\n}\n"),
            ("b.weft", "import \"a\"\ncomponent B: Text {}\n"),
        ],
    );
    compile_file(&dir.join("main.weft")).unwrap();
}

#[test]
fn selective_import_with_alias() {
    let dir = project(
        "selective",
        &[
            (
                "main.weft",
                "import { Header as TopBar, Footer } from \"ui/layout.weft\"\nWindow {\n  TopBar {}\n  Footer {}\n}\n",
            ),
            (
                "ui/layout.weft",
                "component Header: Text {\n  text: \"h\"\n}\ncomponent Footer: Row {\n  Badge {}\n}\ncomponent Badge: Text {}\n",
            ),
        ],
    );
    // Footer uses Badge inside its own file: fine, though main.weft did not import Badge.
    compile_file(&dir.join("main.weft")).unwrap();
}

#[test]
fn selective_import_hides_the_rest() {
    let dir = project(
        "hidden",
        &[
            ("main.weft", "import { Header } from \"layout.weft\"\nWindow {\n  Header {}\n  Badge {}\n}\n"),
            ("layout.weft", "component Header: Text {}\ncomponent Badge: Text {}\n"),
        ],
    );
    let e = compile_file(&dir.join("main.weft")).err().unwrap();
    assert!(e.contains("`Badge` is not imported in this file") && e.contains("main.weft:4:3"), "{e}");
}

#[test]
fn selective_import_unknown_name() {
    let dir = project(
        "unknown",
        &[
            ("main.weft", "import { Hedaer } from \"layout.weft\"\nWindow {}\n"),
            ("layout.weft", "component Header: Text {}\n"),
        ],
    );
    let e = compile_file(&dir.join("main.weft")).err().unwrap();
    assert!(
        e.contains("has no component `Hedaer`") && e.contains("did you mean `Header`") && e.contains("main.weft:1:10"),
        "{e}"
    );
}

#[test]
fn custom_theme_declaration() {
    let dir = project(
        "theme",
        &[
            ("main.weft", "import \"brand.weft\"\nWindow {\n  theme: \"Dark\"\n}\n"),
            (
                "brand.weft",
                "theme Brand: material {\n  primary: \"#0f766e\"\n  radius: 6\n}\ntheme Dark: Brand {\n  background: \"black\"\n}\n",
            ),
        ],
    );
    let c = compile_file(&dir.join("main.weft")).unwrap();
    assert_eq!(c.program.themes.len(), 2);
    assert_eq!(c.program.themes[1].base, "Brand");

    let bad = project("theme-base-bad", &[("main.weft", "theme X: materal {}\nWindow {}\n")]);
    let e = compile_file(&bad.join("main.weft")).err().unwrap();
    assert!(e.contains("unknown base theme `materal`") && e.contains("did you mean `material`"), "{e}");
}

#[test]
fn unknown_icon_in_component_file() {
    let dir = project(
        "icons",
        &[
            ("main.weft", "Window {\n  Badge { }\n}\n"),
            ("components/badge.weft", "component Badge: Row {\n  Icon {\n    name: \"serch\"\n  }\n}\n"),
        ],
    );
    let e = compile_file(&dir.join("main.weft")).err().expect("must fail");
    assert!(e.contains("unknown icon `serch` (did you mean `search`?)"), "{e}");
    assert!(e.contains("badge.weft:3:11"), "{e}");
}

#[test]
fn theme_by_name() {
    // `theme: material` (built-in) and `theme: Brand` (declared, imported) both name a theme.
    let dir = project(
        "themes",
        &[
            ("main.weft", "import \"brand\"\nWindow {\n  theme: Brand\n  Text { text: \"x\" }\n}\n"),
            ("brand.weft", "theme Brand: material {\n  primary: #2563eb\n}\n"),
        ],
    );
    let c = compile_file(&dir.join("main.weft")).expect("compiles");
    // the window's `theme` binding is the string "Brand"
    let root = &c.program.nodes[c.program.root];
    let (_, e) = root.bindings.iter().find(|(n, _)| n == "theme").expect("theme binding");
    assert_eq!(format!("{e:?}"), "Const(Str(\"Brand\"))");

    // a built-in bare name works too, and an unknown theme is a build error with a hint
    let d2 = project("theme-builtin", &[("main.weft", "Window {\n  theme: material\n  Text { text: \"x\" }\n}\n")]);
    assert!(compile_file(&d2.join("main.weft")).is_ok());
    let d3 = project("theme-bad", &[("main.weft", "Window {\n  theme: \"nope\"\n  Text { text: \"x\" }\n}\n")]);
    assert!(compile_file(&d3.join("main.weft")).err().unwrap().contains("unknown theme"));
}

#[test]
fn preview_gallery() {
    // `@preview` variants render as a gallery of labelled instances for `--component`.
    let dir = project(
        "preview",
        &[(
            "alert.weft",
            "@preview \"Error\" { kind: \"error\" }\n@preview \"OK\" { kind: \"ok\" }\ncomponent Alert: Rectangle {\n  property string kind: \"x\"\n  Text { text: kind }\n}\nWindow { Alert {} }\n",
        )],
    );
    // the normal root is the Window with one Alert
    let normal = weft_compiler::compile_file(&dir.join("alert.weft")).unwrap();
    assert_eq!(normal.program.nodes.iter().filter(|n| n.written_as == "Alert").count(), 1);
    // the preview root is a gallery: two Alert instances
    let prev = weft_compiler::compile_component(&dir.join("alert.weft"), "Alert").unwrap();
    assert_eq!(prev.program.nodes.iter().filter(|n| n.written_as == "Alert").count(), 2);
}

#[test]
fn preview_each_expands() {
    let dir = project(
        "preview-each",
        &[(
            "chip.weft",
            "@preview each kind in [\"a\", \"b\", \"c\"] { }\ncomponent Chip: Rectangle {\n  property string kind: \"x\"\n  Text { text: kind }\n}\nWindow { Chip {} }\n",
        )],
    );
    let prev = weft_compiler::compile_component(&dir.join("chip.weft"), "Chip").unwrap();
    assert_eq!(prev.program.nodes.iter().filter(|n| n.written_as == "Chip").count(), 3);
}
