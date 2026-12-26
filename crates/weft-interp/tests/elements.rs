//! New elements: RadioButton, Switch, ComboBox, TabView, ScrollView/ListView, TextArea, ProgressBar.

use weft_runtime::{Key, NodeRc, Ui};

fn load(src: &str) -> Ui {
    let root = weft_interp::load("test.weft", src).unwrap_or_else(|e| panic!("{e}"));
    let mut ui = Ui::new(root);
    ui.update();
    ui
}

fn by_id(ui: &Ui, id: &str) -> NodeRc {
    ui.root.find(id).unwrap_or_else(|| panic!("no `{id}`"))
}

fn click_at(ui: &mut Ui, x: f32, y: f32) {
    ui.pointer_down(x, y);
    ui.pointer_up(x, y);
    ui.update();
}

fn click(ui: &mut Ui, n: &NodeRc) {
    let r = n.geom.get();
    click_at(ui, r.x + r.w / 2.0, r.y + r.h / 2.0);
}

#[test]
fn max_lines_clamps_text_height() {
    // A long string stretched to a narrow window: maxLines:1 must be shorter than the wrapped one.
    let ui = load(
        r#"Window {
  width: 160; height: 400
  Column {
    Text { id: clamped; text: "one two three four five six seven eight nine ten eleven twelve"; maxLines: 1 }
    Text { id: full; text: "one two three four five six seven eight nine ten eleven twelve"; wrap: true }
  }
}"#,
    );
    let clamped = by_id(&ui, "clamped").geom.get();
    let full = by_id(&ui, "full").geom.get();
    assert!(clamped.h > 0.0, "clamped text has a height");
    assert!(full.h > clamped.h, "wrapped text ({}) is taller than one clamped line ({})", full.h, clamped.h);
}

#[test]
fn radio_buttons_exclude_each_other() {
    let mut ui = load(
        r#"Window {
  property string picked: "b"
  Column {
    RadioButton {
      id: a
      text: "A"
      onToggled(checked): if checked {
        picked = "a"
      }
    }
    RadioButton {
      id: b
      text: "B"
      checked: true
    }
  }
  Column {
    RadioButton {
      id: other
      text: "Other group"
      checked: true
    }
  }
}"#,
    );
    let (a, b, other) = (by_id(&ui, "a"), by_id(&ui, "b"), by_id(&ui, "other"));
    click(&mut ui, &a);
    assert!(a.get("checked").as_bool());
    assert!(!b.get("checked").as_bool());
    assert!(other.get("checked").as_bool(), "a different parent is a different group");
    assert_eq!(ui.root.get("picked").as_str(), "a");
}

#[test]
fn switch_toggles() {
    let mut ui = load("Window {\n  Switch {\n    id: s\n    text: \"Wi-Fi\"\n  }\n}");
    let s = by_id(&ui, "s");
    click(&mut ui, &s);
    assert!(s.get("checked").as_bool());
    click(&mut ui, &s);
    assert!(!s.get("checked").as_bool());
}

#[test]
fn combobox_opens_and_picks() {
    let mut ui = load(
        r#"Window {
  property string city
  ComboBox {
    id: c
    options: ["Tashkent", "Samarkand", "Bukhara"]
    onActivated(index, text): city = text
  }
}"#,
    );
    let c = by_id(&ui, "c");
    click(&mut ui, &c);
    assert!(c.get("open").as_bool());
    let r = c.geom.get();
    // Second option of the open list.
    click_at(&mut ui, r.x + 20.0, r.y + r.h + 4.0 + 4.0 + 30.0 + 15.0);
    assert!(!c.get("open").as_bool());
    assert_eq!(c.get("currentIndex").as_int(), 1);
    assert_eq!(c.text("currentText"), "Samarkand");
    assert_eq!(ui.root.get("city").as_str(), "Samarkand");
    // Keyboard: open, down, enter.
    click(&mut ui, &c);
    ui.key(Key::Down);
    ui.key(Key::Enter);
    ui.update();
    assert_eq!(c.text("currentText"), "Bukhara");
}

