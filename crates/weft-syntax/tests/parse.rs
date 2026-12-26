use weft_syntax::ast::*;
use weft_syntax::{SourceFile, parse, parser::parse_expr};

fn err(src: &str) -> String {
    let d = parse(src).expect_err("expected a parse error");
    SourceFile::new("test.weft", src).render(&d)
}

#[test]
fn examples_parse() {
    for name in ["counter", "game"] {
        let path = format!("{}/../../examples/{name}.weft", env!("CARGO_MANIFEST_DIR"));
        let src = std::fs::read_to_string(&path).unwrap();
        match parse(&src) {
            Ok(doc) => insta::assert_debug_snapshot!(format!("example_{name}"), doc),
            Err(d) => panic!("{}", SourceFile::new(&path, &src).render(&d)),
        }
    }
}

/// `for … :` and `if … :` take a single element as a brace-free body, equivalent to wrapping it
/// in `{ }`.
#[test]
fn colon_shorthand_for_single_child() {
    fn body_kinds(src: &str) -> Vec<String> {
        let doc = parse(src).unwrap_or_else(|_| panic!("parse failed: {src}"));
        let col = match &doc.root.as_ref().unwrap().members[0] {
            Member::Child(c) => c,
            _ => panic!("expected a Column child"),
        };
        col.members
            .iter()
            .map(|m| match m {
                Member::For { body, .. } | Member::If { then: body, .. } => match &body[0] {
                    Member::Child(e) => {
                        format!("{}:{}", if matches!(m, Member::For { .. }) { "for" } else { "if" }, e.kind.name)
                    }
                    _ => panic!("body is not a single element"),
                },
                _ => panic!("expected for/if"),
            })
            .collect()
    }
    let colon = r#"Window { Column {
        for item in items: Text { text: item }
        if ok: Rectangle { }
    } }"#;
    let braces = r#"Window { Column {
        for item in items { Text { text: item } }
        if ok { Rectangle { } }
    } }"#;
    assert_eq!(body_kinds(colon), vec!["for:Text", "if:Rectangle"]);
    assert_eq!(body_kinds(colon), body_kinds(braces), "colon form matches braces");
}

#[test]
fn precedence() {
    let e = parse_expr("1 + 2 * 3 == 7 && !a || b ? x : y").unwrap();
    let ExprKind::Ternary(c, _, _) = e.kind else { panic!() };
    let ExprKind::Binary(BinOp::Or, l, _) = c.kind else { panic!() };
    let ExprKind::Binary(BinOp::And, eq, _) = l.kind else { panic!() };
    let ExprKind::Binary(BinOp::Eq, sum, _) = eq.kind else { panic!() };
    let ExprKind::Binary(BinOp::Add, _, mul) = sum.kind else { panic!() };
    assert!(matches!(mul.kind, ExprKind::Binary(BinOp::Mul, _, _)));
}

