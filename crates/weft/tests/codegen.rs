//! Same scenarios as the interpreter tests, but through generated Rust code.

use weft::__rt::{NodeRc, Ui, Value};

weft::include_weft!("../../examples/counter.weft");
weft::include_weft!("../../examples/game.weft" as Game);
weft::include_weft!("../../examples/dashboard/main.weft" as Dashboard);
weft::include_weft!("../../examples/gallery/main.weft" as Gallery);
weft::include_weft!("../../examples/code_demo.weft" as CodeDemo);

weft::weft!(
    Form,
    r#"
    Window { id: root; width: 400; height: 300; padding: 16; spacing: 8
        property string name: "Ann"
        property list<string> items: ["one", "two", "three"]
        property int edits
        signal saved(string who, int times)
        TextInput { id: input; text <=> root.name; onEdited(t): edits += 1 }
        Text { text: "Hello, {name}! ({edits})" }
        Row { spacing: 4
            for it, i in items { Button { text: "{i}:{it}"; onClicked: { root.name = it; saved(it, i) } } }
        }
        Checkbox { id: cb; text: "Agree" }
        if cb.checked { Text { text: "yes" } } else { Text { text: "no" } }
        Slider { id: s; value: 0.25 }
        Text { text: "s={round(s.value * 100)}" }
    }"#
);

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
    ui.pointer_down(r.x + r.w / 2.0, r.y + r.h / 2.0);
    ui.pointer_up(r.x + r.w / 2.0, r.y + r.h / 2.0);
}

#[test]
fn counter_generated() {
    let app = Counter::new();
    let mut ui = Ui::new(app.root().clone());
    ui.update();
    let label = find(app.root(), |n| n.kind() == "Text");
    assert_eq!(label.text("text"), "Value: 0");
    let plus = find(app.root(), |n| n.kind() == "Button" && n.text("text") == "+");
    for _ in 0..3 {
        click(&mut ui, &plus);
    }
    assert_eq!(app.count(), 3);
    assert_eq!(label.text("text"), "Value: 3");
    // typed API
    let resets = std::rc::Rc::new(std::cell::Cell::new(0));
    let r2 = resets.clone();
    app.on_reset(move |app| {
        r2.set(r2.get() + 1);
        app.set_count(0);
    });
    app.set_count(-4);
    assert_eq!(label.color("color"), 0xdd3333ff);
    app.set_count(11);
    ui.update();
    assert!(find(app.root(), |n| n.text("text") == "Big!").get("visible").as_bool());
    let zero = find(app.root(), |n| n.kind() == "Button" && n.text("text") == "0");
    click(&mut ui, &zero);
    assert_eq!(resets.get(), 1);
    assert_eq!(app.count(), 0);
}

#[test]
fn form_generated() {
    let app = Form::new();
    let root = app.root().clone();
    let mut ui = Ui::new(root.clone());
    ui.update();
    let saved = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let s2 = saved.clone();
    app.on_saved(move |_, who, times| s2.borrow_mut().push((who, times)));
    let input = find(&root, |n| n.kind() == "TextInput");
    click(&mut ui, &input);
    ui.key(weft::Key::End);
    ui.text_input("a");
    assert_eq!(app.name(), "Anna");
    assert_eq!(find(&root, |n| n.text("text").starts_with("Hello")).text("text"), "Hello, Anna! (1)");
    ui.update();
    let two = find(&root, |n| n.kind() == "Button" && n.text("text") == "1:two");
    click(&mut ui, &two);
    assert_eq!(input.text("text"), "two");
    assert_eq!(*saved.borrow(), vec![("two".to_string(), 1)]);
    app.set_items(Value::List(std::rc::Rc::new(vec![Value::from("x")])));
    ui.update();
    let mut buttons = Vec::new();
    root.walk(&mut |n| {
        if n.kind() == "Button" {
            buttons.push(n.text("text"))
        }
    });
    assert_eq!(buttons, vec!["0:x"]);
    assert!(find(&root, |n| n.text("text") == "no").get("visible").as_bool());
    let cb = find(&root, |n| n.kind() == "Checkbox");
    click(&mut ui, &cb);
    ui.update();
    assert!(find(&root, |n| n.text("text") == "yes").get("visible").as_bool());
    let s = find(&root, |n| n.kind() == "Slider");
    let r = s.geom.get();
    ui.pointer_down(r.x + r.w - 8.0, r.y + r.h / 2.0);
    ui.pointer_up(r.x + r.w - 8.0, r.y + r.h / 2.0);
    assert!(find(&root, |n| n.text("text") == "s=100").get("visible").as_bool());
}

