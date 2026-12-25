//! Weft runtime: reactive properties, element tree, layout, painting, input and window.

pub mod builtins;
pub mod clipboard;
pub mod code;
pub mod damage;
pub mod dialogs;
mod history;
mod ime;
pub mod json;
pub mod layout;
pub mod lazy;
pub mod list;
pub mod net;
pub mod node;
pub mod ops;
pub mod paint;
pub mod persist;
mod raster;
pub mod reactive;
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

#[cfg(feature = "window")]
pub mod window;

#[cfg(feature = "gpu")]
pub mod gpu;
#[cfg(feature = "gpu")]
mod gpu_ui;
