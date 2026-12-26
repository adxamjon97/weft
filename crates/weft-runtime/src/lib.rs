//! Weft runtime: reactive properties, element tree, layout, painting, input and window.

mod autoscroll;
pub mod builtins;
pub mod clipboard;
mod clock;
pub mod code;
pub mod damage;
pub mod dialogs;
mod history;
mod ime;
pub mod json;
pub mod layout;
pub mod lazy;
pub mod list;
#[cfg(any(browser, reader, test))]
mod mirror;
pub mod net;
pub mod node;
pub mod ops;
#[cfg(any(browser, test))]
mod page_font;
pub mod paint;
pub mod persist;
mod raster;
pub mod reactive;
#[cfg(reader)]
mod reader;
mod shadow;
pub mod svg;
pub mod text;
pub mod theme;
pub mod timer;
mod tooltip;
pub mod ui;
pub mod value;
pub mod web;
pub mod ws;

pub use node::{Node, NodeList, NodeRc, Rect, freeze_clock, tick_lifecycles, unfreeze_clock};
pub use reactive::{Prop, flush, untracked};
pub use ui::{Key, Ui};
pub use value::Value;
pub use weft_schema as schema;

#[cfg(all(feature = "window", not(browser)))]
pub mod window;
/// The same window, drawn on the canvas of a page.
#[cfg(browser)]
#[path = "browser.rs"]
pub mod window;

#[cfg(feature = "gpu")]
pub mod gpu;
#[cfg(feature = "gpu")]
mod gpu_ui;