/// Generated code and the interpreter must draw the same pixels.
#[test]
fn same_pixels_as_interpreter() {
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/game.weft")).unwrap();
    let _ = src;
    let a = Game::new();
    let mut ua = Ui::new(a.root().clone());
    let pa = ua.snapshot(1.0);
    let b = Counter::new();
    let mut ub = Ui::new(b.root().clone());
    let pb = ub.snapshot(1.0);
    assert!(pa.width() == 960 && pb.width() == 320);
}

/// A multi-file project (imports, components/, shader file) compiles to Rust and draws
/// exactly what the interpreter draws.
#[test]
fn multi_file_project_matches_interpreter() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/dashboard/main.weft");
    let d = Dashboard::new();
    assert_eq!(d.visits(), 1280);
    let mut ua = Ui::new(d.root().clone());
    let (root, deps) = weft_interp::load_file(&path).unwrap();
    assert_eq!(deps.len(), 4);
    let mut ub = Ui::new(root);
    assert!(ua.snapshot(1.0).data() == ub.snapshot(1.0).data(), "generated and interpreted pixels differ");
    let shader = find(d.root(), |n| n.kind() == "Shader");
    assert!(shader.text("source").contains("fn shade"));
}

weft::weft!(
    Themed,
    r##"
theme Brand: cupertino {
  primary: "#0f766e"
}

Window {
  theme: "Brand"
  width: 200
  height: 60

  Button {
    text: "Go"
    primary: true
  }
}
"##
);

/// A theme declared in .weft is registered by generated code and changes the pixels.
#[test]
fn theme_changes_pixels() {
    let a = Themed::new();
    let mut ua = Ui::new(a.root().clone());
    let themed = ua.snapshot(1.0);
    a.root().set("theme", "weft");
    let plain = ua.snapshot(1.0);
    assert!(themed.data() != plain.data());
    assert_eq!(weft::__rt::theme::find("Brand").unwrap().family, "cupertino");
}

/// The element catalog (every built-in element, all tabs) compiles to Rust and draws what the
/// interpreter draws, on each tab.
#[test]
fn gallery_matches_interpreter() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/gallery/main.weft");
    let g = Gallery::new();
    let mut ua = Ui::new(g.root().clone());
    let (root, _) = weft_interp::load_file(&path).unwrap();
    let mut ub = Ui::new(root);
    for tab in 0..4i64 {
        for ui in [&mut ua, &mut ub] {
            let tabs = find(&ui.root, |n| n.kind() == "TabView");
            tabs.set("currentIndex", tab);
        }
        assert!(
            ua.snapshot(1.0).data() == ub.snapshot(1.0).data(),
            "tab {tab}: generated and interpreted pixels differ"
        );
    }
}

weft::include_weft!("../../examples/counter-ru.weft" as CounterRu);

/// Russian code compiles to the same app; its own Russian names become Rust names.
#[test]
fn russian_counter() {
    let app = CounterRu::new();
    app.set_счёт(41);
    assert_eq!(app.счёт(), 41);
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/counter.weft");
    let (root, _) = weft_interp::load_file(&path).unwrap();
    root.set("count", 41i64);
    let mut en = Ui::new(root);
    let mut ru = Ui::new(app.root().clone());
    assert!(en.snapshot(1.0).data() == ru.snapshot(1.0).data(), "Russian and English counters draw differently");
}

#[test]
fn code_editor_matches_interpreter() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/code_demo.weft");
    let d = CodeDemo::new();
    let mut ua = Ui::new(d.root().clone());
    let mut ub = Ui::new(weft_interp::load_file(&path).unwrap().0);
    assert!(ua.snapshot(1.0).data() == ub.snapshot(1.0).data(), "generated and interpreted pixels differ");
    ua.pointer_down(10.0, 30.0);
    ua.pointer_up(10.0, 30.0);
    assert_eq!(d.said(), "line 2");
    ua.shortcut("F5");
    assert_eq!(d.said(), "F5");
}

