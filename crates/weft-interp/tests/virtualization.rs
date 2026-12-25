//! A virtualized `ListView` (`rowHeight > 0`) builds and lays out only the rows in view, while the
//! scroll range and every rendered row's position match a full, non-virtualized list.

use weft_runtime::Ui;
use weft_runtime::layout::shown_children;

const SRC: &str = r##"Window {
  width: 200; height: 300
  ListView {
    id: list
    rowHeight: 20
    spacing: 0
    separators: false
    for i in range(500) {
      Text { text: "Row {i}" }
    }
  }
}"##;

fn ui() -> Ui {
    let root = weft_interp::load("t.weft", SRC).unwrap_or_else(|e| panic!("{e}"));
    let mut ui = Ui::new(root);
    ui.update();
    ui
}

#[test]
fn only_the_visible_window_is_laid_out() {
    let mut ui = ui();
    let list = ui.root.find("list").expect("list");
    // Only a small window (≈ 300/20 = 15 rows + overscan) is actually laid out/painted.
    let window = shown_children(&list);
    assert_eq!(list.children().len(), window.len(), "rows out of view do not exist");
    assert!(window.len() < 40, "only a window is built, got {}", window.len());
    assert!(window.len() >= 15, "the window covers the viewport, got {}", window.len());
    let _ = &mut ui;
}

#[test]
fn scroll_range_matches_a_full_list() {
    let ui = ui();
    let list = ui.root.find("list").expect("list");
    // 500 rows × 20px, in a 300px viewport → 10000 − 300 = 9700 of scroll.
    let max = list.state.borrow().scroll_max;
    assert!((max - 9700.0).abs() < 1.0, "scroll_max ≈ 9700, got {max}");
}

#[test]
fn first_row_sits_at_the_top_when_unscrolled() {
    let ui = ui();
    let list = ui.root.find("list").expect("list");
    let window = shown_children(&list);
    let first = &window[0];
    // Unscrolled: the window starts at row 0, flush with the list's top.
    assert_eq!(list.state.borrow().virt_first, 0);
    let (ly, ry) = (list.geom.get().y, first.geom.get().y);
    assert!((ry - ly).abs() < 0.5, "first row at the list top (list.y={ly}, row.y={ry})");
    assert!((first.geom.get().h - 20.0).abs() < 0.5, "row is rowHeight tall");
}

#[test]
fn scrolling_shifts_the_window_and_positions() {
    let mut ui = ui();
    let list = ui.root.find("list").expect("list");
    // Scroll 2000px down (via the wheel): the first visible row is 2000/20 = 100.
    ui.wheel(100.0, 150.0, 2000.0);
    ui.update();
    let first_idx = list.state.borrow().virt_first;
    // With overscan the window starts a few rows early, but near 100.
    assert!((97..=100).contains(&first_idx), "window starts near row 100, got {first_idx}");
    // The window's rows are exactly rows [first_idx..] of the model.
    let window = shown_children(&list);
    for (k, row) in window.iter().enumerate() {
        assert_eq!(row.text("text"), format!("Row {}", first_idx + k));
    }
    // Row `first_idx` sits at its true position: list.y + first_idx*20 − scrollY.
    let expected = list.geom.get().y + first_idx as f32 * 20.0 - 2000.0;
    let got = window[0].geom.get().y;
    assert!((got - expected).abs() < 0.5, "scrolled row position: expected {expected}, got {got}");
}

#[test]
fn a_short_list_is_unaffected() {
    // Fewer rows than fit: no scroll, the whole list is the window.
    const SHORT: &str = r##"Window {
  width: 200; height: 300
  ListView { id: list; rowHeight: 20; separators: false
    for i in range(5) { Text { text: "Row {i}" } }
  }
}"##;
    let root = weft_interp::load("t.weft", SHORT).unwrap_or_else(|e| panic!("{e}"));
    let mut ui = Ui::new(root);
    ui.update();
    let list = ui.root.find("list").expect("list");
    assert_eq!(shown_children(&list).len(), 5, "all rows shown when they fit");
    assert!(list.state.borrow().scroll_max < 1.0, "nothing to scroll");
}

fn texts(ui: &Ui) -> Vec<String> {
    let list = ui.root.find("list").unwrap();
    shown_children(&list).iter().map(|r| r.text("text")).collect()
}

fn list_ui(rows: &str) -> Ui {
    let src = format!(
        r##"Window {{ width: 200; height: 300; property int count: 500; property string prefix: "Row"
          ListView {{ id: list; rowHeight: 20; separators: false
            {rows}
          }}
        }}"##
    );
    let mut ui = Ui::new(weft_interp::load("t.weft", &src).unwrap_or_else(|e| panic!("{e}")));
    ui.update();
    ui
}

/// Scrolling away and back returns the same row, with its state.
#[test]
fn a_row_keeps_its_state_when_scrolled_away() {
    let mut ui = list_ui(r#"for i in range(count) { TextInput { text: "" } }"#);
    let list = ui.root.find("list").unwrap();
    list.children()[0].set("text", weft_runtime::Value::str("typed"));
    ui.wheel(100.0, 150.0, 4000.0);
    ui.update();
    assert_eq!(list.children()[0].text("text"), "");
    ui.wheel(100.0, 150.0, -4000.0);
    ui.update();
    assert_eq!(list.children()[0].text("text"), "typed");
}

/// The model and outer properties reach rows in view, rows seen earlier and rows made later.
#[test]
fn rows_follow_the_model() {
    let mut ui = list_ui(r#"for i in range(count) { Text { text: "{prefix} {i}" } }"#);
    ui.root.set("prefix", weft_runtime::Value::str("R"));
    ui.update();
    assert_eq!(texts(&ui)[0], "R 0");
    ui.wheel(100.0, 150.0, 1.0e6);
    ui.update();
    assert_eq!(texts(&ui).last().unwrap(), "R 499");
    // The model shrinks under a list scrolled to its end.
    ui.root.set("count", 30);
    ui.update();
    ui.update();
    let list = ui.root.find("list").unwrap();
    assert!((list.state.borrow().scroll_max - 300.0).abs() < 1.0);
    assert_eq!(texts(&ui).last().unwrap(), "R 29");
    ui.root.set("count", 0);
    ui.update();
    assert!(texts(&ui).is_empty());
}

/// Rows that would behave differently off screen are all created, as before.
#[test]
fn rows_that_act_on_their_own_are_not_lazy() {
    for row in [
        r#"for i in range(count) { Text { text: "{i}"; visible: i % 2 == 0 } }"#,
        r#"for i in range(count) { Text { text: "{i}"; onReady: { prefix = "x" } } }"#,
        r#"for i in range(count) if i > 3 { Text { text: "{i}" } }"#,
        r#"for i in range(count) { Text { text: "{i}"; exit: fade 100 } }"#,
    ] {
        let ui = list_ui(row);
        let n = ui.root.find("list").unwrap().children().len();
        assert!(n >= 496, "{row}: {n}");
    }
}