#[test]
fn combobox_current_index_sets_text() {
    let ui = load("Window {\n  ComboBox {\n    id: c\n    options: [\"Light\", \"Dark\"]\n    currentIndex: 1\n  }\n}");
    assert_eq!(by_id(&ui, "c").text("currentText"), "Dark");
}

#[test]
fn tabview_switches_tabs() {
    let mut ui = load(
        r#"Window {
  TabView {
    id: tabs
    grow: 1
    Tab {
      title: "One"
      Text {
        id: first
        text: "first"
      }
    }
    Tab {
      title: "Two"
      Text {
        id: second
        text: "second"
      }
    }
  }
}"#,
    );
    let tabs = by_id(&ui, "tabs");
    assert!(by_id(&ui, "first").geom.get().w > 0.0);
    let header = weft_runtime::layout::tab_rects(&tabs)[1];
    click_at(&mut ui, header.x + header.w / 2.0, header.y + header.h / 2.0);
    assert_eq!(tabs.get("currentIndex").as_int(), 1);
    let second = by_id(&ui, "second").geom.get();
    assert!(second.w > 0.0 && second.y >= tabs.geom.get().y + weft_runtime::layout::TAB_HEADER);
}

#[test]
fn listview_scrolls_and_clips_clicks() {
    let mut ui = load(
        r#"Window {
  width: 300
  height: 200
  property int clicked: -1
  ListView {
    id: list
    grow: 1
    for i in 30 {
      Button {
        text: "Item {i}"
        onClicked: clicked = i
      }
    }
  }
}"#,
    );
    let list = by_id(&ui, "list");
    assert!(list.geom.get().h <= 200.0);
    assert!(list.state.borrow().scroll_max > 0.0);
    assert!(ui.wheel(100.0, 100.0, 400.0));
    ui.update();
    assert!((list.real("scrollY") - 400.0).abs() < 0.5);
    // Scrolling far past the end stops at the end.
    ui.wheel(100.0, 100.0, 100_000.0);
    ui.update();
    assert!((list.real("scrollY") - list.state.borrow().scroll_max).abs() < 0.5);
    // Clicks go to the item now under the pointer.
    click_at(&mut ui, 100.0, 20.0);
    assert!(ui.root.get("clicked").as_int() > 20);
}

#[test]
fn textarea_newlines_and_lines() {
    let mut ui = load("Window {\n  TextArea {\n    id: t\n    text: \"ab\"\n  }\n}");
    let t = by_id(&ui, "t");
    click(&mut ui, &t);
    ui.key(Key::End);
    ui.key(Key::Enter);
    ui.text_input("cd");
    ui.key(Key::Up);
    ui.text_input("X");
    assert_eq!(t.text("text"), "abX\ncd");
}

#[test]
fn progressbar_renders_in_all_themes() {
    for theme in weft_runtime::theme::BUILTIN {
        let mut ui = load(&format!(
            "Window {{\n  theme: \"{theme}\"\n  width: 200\n  height: 40\n  ProgressBar {{\n    value: 0.5\n  }}\n}}"
        ));
        let pm = ui.snapshot(1.0);
        assert!(pm.data().chunks(4).any(|p| p[0] != p[1] || p[1] != p[2]), "{theme}: no colored pixels");
    }
}

#[test]
fn icon_draws_in_its_color() {
    let mut ui = load(
        "Window {\n  width: 40\n  height: 40\n  Icon {\n    name: \"heart\"\n    size: 32\n    color: \"#ff0000\"\n  }\n}",
    );
    let pm = ui.snapshot(2.0);
    let red = pm.pixels().iter().filter(|p| p.red() > 200 && p.green() < 60 && p.blue() < 60).count();
    assert!(red > 100, "only {red} red pixels");
}

