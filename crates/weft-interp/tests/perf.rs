//! Frame time of a typical form (run: cargo test --release -p weft-ui-interp --test perf -- --ignored --nocapture).

use std::time::Instant;
use weft_runtime::Ui;

#[test]
#[ignore]
fn form_frame_time() {
    let src = r##"
    Window { width: 800; height: 600; padding: 16; spacing: 8
        property int n: 0
        Text { text: "Rows: {n}"; font.size: 20; font.bold: true }
        Grid { columns: 4; spacing: 8
            for i in 40 { Rectangle { color: "#ffffff"; radius: 6; padding: 8; border.width: 1; border.color: "#d0d7de"
                Text { text: "Item {i} / {n}" } } }
        }
        Row { spacing: 8; TextInput { placeholder: "Search" } Button { text: "Add"; primary: true; onClicked: n += 1 } Checkbox { text: "All" } }
    }"##;
    let root = weft_interp::load("perf.weft", src).unwrap();
    let mut ui = Ui::new(root.clone());
    let mut pm = tiny_skia::Pixmap::new(800, 600).unwrap();
    let t0 = Instant::now();
    ui.render(&mut pm, 1.0);
    let first = t0.elapsed();
    let mut times = Vec::new();
    for k in 0..50 {
        root.set("n", k as i64);
        let t = Instant::now();
        ui.render(&mut pm, 1.0);
        times.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!("first frame {:.2} ms, median {:.2} ms, p95 {:.2} ms", first.as_secs_f64() * 1000.0, times[25], times[47]);
}
