use weft_compiler::ir::*;
use weft_compiler::{SourceFile, compile_str};

fn ok(src: &str) -> Program {
    compile_str(src).unwrap_or_else(|d| panic!("{}", SourceFile::new("t.weft", src).render(&d)))
}

fn err(src: &str) -> String {
    let d = compile_str(src).expect_err("expected an error");
    SourceFile::new("t.weft", src).render(&d)
}

#[test]
fn examples_compile() {
    for name in ["counter", "game"] {
        let path = format!("{}/../../examples/{name}.weft", env!("CARGO_MANIFEST_DIR"));
        let src = std::fs::read_to_string(&path).unwrap();
        let p = ok(&src);
        insta::assert_debug_snapshot!(format!("ir_{name}"), p);
    }
}

#[test]
fn names_resolve_to_root_properties() {
    let p = ok("Window { property int count: 2\n Column { Text { text: \"n={count}\" } } }");
    let text = p.nodes.iter().find(|n| n.kind == "Text").unwrap();
    let (name, e) = &text.bindings[0];
    assert_eq!(name, "text");
    assert!(matches!(e, Expr::Concat(parts) if parts.contains(&Expr::Prop(0, "count".into()))));
}

#[test]
fn coercions() {
    let p = ok("Rectangle { width: 10; color: \"#f00\"; opacity: 1 / 2 }");
    let b = &p.nodes[0].bindings;
    assert_eq!(b[0].1, Expr::Const(Const::Real(10.0)));
    assert_eq!(b[1].1, Expr::Const(Const::Color(0xff0000ff)));
    assert!(matches!(b[2].1, Expr::Binary(BinOp::Div, T::Real, ..)));
}