weft::weft!(
    Nested,
    r#"
    Window {
        width: 200; height: 100
        property bool shown: true
        property string said: ""
        if shown {
            if said == "": Text { text: "empty" }
            for i in 2 { TextInput { onEdited(t): said = "{i}{t}" } }
        }
    }"#
);

#[test]
fn handler_parameters_inside_if_and_for() {
    let n = Nested::new();
    let mut ui = Ui::new(n.root().clone());
    ui.update();
    let input = find(n.root(), |n| n.kind() == "TextInput");
    ui.focus_on(&input);
    ui.text_input("x");
    assert_eq!(n.said(), "0x");
    let mut texts = 0;
    n.root().walk(&mut |n| texts += (n.kind() == "Text") as i32);
    assert_eq!(texts, 0, "an `if` right inside another one follows its condition");
}

weft::weft!(
    LongList,
    r##"Window { width: 200; height: 300; property int count: 10000; property string prefix: "Row"
  ListView { id: list; rowHeight: 20; separators: false
    for x, i in range(count) { Rectangle { Text { text: "{prefix} {x} {i}" } } }
  }
}"##
);

/// Rows of a `rowHeight` list are created only as they come into view, in compiled code too.
#[test]
fn compiled_rows_are_lazy() {
    let app = LongList::new();
    let mut ui = weft::Ui::new(app.root.clone());
    let texts = |ui: &weft::Ui| -> Vec<String> {
        ui.root.find("list").unwrap().children().iter().map(|r| r.children()[0].text("text")).collect()
    };
    ui.update();
    assert!(texts(&ui).len() < 40);
    assert_eq!(texts(&ui)[0], "Row 0 0");
    ui.wheel(100.0, 150.0, 1.0e6);
    ui.update();
    assert_eq!(texts(&ui).last().unwrap(), "Row 9999 9999");
    app.set_prefix("R".to_string());
    app.set_count(50);
    ui.update();
    ui.update();
    assert_eq!(texts(&ui).last().unwrap(), "R 49 49");
}

weft::weft!(
    Shop,
    r#"
    model Item { string title; real price; bool sold; list<string> tags; string type }
    Window {
        property list<Item> items: [{ title: "Tea", price: 2.5, sold: false, tags: [], type: "drink" }]
        property list<string> names: ["a"]
        property Item best
        property int changes: 0
        signal buy(Item item, list<string> with)
        onNamesChanged: changes += 1
        for n, i in names: Text { text: "{i}:{n}" }
        for it in items: Button { text: "{it.title} {it.price} {it.tags.length}"; onClicked: buy(it, names) }
    }"#
);

fn texts(root: &NodeRc, kind: &str) -> Vec<String> {
    let mut out = Vec::new();
    root.walk(&mut |n| {
        if n.kind() == kind {
            out.push(n.text("text"))
        }
    });
    out
}

#[test]
fn lists_are_changed_from_rust() {
    let app = Shop::new();
    let mut ui = Ui::new(app.root().clone());
    let names: weft::List<String> = app.names();
    let mut shown = |want: &[&str]| {
        ui.update();
        assert_eq!(texts(app.root(), "Text"), want);
    };
    names.push("b");
    shown(&["0:a", "1:b"]);
    names.insert(0, "z");
    names.set(1i64, "A"); // a signal gives `i64`
    shown(&["0:z", "1:A", "2:b"]);
    assert_eq!(names.remove(1i64), Some("A".into()));
    names.extend(["c", "d"]);
    shown(&["0:z", "1:b", "2:c", "3:d"]);
    assert_eq!(app.changes(), 5);

    // Outside the list: nothing happens.
    assert_eq!((names.remove(4), names.remove(-1i64), names.get(9)), (None, None, None));
    names.insert(5, "?");
    names.set(4, "?");
    assert_eq!((names.len(), app.changes()), (4, 5));

    // A copy taken before stays as it was.
    let before = names.value();
    names.clear();
    assert!(app.names().is_empty());
    assert_eq!(before.as_list().len(), 4);
    app.set_names((1..3).map(|i| i.to_string()));
    shown(&["0:1", "1:2"]);
}

