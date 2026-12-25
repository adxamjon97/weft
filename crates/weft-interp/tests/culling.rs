//! Painting skips what lies outside a scroll view, and only that.

use weft_runtime::Ui;

fn pixel(src: &str, x: u32, y: u32) -> (u8, u8, u8) {
    let mut ui = Ui::new(weft_interp::load("t", src).unwrap());
    let p = ui.snapshot(1.0).pixel(x, y).unwrap();
    (p.red(), p.green(), p.blue())
}

/// Row 0 is scrolled far out of view, but its tall child still reaches into it.
#[test]
fn a_child_overflowing_a_scrolled_out_row_is_painted() {
    let src = |h: u32| {
        format!(
            r##"Window {{ width: 200; height: 200; background: "#000000"
              ListView {{ grow: 1; scrollY: 200
                for i in range(50) {{
                  Rectangle {{ height: 20; color: "#00000000"
                    Button {{ text: ""; width: 60; height: i == 0 ? {h} : 1; visible: i == 0 }}
                  }}
                }}
              }}
            }}"##
        )
    };
    assert_eq!(pixel(&src(20), 30, 50), (0, 0, 0), "nothing reaches the view");
    assert_ne!(pixel(&src(400), 30, 50), (0, 0, 0), "the overflowing child was culled");
}

/// A shape crossing the edge of the view is still cut there.
#[test]
fn a_shape_crossing_the_edge_is_clipped() {
    let src = r##"Window { width: 200; height: 200; background: "#000000"
      Rectangle { height: 50; color: "#000000" }
      ScrollView { height: 100; scrollY: 30
        Rectangle { height: 60; color: "#ff0000" }
        Rectangle { height: 200; color: "#00ff00" }
      }
    }"##;
    assert_eq!(pixel(src, 100, 48), (0, 0, 0), "leaked above the view");
    assert_eq!(pixel(src, 100, 60), (255, 0, 0));
    assert_eq!(pixel(src, 100, 140), (0, 255, 0));
    assert_eq!(pixel(src, 100, 152), (0, 0, 0), "leaked below the view");
}
