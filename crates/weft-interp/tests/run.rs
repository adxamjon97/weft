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
