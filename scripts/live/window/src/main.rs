#[weft::app("ui/page.weft")]
impl Page {
    /// Gives the chosen file back under another name.
    fn chosen(&self, path: String) {
        #[cfg(target_arch = "wasm32")]
        if let Some(data) = weft::page::read(&path) {
            weft::page::save(&format!("copy of {path}"), data);
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = path;
    }
}

fn main() {
    Page::new().run();
}