#[test]
fn inline_svg_uses_current_color_and_size() {
    let ui = load(
        "Window {\n  Row {\n    Svg {\n      id: s\n      source: \"<svg width='30' height='10' viewBox='0 0 30 10'><rect width='30' height='10' fill='currentColor'/></svg>\"\n    }\n  }\n}",
    );
    let r = by_id(&ui, "s").geom.get();
    assert_eq!((r.w, r.h), (30.0, 10.0));
}

#[test]
fn raster_decoders() {
    // 1x1 PNG
    let png = {
        let pm = tiny_skia::Pixmap::new(1, 1).unwrap();
        pm.encode_png().unwrap()
    };
    assert!(weft_runtime::svg::decode_raster(&png).is_some());
    assert!(weft_runtime::svg::decode_raster(b"not an image").is_none());
}

#[test]
fn spacer_pushes_siblings_apart() {
    let ui = load(
        r#"Window {
  width: 300
  height: 60
  Row {
    Text { id: a; text: "L" }
    Spacer {}
    Text { id: b; text: "R" }
  }
}"#,
    );
    let a = by_id(&ui, "a").geom.get();
    let b = by_id(&ui, "b").geom.get();
    // the spacer eats the free space, so the two labels sit at opposite ends
    assert!(a.x < 20.0, "left label near the start: {}", a.x);
    assert!(b.x + b.w > 280.0, "right label near the end: {}", b.x + b.w);
}

#[test]
fn divider_is_thin_and_stretches() {
    let ui = load(
        r#"Window {
  width: 200
  height: 100
  Column {
    Divider { id: d; thickness: 2 }
  }
}"#,
    );
    let d = by_id(&ui, "d").geom.get();
    assert_eq!(d.h, 2.0, "thickness becomes the height");
    assert!(d.w > 150.0, "a horizontal divider stretches across: {}", d.w);
}

#[test]
fn on_ready_runs_once_after_build() {
    let ui = load(
        r#"Window {
  property int count: 0
  onReady: count = 42
  Text { id: t; text: "{count}" }
}"#,
    );
    assert_eq!(ui.root.get("count").as_int(), 42, "onReady ran once and set the property");
    assert_eq!(by_id(&ui, "t").text("text"), "42", "the binding reflects the new value");
}

#[test]
fn user_enum_drives_switch() {
    let mut ui = load(
        r#"enum Phase { idle running done }
Window {
  property Phase phase: idle
  Column {
    Text { id: label; text: switch(phase) {
      Phase.idle: "idle"
      Phase.running: "running"
      Phase.done: "done"
    } }
    Button { id: go; text: "go"; onClicked: phase = Phase.running }
  }
}"#,
    );
    assert_eq!(by_id(&ui, "label").text("text"), "idle");
    let go = by_id(&ui, "go");
    click(&mut ui, &go);
    assert_eq!(by_id(&ui, "label").text("text"), "running", "the enum assignment flows through switch");
}

#[test]
fn map_literal_and_index() {
    let ui = load(
        r#"Window {
  property map<int> scores: { ann: 10, bob: 7 }
  property string who: "bob"
  Column {
    Text { id: dynamic; text: "{scores[who]}" }
    Text { id: count; text: "{scores.length}" }
  }
}"#,
    );
    assert_eq!(by_id(&ui, "dynamic").text("text"), "7", "dynamic key lookup");
    assert_eq!(by_id(&ui, "count").text("text"), "2", "map length");
}

#[test]
fn model_fields_and_update() {
    let mut ui = load(
        r#"model User { string name  int age  bool admin }
Window {
  property User u: { name: "Ann", age: 30, admin: true }
  Column {
    Text { id: nm; text: "{u.name}" }
    Text { id: ag; text: "{u.age}" }
    Text { id: rl; text: u.admin ? "admin" : "user" }
    Button { id: grow; text: "+1"; onClicked: u = { name: u.name, age: u.age + 1, admin: u.admin } }
  }
}"#,
    );
    assert_eq!(by_id(&ui, "nm").text("text"), "Ann", "string field");
    assert_eq!(by_id(&ui, "ag").text("text"), "30", "int field");
    assert_eq!(by_id(&ui, "rl").text("text"), "admin", "bool field drives ternary");
    let grow = by_id(&ui, "grow");
    click(&mut ui, &grow);
    assert_eq!(by_id(&ui, "ag").text("text"), "31", "rebuilding the model updates a field");
    assert_eq!(by_id(&ui, "nm").text("text"), "Ann", "other fields are preserved");
}