#[test]
fn string_interpolation() {
    let e = parse_expr(r#""a {x + 1} b \{c}""#).unwrap();
    let ExprKind::Str(parts) = e.kind else { panic!() };
    assert_eq!(parts.len(), 3);
    assert_eq!(parts[0], StrPart::Text("a ".into()));
    assert!(matches!(&parts[1], StrPart::Expr(Expr { kind: ExprKind::Binary(BinOp::Add, ..), .. })));
    assert_eq!(parts[2], StrPart::Text(" b {c}".into()));
}

#[test]
fn colors() {
    let c = |s| match parse_expr(s).unwrap().kind {
        ExprKind::Color(v) => v,
        _ => panic!(),
    };
    assert_eq!(c("#d33"), 0xdd3333ff);
    assert_eq!(c("#11223344"), 0x11223344);
    assert_eq!(c("#abcdef"), 0xabcdefff);
}

#[test]
fn newline_ends_expression() {
    let doc = parse("Row {\n  width: 10\n  -5\n}").map(|_| ()).unwrap_err();
    assert!(doc.message.contains("expected"), "{}", doc.message);
    let ok = parse("Row {\n  width: 10 +\n 5\n  height: 2 }").unwrap();
    assert_eq!(ok.root.unwrap().members.len(), 2);
}

#[test]
fn members_kinds() {
    let src = r#"
    Column {
        id: col
        property list<string> names: ["a", "b"]
        signal picked(int index, string name)
        font.size: 12; spacing: 4
        value <=> col.spacing
        onPicked(index, name): {
            if index > 0 { spacing = index } else { spacing += 1 }
            log("picked {name}")
        }
        for name, i in names { Text { text: name } }
        if spacing > 3 { Text {} } else if spacing > 1 { Rectangle {} } else { }
    }"#;
    let doc = parse(src).unwrap();
    let m = &doc.root.unwrap().members;
    assert!(matches!(m[0], Member::Id(_)));
    assert!(matches!(&m[1], Member::PropertyDecl { ty: Type::List(_), .. }));
    assert!(matches!(&m[2], Member::SignalDecl { params, .. } if params.len() == 2));
    assert!(matches!(&m[3], Member::Binding { path, .. } if path.len() == 2));
    assert!(matches!(&m[5], Member::TwoWay { .. }));
    assert!(matches!(&m[6], Member::Handler { params, body, .. } if params.len() == 2 && body.len() == 2));
    assert!(matches!(&m[7], Member::For { index: Some(_), .. }));
    assert!(matches!(&m[8], Member::If { otherwise, .. } if otherwise.len() == 1));
}

#[test]
fn errors_are_located() {
    insta::assert_snapshot!("err_missing_colon", err("Window {\n    width 100\n}"));
    insta::assert_snapshot!("err_lowercase_element", err("Window {\n    text { }\n}"));
    insta::assert_snapshot!("err_two_roots", err("Window {}\nWindow {}"));
    insta::assert_snapshot!("err_unterminated_string", err("Text { text: \"hello }"));
    insta::assert_snapshot!("err_bad_color", err("Rectangle { color: #12345 }"));
    insta::assert_snapshot!("err_block_value", err("Rectangle { width: { 1 } }"));
    insta::assert_snapshot!("err_assign_literal", err("Button { onClicked: 1 = 2 }"));
    insta::assert_snapshot!("err_unicode_col", err("Text { text: \"Салом\" width: 1 }"));
}

/// The first mistakes of a newcomer: the message points at the cause and says what to write.
#[test]
fn errors_help() {
    let at = |src: &str| {
        let e = parse(src).unwrap_err();
        (src[e.span.start as usize..e.span.end as usize].to_string(), e.message)
    };
    let unclosed = "this block is never closed; add `}`".to_string();
    assert_eq!(at("Window {\n  Row {\n    Text {}\n}\n"), ("Row {".into(), unclosed.clone()));
    assert_eq!(at("Window {\n  Row {\n    Text {}\n  }\n"), ("Window {".into(), unclosed.clone()));
    assert_eq!(at("Окно Начало\n  Строка Начало\nКонец\n"), ("Строка Начало".into(), unclosed));
    assert_eq!(at("Window {\n}\n}\n"), ("}".into(), "every block is closed already; remove the extra `}`".into()));
    assert!(at("Window { title: 'a' }").1.ends_with("; a string is written in double quotes"));
}

#[test]
fn odd_input_is_an_error_with_a_place() {
    let e = err(&format!("Row {{ width: {}.0 }}", "9".repeat(400)));
    assert!(e.contains("number is too large"), "{e}");
    assert!(err("Row { color: #6366f1width }").contains("color must be"));
    let e = err(&format!("Row {{ property {}int{} a }}", "list<".repeat(50_000), ">".repeat(50_000)));
    assert!(e.contains("levels deep"), "{}", &e[..200]);
    assert!(parse("\u{feff}Row {}").is_ok());
}
