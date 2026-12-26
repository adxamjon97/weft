//! # Weft
//!
//! Write UI in `.weft` (QML-style), get compiled Rust:
//!
//! ```ignore
//! #[weft::app("ui/counter.weft")]
//! impl Counter {
//!     fn reset(&self) {          // `signal reset()` in the file
//!         self.set_count(0);
//!     }
//! }
//!
//! fn main() {
//!     Counter::new().run();
//! }
//! ```
//!
//! [`app`] connects the signals of the file to functions; [`include_weft!`] makes only the struct,
//! [`weft!`] takes the source inline. Properties become `count()` and `set_count(...)`, a list
//! property a [`List`]. The language and the `weft` command (package `weft-ui-cli`) are described
//! in the guide.

pub use weft_macros::{app, include_weft, weft};
#[doc(hidden)]
pub use weft_runtime as __rt;
/// The system clipboard.
pub use weft_runtime::clipboard;
/// `CodeEditor` from Rust: highlighting, completion, several documents.
pub use weft_runtime::code;
/// `FileDialog` in tests: answer it without the system's window.
pub use weft_runtime::dialogs;
pub use weft_runtime::list::List;
pub use weft_runtime::{Key, Node, NodeRc, Rect, Ui, Value};

/// Open a window showing `root` and run until it is closed.
#[cfg(any(feature = "window", target_arch = "wasm32"))]
pub fn run(root: NodeRc) {
    weft_runtime::window::run(Ui::new(root))
}

/// Needs the feature `window`.
#[cfg(not(any(feature = "window", target_arch = "wasm32")))]
pub fn run(_root: NodeRc) {
    panic!("weft: built without the `window` feature");
}

/// What only a program in a browser has: its address, requests, the time zone.
#[cfg(target_arch = "wasm32")]
pub use weft_runtime::window::page;
/// Work brought by another thread, see [`wake`].
#[cfg(any(feature = "window", target_arch = "wasm32"))]
pub use weft_runtime::window::{keep_open, on_wake, wake};

/// The page goes on after `run`, so what the program holds has to stay.
#[doc(hidden)]
pub fn __keep<T>(it: T) {
    #[cfg(target_arch = "wasm32")]
    std::mem::forget(it);
    #[cfg(not(target_arch = "wasm32"))]
    drop(it);
}

/// GPU elements: register your `Viewport3D` renderers (feature `gpu`).
#[cfg(feature = "gpu")]
pub use weft_runtime::gpu;
/// The wgpu that `gpu` uses.
#[cfg(feature = "gpu")]
pub use weft_runtime::gpu::wgpu;