#[test]
fn json_round_trip() {
    let ui = load(
        r#"model User { string name  int age  bool admin }
Window {
  property User src: { name: "Ann", age: 30, admin: true }
  property string enc: toJson(src)
  property User back: fromJson(enc)
  Column {
    Text { id: e; text: enc }
    Text { id: n; text: "{back.name}" }
    Text { id: a; text: "{back.age}" }
    Text { id: r; text: back.admin ? "admin" : "user" }
  }
}"#,
    );
    assert_eq!(by_id(&ui, "e").text("text"), r#"{"name":"Ann","age":30,"admin":true}"#, "model serializes to JSON");
    assert_eq!(by_id(&ui, "n").text("text"), "Ann", "parsed string field");
    assert_eq!(by_id(&ui, "a").text("text"), "30", "parsed int field");
    assert_eq!(by_id(&ui, "r").text("text"), "admin", "parsed bool field drives ternary");
}

#[test]
fn dialog_is_modal() {
    let mut ui = load(
        r##"Window {
  width: 300
  height: 240
  property bool open: false
  property int main: 0
  property int inside: 0
  Column {
    padding: 12
    Button { id: openbtn; text: "open"; onClicked: open = true }
    Button { id: under; text: "under"; onClicked: main = main + 1 }
  }
  Dialog {
    open: open
    Rectangle {
      width: 200
      height: 110
      color: "#ffffff"
      Column {
        padding: 16
        Button { id: ok; text: "OK"; onClicked: { inside = inside + 1; open = false } }
      }
    }
  }
}"##,
    );
    // closed: the underlying button works
    let under0 = by_id(&ui, "under");
    click(&mut ui, &under0);
    assert_eq!(ui.root.get("main").as_int(), 1, "underlying button works when the dialog is closed");

    // open the dialog
    let openbtn = by_id(&ui, "openbtn");
    click(&mut ui, &openbtn);
    assert!(ui.root.get("open").as_bool(), "dialog is open");

    // a click where the underlying button sits is swallowed by the scrim
    let under = by_id(&ui, "under");
    let r = under.geom.get();
    click_at(&mut ui, r.x + r.w / 2.0, r.y + r.h / 2.0);
    assert_eq!(ui.root.get("main").as_int(), 1, "the modal scrim blocks clicks underneath");

    // the dialog's own button is reachable and closes the dialog
    let ok = by_id(&ui, "ok");
    click(&mut ui, &ok);
    assert_eq!(ui.root.get("inside").as_int(), 1, "the dialog's button works");
    assert!(!ui.root.get("open").as_bool(), "the dialog closed");
}

#[test]
fn navigator_shows_route() {
    let mut ui = load(
        r#"Window {
  property string page: "home"
  Navigator {
    route: page
    Screen { name: "home"; Button { id: go; text: "go"; onClicked: page = "details" } }
    Screen { name: "details"; Button { id: back; text: "back"; onClicked: page = "home" } }
  }
}"#,
    );
    let shown = |ui: &Ui, id: &str| weft_runtime::layout::is_shown(&by_id(ui, id));
    // only the matching screen's content is on screen
    assert!(shown(&ui, "go"), "home screen is shown");
    assert!(!shown(&ui, "back"), "details screen is hidden");

    let go = by_id(&ui, "go");
    click(&mut ui, &go);
    assert_eq!(ui.root.text("page"), "details", "route changed");
    assert!(shown(&ui, "back"), "details screen is now shown");
    assert!(!shown(&ui, "go"), "home screen is now hidden");

    // an unknown route falls back to the first screen
    ui.root.set("page", weft_runtime::Value::str("nope"));
    ui.update();
    assert!(shown(&ui, "go"), "unknown route falls back to the first screen");
}

