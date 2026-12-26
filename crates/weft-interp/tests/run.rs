use weft_runtime::{NodeRc, Ui, Value};

fn example(name: &str) -> String {
    std::fs::read_to_string(format!("{}/../../examples/{name}.weft", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn load(name: &str, src: &str) -> NodeRc {
    weft_interp::load(name, src).unwrap_or_else(|e| panic!("{e}"))
}

fn find(root: &NodeRc, pred: impl Fn(&NodeRc) -> bool) -> NodeRc {
    let mut out = None;
    root.walk(&mut |n| {
        if out.is_none() && pred(n) {
            out = Some(n.clone());
        }
    });
    out.expect("node not found")
}

fn click(ui: &mut Ui, n: &NodeRc) {
    let r = n.geom.get();
    let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    ui.pointer_down(x, y);
    ui.pointer_up(x, y);
}

fn out_dir() -> std::path::PathBuf {
    let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/screenshots");
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn counter_clicks_update_text() {
    let root = load("counter.weft", &example("counter"));
    let mut ui = Ui::new(root.clone());
    ui.update();
    let label = find(&root, |n| n.kind() == "Text");
    assert_eq!(label.text("text"), "Value: 0");
    let plus = find(&root, |n| n.kind() == "Button" && n.text("text") == "+");
    for _ in 0..3 {
        click(&mut ui, &plus);
    }
    assert_eq!(label.text("text"), "Value: 3");
    assert_eq!(root.get("count"), Value::Int(3));
    // binding on color follows the value
    let minus = find(&root, |n| n.kind() == "Button" && n.text("text") == "-");
    for _ in 0..5 {
        click(&mut ui, &minus);
    }
    assert_eq!(label.color("color"), 0xdd3333ff);
    ui.snapshot(2.0).save_png(out_dir().join("counter.png")).unwrap();
}

#[test]
fn rust_side_api_and_signals() {
    let root = load("counter.weft", &example("counter"));
    let mut ui = Ui::new(root.clone());
    ui.update();
    let resets = std::rc::Rc::new(std::cell::Cell::new(0));
    let r2 = resets.clone();
    let root2 = root.clone();
    root.on("reset", move |_| {
        r2.set(r2.get() + 1);
        root2.set("count", 0);
    });
    root.set("count", 42);
    let label = find(&root, |n| n.kind() == "Text");
    assert_eq!(label.text("text"), "Value: 42");
    ui.update();
    let big = find(&root, |n| n.kind() == "Text" && n.text("text") == "Big!");
    assert!(big.get("visible").as_bool());
    let zero = find(&root, |n| n.kind() == "Button" && n.text("text") == "0");
    click(&mut ui, &zero);
    assert_eq!(resets.get(), 1);
    assert_eq!(label.text("text"), "Value: 0");
}

#[test]
fn text_input_two_way_and_for() {
    let src = r#"
    Window { id: root; width: 400; height: 300; padding: 16; spacing: 8
        property string name: "Ann"
        property list<string> items: ["one", "two", "three"]
        property int edits
        TextInput { id: input; text <=> root.name; onEdited(t): edits += 1 }
        Text { text: "Hello, {name}! ({edits})" }
        Row { spacing: 4
            for it, i in items { Button { text: "{i}:{it}"; onClicked: root.name = it } }
        }
        Checkbox { id: cb; text: "Agree" }
        Text { text: cb.checked ? "yes" : "no" }
        Slider { id: s; value: 0.25 }
        Text { text: "s={round(s.value * 100)}" }
    }"#;
    let root = load("t.weft", src);
    let mut ui = Ui::new(root.clone());
    ui.update();
    let input = find(&root, |n| n.kind() == "TextInput");
    assert_eq!(input.text("text"), "Ann");
    click(&mut ui, &input);
    ui.key(weft_runtime::Key::End);
    ui.text_input("a");
    assert_eq!(root.text("name"), "Anna");
    let hello = find(&root, |n| n.text("text").starts_with("Hello"));
    assert_eq!(hello.text("text"), "Hello, Anna! (1)");
    ui.update();
    let two = find(&root, |n| n.kind() == "Button" && n.text("text") == "1:two");
    click(&mut ui, &two);
    assert_eq!(input.text("text"), "two");
    root.set("items", Value::List(std::rc::Rc::new(vec![Value::from("x")])));
    ui.update();
    let buttons: Vec<String> = {
        let mut v = Vec::new();
        root.walk(&mut |n| {
            if n.kind() == "Button" {
                v.push(n.text("text"))
            }
        });
        v
    };
    assert_eq!(buttons, vec!["0:x"]);
    let cb = find(&root, |n| n.kind() == "Checkbox");
    click(&mut ui, &cb);
    assert!(find(&root, |n| n.text("text") == "yes").get("visible").as_bool());
    let s = find(&root, |n| n.kind() == "Slider");
    let r = s.geom.get();
    ui.pointer_down(r.x + r.w - 8.0, r.y + r.h / 2.0);
    ui.pointer_up(r.x + r.w - 8.0, r.y + r.h / 2.0);
    assert!(find(&root, |n| n.text("text") == "s=100").get("visible").as_bool());
    ui.snapshot(1.0).save_png(out_dir().join("form.png")).unwrap();
}

#[test]
fn game_example_renders() {
    let root = load("game.weft", &example("game"));
    let mut ui = Ui::new(root);
    ui.snapshot(1.0).save_png(out_dir().join("game.png")).unwrap();
}

/// What the user ticks or types stays until the binding gives something new.
#[test]
fn a_control_changed_by_the_user_keeps_its_binding() {
    for list in ["Column {", "ListView { height: 200; rowHeight: 40"] {
        let root = load(
            "rows",
            &format!(
                r#"
            model Row1 {{ string title; bool done }}
            Window {{
                width: 400; height: 400
                property list<Row1> rows: [{{ title: "a", done: false }}, {{ title: "b", done: false }}]
                signal ticked(int i, bool on)
                {list}
                    for r, i in rows: Row {{
                        height: 40
                        Checkbox {{ text: r.title; checked: r.done; onToggled(on): ticked(i, on) }}
                        TextInput {{ width: 100; text: r.title }}
                    }}
                }}
            }}"#
            ),
        );
        let row = |title: &str, done: bool| {
            weft_runtime::ops::map(vec![("title".into(), Value::str(title)), ("done".into(), Value::Bool(done))])
        };
        let mut ui = Ui::new(root.clone());
        ui.update();
        let first = |kind: &'static str| find(&root, |n| n.kind() == kind);
        let (tick, input) = (first("Checkbox"), first("TextInput"));

        click(&mut ui, &input);
        ui.key(weft_runtime::Key::End);
        ui.text_input("!");
        click(&mut ui, &tick);
        assert!(tick.get("checked").as_bool());
        // The program saves the tick; the text that is being typed is not lost.
        root.set("rows", weft_runtime::ops::list(vec![row("a", true), row("b", false)]));
        ui.update();
        assert!(tick.get("checked").as_bool());
        assert_eq!(input.text("text"), "a!");
        // The first row goes away: the second takes its place, with its own tick and text.
        root.set("rows", weft_runtime::ops::list(vec![row("b", false)]));
        ui.update();
        assert_eq!(
            (tick.text("text"), tick.get("checked").as_bool(), input.text("text")),
            ("b".into(), false, "b".into())
        );
        // The program can still change it.
        root.set("rows", weft_runtime::ops::list(vec![row("b", true)]));
        ui.update();
        assert!(tick.get("checked").as_bool());
    }
}

/// The window, after a few frames.
fn alive(src: &str) -> Ui {
    let mut ui = Ui::new(load("t.weft", src));
    for _ in 0..3 {
        ui.update();
        weft_runtime::timer::pump(&ui.root);
        weft_runtime::flush();
    }
    ui.snapshot(1.0);
    ui
}

/// Sizes without sense are drawn as something, or not at all.
#[test]
fn numbers_at_the_edge() {
    for v in [
        "1.0 / 0",
        "-1.0 / 0",
        "0.0 / 0",
        "-1000000",
        "9223372036854775807",
        "0",
        "340282350000000000000000000000000000000.0",
    ] {
        alive(&format!(
            r##"Window {{ width: 200; height: 200
              Text {{ text: "Ağ"; font.size: {v}; x: {v}; y: 5 }}
              Text {{ text: "Ağ"; font.letterSpacing: {v}; font.lineHeight: {v} }}
              ListView {{ spacing: {v}; scrollY: {v}; Text {{ text: "a" }} }}
              ListView {{ rowHeight: {v}; for i in 50: Text {{ text: "a" }} }}
              Row {{ padding: {v}; margin: {v}; Icon {{ name: "add"; size: {v} }} }}
              Rectangle {{ width: {v}; height: {v}; radius: {v}; border.width: {v}; border.color: "#fff"; shadow.color: "#000"; shadow.blur: {v} }}
              Rectangle {{ width: 1000000000; height: 1000000000; radius: {v}; shadow.color: "#000"; shadow.blur: 9; shadow.inset: true }}
              Rectangle {{ x: {v}; y: {v}; width: 9; height: 9; minWidth: {v}; maxHeight: {v}; aspectRatio: {v}; grow: {v} }}
              CodeEditor {{ width: 90; height: 40; currentLine: 3 }}
              Slider {{ min: 5; max: 1; value: {v} }}
              ProgressBar {{ value: {v} }}
              Canvas {{ width: 50; height: 50; onDraw: {{ rect(0, {v}, {v}, 9); line(0, 0, {v}, {v}); polyline([{v}, 34, {v}], 0, 50) }} }}
              Svg {{ width: {v}; height: 5; source: "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 9 9'><path d='M0 0h9'/></svg>" }}
            }}"##
        ));
    }
    let ui = alive(
        r#"Window { property int zero: 0; property int least: -9223372036854775807 - 1
          Text { text: "{1 % zero} {least % (zero - 1)} {-least} {len([1, 2]) + len(range(zero, 5, zero))}" }
          Text { text: "{clamp(1, 5, 2)}{[1, 2][9]}" }
        }"#,
    );
    assert_eq!(ui.root.children()[0].text("text"), "0 0 -9223372036854775808 2");
}

