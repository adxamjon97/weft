// Windows: no console beside the window of a release build.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// UI comes from counter.weft, compiled to Rust at build time.
#[weft::app("../../counter.weft")]
impl Counter {
    fn reset(&self) {
        self.set_count(0);
    }
}

fn main() {
    Counter::new().run();
}
