//! Broken source gives an error message, never a panic. Source spoiled at random is in
//! `weft-interp/tests/broken.rs`.

/// Very deep code is refused with a message; what is accepted fits in the stack.
#[test]
fn deep_source_does_not_overflow_the_stack() {
    let value = |v: String| format!("Window {{\n  width: {v}\n}}\n");
    let shapes: [(&str, &dyn Fn(usize) -> String); 9] = [
        ("brackets", &|n| value(format!("{}1{}", "(".repeat(n), ")".repeat(n)))),
        ("minus", &|n| value(format!("{}1", "-".repeat(n)))),
        ("sum", &|n| value(format!("{}1", "1+".repeat(n)))),
        ("choice", &|n| value(format!("{}1", "true ? 1 : ".repeat(n)))),
        ("list", &|n| value(format!("{}{}", "[".repeat(n), "]".repeat(n)))),
        ("text", &|n| value(format!("{}1{}", "\"{".repeat(n), "}\"".repeat(n)))),
        ("elements", &|n| format!("Window {{\n{}{}}}\n", "Row {\n".repeat(n), "}\n".repeat(n))),
        ("if", &|n| format!("Window {{\n{}{}}}\n", "if true {\n".repeat(n), "}\n".repeat(n))),
        ("else if", &|n| format!("Window {{\nonResized: {{\n{}{{}}\n}}\n}}\n", "if true {} else ".repeat(n))),
    ];
    for (name, source) in shapes {
        for n in [20, 60, 5000] {
            let r = weft_codegen::generate_str("App", "app.weft", &source(n));
            if name != "text" && name != "list" && name != "else if" && n == 20 {
                assert!(r.is_ok(), "{name}: {}", r.unwrap_err());
            }
            if n == 5000 {
                let e = r.unwrap_err();
                assert!(e.contains("levels deep") || name == "text", "{name}: {}", &e[..e.len().min(500)]);
            }
        }
    }
}

/// `{` and `}` of a text that is known now are not those of `format!`.
#[test]
fn braces_in_a_constant_text() {
    let code = weft_codegen::generate_str("App", "app.weft", r##"Window { title: "a\{x\}" + "b" }"##).unwrap();
    assert!(code.contains(r#""a{x}b""#), "{code}");
}