/// What would never end, or take all the memory, stops with a message in the console.
#[test]
fn programs_without_end_stop() {
    alive("Window { signal s(); signal t(); onS: { t(); t() }; onT: { s(); s() }; onReady: s() }");
    alive("Window { property int a: b + 1; property int b: a + 1; Text { text: \"{a}\" } }");
    alive("Window { property int n: 0; onNChanged: n += 1; onReady: n = 1 }");
    alive(
        "Window { property int n: 0; Timer { interval: 0; running: true; onTick: n += 1 }; Timer { interval: 9223372036854775807; running: true } }",
    );
    let ui = alive("Window { property string s: \"a\"; onSChanged: s = s + s; onReady: s = \"ab\" }");
    assert!(ui.root.text("s").len() <= 1 << 26);
    let ui = alive(
        "Window { height: 20; ListView { rowHeight: 10; for i in 9223372036854775807: Text { text: \"{i}\" } } }",
    );
    assert_eq!(ui.root.children().len(), 1);
    let root = load("t.weft", "Window { for a in 1000: for b in 1000: Row {} }");
    assert!((40_000..100_001).contains(&root.children().len()));
}

/// The time of a short text does not depend on the texts before it.
#[test]
fn a_long_text_does_not_slow_the_others_down() {
    let many = "Window { for i in 400: Text { text: \"row {i}\" } }";
    // The best of a few: another program on the computer can only make a try longer.
    let time = || {
        let try_once = || {
            let from = std::time::Instant::now();
            alive(many);
            from.elapsed()
        };
        (0..5).map(|_| try_once()).min().unwrap()
    };
    let before = time();
    alive("Window { width: 60; Text { maxLines: 2; width: 1; text: repeat(\"ab \", 20000) } }");
    let after = time();
    assert!(after < before * 8, "{before:?}, then {after:?}");
}