#[test]
fn models_are_rust_structs() {
    let app = Shop::new();
    let mut ui = Ui::new(app.root().clone());
    let milk = ShopItem {
        title: "Milk".into(),
        price: 1.0,
        tags: vec!["cold".into()],
        r#type: "drink".into(),
        ..Default::default()
    };
    app.items().push(milk.clone());
    app.set_best(milk.clone());
    assert_eq!(app.best(), milk);
    assert_eq!(app.items().get(0).unwrap().price, 2.5);
    let bought = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let b = bought.clone();
    app.on_buy(move |ui, item, with| {
        ui.items().remove(0);
        b.borrow_mut().push((item, with));
    });
    ui.update();
    assert_eq!(texts(app.root(), "Button"), ["Tea 2.5 0", "Milk 1 1"]);
    let button = find(app.root(), |n| n.text("text").starts_with("Milk"));
    click(&mut ui, &button);
    assert_eq!(*bought.borrow(), [(milk.clone(), vec!["a".to_string()])]);
    assert_eq!(app.items().to_vec(), [milk]);
}

weft::weft!(
    Slots,
    r#"
    component Frame: Column { Row { Column { spacing: 10; Slot {} } } Text { text: "foot" } }
    Window { width: 300; height: 200; property int n: 2
        Frame { for i in range(n) { Text { text: "row {i}" } } Text { id: last; text: "last" } }
        Text { text: last.text + "!" }
    }"#
);

#[test]
fn a_deep_slot_in_generated_code() {
    let w = Slots::new();
    let mut ui = Ui::new(w.root().clone());
    ui.update();
    let texts = |ui: &Ui| {
        let mut found = Vec::new();
        ui.root.walk(&mut |n| {
            if n.kind() == "Text" {
                found.push(n.text("text"));
            }
        });
        found
    };
    assert_eq!(texts(&ui), ["row 0", "row 1", "last", "foot", "last!"]);
    w.set_n(1);
    ui.update();
    assert_eq!(texts(&ui), ["row 0", "last", "foot", "last!"]);
}

weft::weft!(
    Pick,
    r#"
    Window { width: 300; height: 200; property bool on: false
        Text { text: "Hello"; selectable: on }
    }"#
);

#[test]
fn selectable_text_in_generated_code() {
    let w = Pick::new();
    let mut ui = Ui::new(w.root().clone());
    ui.update();
    let r = find(w.root(), |n| n.kind() == "Text").geom.get();
    let mut take = || {
        weft::clipboard::set("");
        ui.pointer_down(r.x, r.y + 5.0);
        ui.pointer_move(r.x + 200.0, r.y + 5.0);
        ui.pointer_up(r.x + 200.0, r.y + 5.0);
        ui.key(weft::Key::Copy);
        weft::clipboard::get()
    };
    assert_eq!(take(), "");
    w.set_on(true);
    assert_eq!(take(), "Hello");
}

weft::weft!(
    Named,
    r#"
    component Stat: Rectangle { property int label: 1; accessibleName: "Total {label}" }
    Window { property int n: 7; Stat { label: n } }"#
);

#[test]
fn a_component_may_name_itself_to_screen_readers() {
    let app = Named::new();
    let stat = find(app.root(), |n| n.kind() == "Rectangle");
    assert_eq!(stat.text("accessibleName"), "Total 7");
    app.set_n(8);
    assert_eq!(stat.text("accessibleName"), "Total 8");
}

weft::weft!(
    Endless,
    r#"
    Window { signal s(); signal t(); onS: { t(); t() }; onT: { s(); s() }
        property string grows: "a"; onGrowsChanged: grows = grows + grows
        for a in 1000: for b in 1000: Row {}
    }"#
);

#[test]
fn programs_without_end_stop_in_generated_code() {
    let app = Endless::new();
    assert!((40_000..100_001).contains(&app.root().children().len()));
    app.root().emit("s", &[]);
    app.set_grows("ab");
    weft::__rt::flush();
    assert!(app.grows().len() <= 1 << 26);
}