#[test]
fn enums_and_components() {
    let p = ok(r#"
        component Card: Rectangle { property string title: "x"; radius: 4; Text { text: title } }
        Column { align: center; Card { title: "A"; radius: 8 } Card {} }"#);
    let cards: Vec<&Node> = p.nodes.iter().filter(|n| n.written_as == "Card").collect();
    assert_eq!(cards.len(), 2);
    // instance overrides component body binding
    let radius = cards[0].bindings.iter().filter(|(n, _)| n == "radius").collect::<Vec<_>>();
    assert_eq!(radius.len(), 1);
    assert_eq!(radius[0].1, Expr::Const(Const::Real(8.0)));
    assert_eq!(p.nodes[0].bindings[0].1, Expr::Const(Const::Enum("center")));
}

#[test]
fn handlers_and_signals() {
    let p = ok(r#"
        Window { id: root; property int n; signal reset()
          onNChanged: reset()
          TextInput { onEdited(t): { if t.length > 3 { root.n = t.length } else { reset() } } }
          Button { onClicked: n += 1 } }"#);
    let input = p.nodes.iter().find(|n| n.kind == "TextInput").unwrap();
    assert_eq!(input.handlers[0].signal, "edited");
    assert_eq!(p.nodes[0].handlers[0].signal, "nChanged");
}

#[test]
fn for_and_if() {
    let p = ok(r#"Column { property list<string> names: ["a", "b"]
        for name, i in names { Text { text: "{i}: {name}" } }
        if names.length > 1 { Text { text: "many" } } }"#);
    assert!(matches!(p.nodes[0].children[0], Child::For { index: Some(_), .. }));
    assert!(matches!(p.nodes[0].children[1], Child::If { .. }));
}

#[test]
fn for_with_filter() {
    let p = ok(r#"Column { property list<int> xs: [1, 2, 3]
        for x in xs if x > 1 { Text { text: "{x}" } } }"#);
    assert!(matches!(p.nodes[0].children[0], Child::For { filter: Some(_), .. }));
}

#[test]
fn for_filter_must_be_bool() {
    // A non-boolean filter is rejected (the condition must be a bool).
    let e = err(r#"Column { property list<int> xs: [1]
        for x in xs if x { Text { text: "{x}" } } }"#);
    assert!(e.contains("bool"), "got: {e}");
}

#[test]
fn json_object_literal() {
    // `Json { … }` and nested `{ … }` build a JSON string via Concat; dynamic values are spliced.
    let p = ok(
        "Window { property string who: \"Ali\"\n property int age: 2\n Text { text: Json { name: who, age: age, active: true, tags: [1, 2], meta: { ok: true } } } }",
    );
    let text = p.nodes.iter().find(|n| n.kind == "Text").unwrap();
    let (_, e) = &text.bindings[0];
    let Expr::Concat(parts) = e else { panic!("expected Concat, got {e:?}") };
    let lit: String = parts
        .iter()
        .map(|p| match p {
            Expr::Const(Const::Str(s)) => s.clone(),
            Expr::Const(Const::Int(n)) => n.to_string(),
            Expr::Const(Const::Bool(b)) => b.to_string(),
            Expr::Prop(_, name) => format!("<{name}>"),
            other => format!("{other:?}"),
        })
        .collect();
    assert_eq!(lit, "{\"name\":\"<who>\",\"age\":<age>,\"active\":true,\"tags\":[1,2],\"meta\":{\"ok\":true}}");
    // A constant string value is escaped at compile time.
    let q = ok("Text { text: Json { s: \"a\\\"b\" } }");
    let t = q.nodes.iter().find(|n| n.kind == "Text").unwrap();
    let Expr::Concat(parts) = &t.bindings[0].1 else { panic!() };
    let s: String =
        parts.iter().filter_map(|p| if let Expr::Const(Const::Str(s)) = p { Some(s.as_str()) } else { None }).collect();
    assert_eq!(s, "{\"s\":\"a\\\"b\"}");
}

#[test]
fn switch_and_colon_if() {
    // `switch` lowers to a ternary chain; a bare key on a string scrutinee is that string.
    let p = ok(r#"Window { property string k: "warning"
        Text { text: switch(k) { error: "e", warning: "w", else: "o" } } }"#);
    let text = p.nodes.iter().find(|n| n.kind == "Text").unwrap();
    let Expr::Ternary(c, a, b) = &text.bindings[0].1 else { panic!("expected Ternary, got {:?}", text.bindings[0].1) };
    assert!(matches!(**c, Expr::Binary(BinOp::Eq, T::String, ..)));
    assert_eq!(**a, Expr::Const(Const::Str("e".into())));
    assert!(matches!(**b, Expr::Ternary(..))); // the rest of the chain

    // `if cond: <one child>` is the single-child shortcut and makes a conditional child.
    let q = ok(r#"Column { property string d: "x"
        if d != "": Text { text: d } }"#);
    assert!(matches!(q.nodes[0].children[0], Child::If { .. }));

    // An enum scrutinee without `else:` must cover every case.
    assert!(err("Column { align: switch(justify) { start: start, center: center } }").contains("does not cover"));
    // A non-enum switch without `else:` is rejected.
    assert!(err("Window { property int n\n Text { text: switch(n) { 0: \"z\" } } }").contains("`else:`"));
}

#[test]
fn colors() {
    // `#rgb` / `#rrggbbaa` literals and `Color.red` all lower to a Const::Color.
    let p = ok("Rectangle { color: #0AB; border.color: #00AABBCC }");
    assert_eq!(p.nodes[0].bindings[0].1, Expr::Const(Const::Color(0x00aabbff)));
    assert_eq!(p.nodes[0].bindings[1].1, Expr::Const(Const::Color(0x00aabbcc)));
    let q = ok("Rectangle { color: Color.red }");
    assert!(matches!(q.nodes[0].bindings[0].1, Expr::Const(Const::Color(_))));
    // per-corner radii are valid properties on Rectangle
    ok("Rectangle { radius: 10\n radius.topLeft: 24\n radius.bottomRight: 0 }");
    // A color in a `Json { }` serializes as its `"#rrggbbaa"` string.
    let j = ok("Text { text: Json { bg: #0AB } }");
    let Expr::Concat(parts) = &j.nodes.iter().find(|n| n.kind == "Text").unwrap().bindings[0].1 else { panic!() };
    let s: String =
        parts.iter().filter_map(|p| if let Expr::Const(Const::Str(s)) = p { Some(s.as_str()) } else { None }).collect();
    assert_eq!(s, "{\"bg\":\"#00aabbff\"}");
}

#[test]
fn maps() {
    // a `map<int>` literal, index by string key, and `.length`
    let p = ok(r#"Window {
      property map<int> scores: { ann: 10, bob: 7 }
      property int a: scores["ann"]
      property int n: scores.length
      Text { text: "{a} {n}" } }"#);
    let win = &p.nodes[p.root];
    let scores = win.bindings.iter().find(|(n, _)| n == "scores").unwrap();
    let Expr::Map(pairs) = &scores.1 else { panic!("map literal lowers to Expr::Map: {:?}", scores.1) };
    assert_eq!(pairs.len(), 2);
    assert_eq!(pairs[0].0, "ann");
    let a = win.bindings.iter().find(|(n, _)| n == "a").unwrap();
    assert!(matches!(&a.1, Expr::Index(_, _)), "map index lowers to Expr::Index");

    // the value type comes out of an index: a `map<color>` value is not an int
    assert!(err("Window { property map<color> m: { a: \"#fff\" }\n property int num: m[\"a\"] }").contains("color"));
    // a value of the wrong type in the literal is caught
    assert!(err("Window { property map<int> m: { a: \"x\" } }").contains("int"));
    // a duplicate key is caught
    assert!(err("Window { property map<int> m: { a: 1, a: 2 } }").contains("twice"));
    // indexing a non-container is an error
    assert!(err("Window { property int n: 5\n property int num: n[\"a\"] }").contains("cannot index"));
}

#[test]
fn user_enums() {
    // an enum is usable as a property type, as `Name.variant`, and with bare keys in switch
    let p = ok("enum Status { todo doing done }\n\
      Window { property Status s: doing\n\
        Text { text: switch(s) {\n\
          Status.todo: \"T\"\n\
          doing: \"D\"\n\
          done: \"N\"\n\
        } } }");
    let win = &p.nodes[p.root];
    let sb = win.bindings.iter().find(|(n, _)| n == "s").unwrap();
    assert_eq!(sb.1, Expr::Const(Const::Enum("doing")), "default resolves to the enum variant");

    // unknown variant is an error
    assert!(err("enum E { a b }\n Window { property E dir: a\n Text { text: \"{E.z}\" } }").contains("no variant `z`"));
    // a non-exhaustive switch over an enum is caught
    assert!(
        err("enum E { a b }\n Window { property E dir: a\n Text { text: switch(dir) { a: \"a\" } } }")
            .contains("does not cover: b")
    );
    // duplicate enum is an error
    assert!(err("enum E { a }\n enum E { b }\n Window { Text { text: \"x\" } }").contains("declared twice"));
}

#[test]
fn models() {
    // a model is a property type; its literal lowers to a map, and field access to an index
    let p = ok(r#"model User { string name  int age  bool admin }
      Window {
        property User u: { name: "Ann", age: 30, admin: true }
        Text { text: "{u.name} {u.age}" } }"#);
    let win = &p.nodes[p.root];
    let ub = win.bindings.iter().find(|(n, _)| n == "u").unwrap();
    let Expr::Map(pairs) = &ub.1 else { panic!("model literal lowers to Expr::Map: {:?}", ub.1) };
    assert_eq!(pairs.len(), 3);
    // fields are ordered by the model declaration, not the literal
    assert_eq!(pairs[0].0, "name");
    assert_eq!(pairs[2].0, "admin");
    let text = p.nodes.iter().find(|n| n.kind == "Text").unwrap();
    let tb = text.bindings.iter().find(|(n, _)| n == "text").unwrap();
    // `u.name` became an index into the model's map
    let Expr::Concat(parts) = &tb.1 else { panic!("text is a concat") };
    assert!(parts.iter().any(|e| matches!(e, Expr::Index(_, _))), "field access lowers to Expr::Index");

    // the field's declared type comes out: `u.age` is an int, not assignable to a color
    assert!(
        err("model U { int age } Window { property U u: { age: 1 }\n Rectangle { color: u.age } }").contains("age")
            || err("model U { int age } Window { property U u: { age: 1 }\n Rectangle { color: u.age } }")
                .contains("int")
    );
    // an unknown field in the literal is caught
    assert!(err("model U { string name } Window { property U u: { name: \"a\", bad: 1 } }").contains("no field `bad`"));
    // a missing field is caught
    assert!(
        err("model U { string name  int age } Window { property U u: { name: \"a\" } }")
            .contains("missing field `age`")
    );
    // reading an unknown field is caught
    assert!(
        err("model U { string name } Window { property U u: { name: \"a\" }\n Text { text: u.age } }")
            .contains("no field `age`")
    );
    // a duplicate field in the declaration is caught
    assert!(err("model U { int a  int a } Window { Text { text: \"x\" } }").contains("listed twice"));
    // a model and an enum cannot share a name
    assert!(err("enum U { a } model U { int x } Window { Text { text: \"x\" } }").contains("declared twice"));
}

#[test]
fn json_functions() {
    // toJson takes any value and gives a string; fromJson is typed by its context
    let p = ok(r#"model User { string name  int age }
      Window {
        property User u: { name: "Ann", age: 30 }
        property string s: toJson(u)
        property User back: fromJson(s)
        Text { text: "{back.name} {s}" } }"#);
    let win = &p.nodes[p.root];
    let s = win.bindings.iter().find(|(n, _)| n == "s").unwrap();
    assert!(matches!(&s.1, Expr::Call("toJson", _)), "toJson lowers to a call");
    let back = win.bindings.iter().find(|(n, _)| n == "back").unwrap();
    assert!(matches!(&back.1, Expr::Call("fromJson", _)), "fromJson lowers to a call");

    // fromJson into a map is fine too
    let pm = ok("Window { property string s: \"x\"\n property map<int> m: fromJson(s) }");
    let mb = pm.nodes[pm.root].bindings.iter().find(|(n, _)| n == "m").unwrap();
    assert!(matches!(&mb.1, Expr::Call("fromJson", _)), "fromJson into a map");
    // fromJson without a model/map/list context is an error
    assert!(err("Window { property string s: \"x\"\n property string b: fromJson(s) }").contains("typed context"));
    // toJson takes exactly one argument
    assert!(err("Window { property string s: toJson() }").contains("1 argument"));
}

#[test]
fn dialog_open_and_custom_read_only_names() {
    // a Dialog's `open` can be bound and assigned, even though `open` is a built-in output elsewhere
    let p = ok(
        "Window { property bool show: false\n Dialog { open: show } Button { text: \"x\"; onClicked: show = true } }",
    );
    let dlg = p.nodes.iter().find(|n| n.kind == "Dialog").unwrap();
    assert!(dlg.bindings.iter().any(|(n, _)| n == "open"), "Dialog.open is bound");

    // a ComboBox's `open` stays read-only
    assert!(
        err("Window { ComboBox { id: c; options: [\"a\"] } Button { text: \"x\"; onClicked: c.open = true } }")
            .contains("read-only")
    );
    // the same through an id: a Dialog and a FileDialog can be opened, their results only read
    ok("Window { Dialog { id: d } Button { onClicked: d.open = true } }");
    ok("Window { FileDialog { id: d; open: false } Button { onClicked: d.open = true } }");
    assert!(err("Window { FileDialog { id: d } Button { onClicked: d.path = \"x\" } }").contains("read-only"));
    assert!(err("Window { FileDialog { path: \"x\" } }").contains("read-only"));
    // a user's own property named like a built-in output (here `checked`, an output on Checkbox but
    // not a common prop) is writable on an element that has no such built-in output
    assert!(
        ok("Window { property bool checked: false\n Button { text: \"x\"; onClicked: checked = true } }").nodes[0]
            .bindings
            .iter()
            .any(|(n, _)| n == "checked")
    );
}

#[test]
fn animate_transitions() {
    // `animate prop: ms` records the transition on the node, with a default `linear` easing
    let p = ok("Rectangle { opacity: 1\n color: \"#fff\"\n animate opacity: 200\n animate color: 150 easeOut }");
    let rect = &p.nodes[0];
    assert_eq!(
        rect.animations,
        vec![("opacity".to_string(), 200, "linear".to_string()), ("color".to_string(), 150, "easeOut".to_string())]
    );

    // only visual, non-layout props can be animated
    assert!(err("Rectangle { width: 10\n animate width: 200 }").contains("cannot be animated"));

    // an unknown easing name is rejected
    assert!(err("Rectangle { opacity: 1\n animate opacity: 200 wobble }").contains("unknown easing"));
    // the duration must be a constant
    assert!(
        err("Window { property int d: 200\n Rectangle { opacity: 1\n animate opacity: d } }")
            .contains("constant duration")
    );
    // and positive
    assert!(err("Rectangle { opacity: 1\n animate opacity: 0 }").contains("greater than zero"));
}

#[test]
fn on_ready_lifecycle() {
    // onReady is accepted on any element and lowers to a `ready` handler
    let p = ok("Window { property int n: 0\n onReady: n = 7\n Column { onReady: n = 8 } }");
    let win = &p.nodes[p.root];
    assert!(win.handlers.iter().any(|h| h.signal == "ready"), "Window has a ready handler");
    let col = p.nodes.iter().find(|nd| nd.kind == "Column").unwrap();
    assert!(col.handlers.iter().any(|h| h.signal == "ready"), "a child element can have onReady too");
    // onReady takes no parameters
    assert!(err("Window { onReady(x): {} }").contains("parameter"));
}

#[test]
fn string_and_math_builtins() {
    // string functions return strings; `contains` returns a bool; `fixed` a string
    let p = ok(r#"Window { property string s: "Hi"
      Text { text: "{upper(s)} {trim(s)} {fixed(1.5, 2)}" }
      Checkbox { checked: contains(s, "H") } }"#);
    let text = p.nodes.iter().find(|n| n.kind == "Text").unwrap();
    let Expr::Concat(parts) = &text.bindings[0].1 else { panic!() };
    for name in ["upper", "trim", "fixed"] {
        assert!(parts.iter().any(|e| matches!(e, Expr::Call(n, _) if *n == name)), "missing {name}");
    }
    let cb = p.nodes.iter().find(|n| n.kind == "Checkbox").unwrap();
    assert!(matches!(&cb.bindings[0].1, Expr::Call("contains", _)));
    // new math functions typecheck
    ok("Window { property real a: pow(2, 8)\n property real b: clamp(5, 0, 3)\n property real c: lerp(0, 10, 0.5) }");
    // color functions return a color
    let p = ok("Rectangle { color: lighten(#3b82f6, 0.2) }");
    assert!(matches!(&p.nodes[0].bindings[0].1, Expr::Call("lighten", _)));
    ok("Rectangle { color: darken(#3b82f6, 0.2) }");
    ok("Rectangle { color: alpha(#3b82f6, 0.5) }");
    ok("Rectangle { color: mix(#3b82f6, #ef4444, 0.5) }");
    // a color function given a non-color first argument is rejected
    assert!(err("Rectangle { color: lighten(5, 0.2) }").contains("expected"));
    // wrong arity is caught
    assert!(err("Checkbox { checked: contains(\"a\") }").contains("argument"));
}

#[test]
fn debug_constructs() {
    use weft_compiler::ir::Child;
    // `Debug { … }` lowers to `if __debug { children } else { }`.
    let p = ok("Window { property int n: 3\n Debug { Text { text: \"n={n}\" } } }");
    let win = &p.nodes[p.root];
    let dbg = win.children.iter().find_map(|c| match c {
        Child::If { cond: Expr::Call("__debug", _), then, .. } => Some(then),
        _ => None,
    });
    let then = dbg.expect("Debug lowers to an `if __debug` child");
    assert_eq!(then.len(), 1, "the Debug body renders its children");
    assert!(matches!(then[0], Child::Node(_)));

    // `Assert { cond[, msg] }` lowers to `if assert(cond, msg) { } else { }` — renders nothing.
    let q = ok("Window { property int n: 1\n Assert { n > 0 } }");
    let win = &q.nodes[q.root];
    let a = win.children.iter().find_map(|c| match c {
        Child::If { cond: Expr::Call("assert", args), then, otherwise } => Some((args, then, otherwise)),
        _ => None,
    });
    let (args, then, otherwise) = a.expect("Assert lowers to an `if assert(..)` child");
    assert_eq!(args.len(), 2, "assert carries (cond, msg)");
    assert!(then.is_empty() && otherwise.is_empty(), "Assert renders nothing");
    // the default message is the source text of the condition
    assert_eq!(args[1], Expr::Const(Const::Str("n > 0".into())));

    // an explicit message is used when given
    let r = ok("Window { property int n: 1\n Assert { n > 0, \"n must be positive\" } }");
    let win = &r.nodes[r.root];
    let msg = win.children.iter().find_map(|c| match c {
        Child::If { cond: Expr::Call("assert", args), .. } => Some(args[1].clone()),
        _ => None,
    });
    assert_eq!(msg, Some(Expr::Const(Const::Str("n must be positive".into()))));

    // `print` / `log` are diagnostics builtins (void); `dbg(x)` prints and returns x.
    ok("Button { onClicked: { print(\"x\"); log(\"y\") } }");
    let d = ok("Window { property int n: dbg(21 * 2) }");
    let win = &d.nodes[d.root];
    assert!(win.bindings.iter().any(|(k, e)| k == "n" && matches!(e, Expr::Call("dbg", _))), "dbg keeps its arg");
}

#[test]
fn errors() {
    insta::assert_snapshot!("unknown_element", err("Window { Buton {} }"));
    insta::assert_snapshot!("unknown_prop", err("Text { txt: \"a\" }"));
    insta::assert_snapshot!("type_mismatch", err("Text { text: \"a\"; wrap: 3 }"));
    insta::assert_snapshot!("unknown_name", err("Window { property int count\n Text { text: \"{cout}\" } }"));
    insta::assert_snapshot!("bad_enum", err("Column { align: middle }"));
    insta::assert_snapshot!("bad_handler", err("Text { onClicked: log(\"x\") }"));
    insta::assert_snapshot!("read_only", err("Button { onClicked: hovered = true }"));
    insta::assert_snapshot!("leaf_children", err("Text { Rectangle {} }"));
    insta::assert_snapshot!("recursive_component", err("component A: Rectangle { A {} }\nA {}"));
    insta::assert_snapshot!("twice", err("Text { text: \"a\"; text: \"b\" }"));
    insta::assert_snapshot!("bad_color", err("Rectangle { color: \"redd\" }"));
    insta::assert_snapshot!("id_in_block", err("Column { if true { Text { id: t } }\n Text { text: t.text } }"));
    insta::assert_snapshot!(
        "component_encapsulation",
        err("component C: Rectangle { Text { text: secret } }\nWindow { property string secret; C {} }")
    );
}

#[test]
fn hints() {
    for (src, hint) in [
        ("Text { size: 20 }", "(did you mean `font.size`?)"),
        ("Text { text: Hello }", "; text is written in quotes: \"Hello\""),
        ("Window { width: \"300\" }", "; write it without quotes"),
        ("Window { property integer n }", "; the built-in types are `int`, `real`"),
    ] {
        let e = err(src);
        assert!(e.contains(hint), "{e}");
    }
}

/// A few lines can ask for more than any computer has: an error with its place, and soon.
#[test]
fn programs_without_end_are_refused() {
    let chain = |name: &str, n: usize, one: &dyn Fn(usize) -> String| -> String {
        (1..n).map(|i| format!("component {name}{i}: Row {{ {} }}\n", one(i - 1))).collect()
    };
    // Each component twice in the next one.
    let many = format!(
        "component A0: Row {{}}\n{}Window {{ A39 {{}} }}",
        chain("A", 40, &|i| format!("A{i} {{}}; A{i} {{}}"))
    );
    let e = err(&many);
    assert!(e.contains("more than 100000 elements") && e.contains("t.weft:"), "{e}");
    let deep = format!("component A0: Row {{}}\n{}Window {{ A299 {{}} }}", chain("A", 300, &|i| format!("A{i} {{}}")));
    assert!(err(&deep).contains("more than 80 levels deep"), "{}", err(&deep));

    let models: String = (1..40).map(|i| format!("model M{i} {{ M{0} a  M{0} b }}\n", i - 1)).collect();
    let e = err(&format!("model M0 {{ int a }}\n{models}Window {{ property M39 m }}"));
    assert!(e.contains("more than 1000 fields"), "{e}");

    let switch = (0..30).fold("1".to_string(), |v, _| format!("switch({v}) {{ 1: 1, 2: 2, else: 3 }}"));
    let e = err(&format!("Window {{ property int n: {switch} }}"));
    assert!(e.contains("too large"), "{e}");
    let keys: String = (0..300).map(|i| format!("{i}: {i}, ")).collect();
    let e = err(&format!("Window {{ property int n: 5; property int m: switch(n) {{ {keys} else: 0 }} }}"));
    assert!(e.contains("more than 200 keys"), "{e}");

    let e = err(
        "Window { property int a: 1; property int b: 2\n Slider { id: s; value <=> t.value }\n Slider { id: t; value <=> s.value } }",
    );
    assert!(e.contains("back to the same property"), "{e}");
    let e = err("component A: Row { A {} }\nWindow { A {} }");
    assert!(e.contains("t.weft:1:"), "{e}");
    let e = err(&format!("Window {{ {}: 1 }}", "title".repeat(20_000)));
    assert!(e.contains("no property"), "{}", &e[..200]);
}

#[test]
fn a_call_on_a_value_is_an_error() {
    for v in ["true", "1", "(1 + 2)", "[1]", "\"a\"", "len(\"a\")"] {
        let e = err(&format!("Button {{ onClicked: {v}.search() }}"));
        assert!(e.contains("t.weft:1:"), "{e}");
    }
}