#[test]
fn animate_eases_property() {
    let mut ui = load(
        r#"Window {
  property real target: 0.2
  Rectangle { id: box; width: 50; height: 50; opacity: target
    animate opacity: 60 }
}"#,
    );
    let box_ = by_id(&ui, "box");
    // settled at the initial value
    assert!((box_.anim_value("opacity").as_real() - 0.2).abs() < 0.001, "starts at the initial value");

    // change the target: the first read right after is still near the old value (tween just began)
    ui.root.set("target", weft_runtime::Value::Real(1.0));
    ui.update();
    let just_after = box_.anim_value("opacity").as_real();
    assert!(just_after < 0.6, "right after the change the value is still near the start, got {just_after}");

    // after the duration it reaches the target
    std::thread::sleep(std::time::Duration::from_millis(90));
    let settled = box_.anim_value("opacity").as_real();
    assert!((settled - 1.0).abs() < 0.001, "after the duration it reaches the target, got {settled}");
}

/// The children of an instance go where the component says, however deep.
#[test]
fn a_slot_may_be_deep_inside_a_component() {
    let src = "component Box1: Column {
      Rectangle { height: 20 }
      Row { Rectangle { width: 30 }\n Column { spacing: 10\n Slot {} } }
      Rectangle { height: 5 }
    }
    component Page: Box1 { Text { text: \"of the page\" } }
    component Outer: Column { Box1 { Text { text: \"first\" }\n Slot {} } }
    Window { width: 300; height: 400; property int n: 2
      Box1 { spacing: 3; for i in range(n): Text { text: \"row {i}\" }\n Text { id: last; text: \"last {parent.spacing}\" } }
      Page { Text { text: \"of the instance\" } }
      Outer { Text { text: \"second\" } }
      Box1 {}
      Text { text: last.text }
    }";
    let mut ui = Ui::new(weft_interp::load("t", src).unwrap());
    ui.update();
    let words = |ui: &Ui, i: usize| {
        let mut found = Vec::new();
        ui.root.children()[i].walk(&mut |n| {
            if n.kind() == "Text" {
                found.push((n.text("text"), n.geom.get().x));
            }
        });
        found
    };
    let at30 = |t: &[&str]| t.iter().map(|t| (t.to_string(), 30.0)).collect::<Vec<_>>();
    assert_eq!(words(&ui, 0), at30(&["row 0", "row 1", "last 3"]));
    assert_eq!(words(&ui, 1), at30(&["of the page", "of the instance"]));
    assert_eq!(words(&ui, 2), at30(&["first", "second"]));
    assert_eq!(words(&ui, 3), []);
    ui.root.set("n", 3i64);
    ui.update();
    assert_eq!(words(&ui, 0).len(), 4);

    for block in ["if true { Slot {} }", "for i in range(2) { Column { Slot {} } }"] {
        let src = format!("component Bad: Column {{ {block} }}\n Window {{ Bad {{ Text {{}} }} }}");
        assert!(weft_interp::load("t", &src).err().unwrap().contains("`Slot` cannot be inside"));
    }
}

/// Kept apart from `label`, a name that many components give to a property of their own.
#[test]
fn a_component_may_name_itself_to_screen_readers() {
    let src = "component Stat: Rectangle { property int label: 1; accessibleName: \"Total {label}\"\n Text { text: \"{label}\" } }
    Window { Stat { id: stat; label: 7 } }";
    let mut ui = Ui::new(weft_interp::load("t", src).unwrap());
    ui.update();
    let stat = by_id(&ui, "stat");
    assert_eq!(stat.text("accessibleName"), "Total 7");
    stat.set("label", 8i64);
    ui.update();
    assert_eq!(stat.text("accessibleName"), "Total 8");
    let e = weft_interp::load("t", "Window { Row { accessibleName: \"a\" } }").err().unwrap();
    assert!(e.contains("`Row` has no property `accessibleName`"), "{e}");
}
