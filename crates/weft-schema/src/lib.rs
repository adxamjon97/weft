//! Built-in elements: their properties (name, type, default) and signals.
//! The compiler checks `.weft` files against this; the runtime implements it.

mod icons;
pub use icons::{ICONS, icon_svg};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ty {
    Int,
    Real,
    Bool,
    String,
    Color,
    /// One of the listed identifiers, e.g. `align: center`.
    Enum(&'static [&'static str]),
    /// `["Small", "Medium", "Large"]`
    StringList,
}

impl Ty {
    pub fn name(&self) -> &'static str {
        match self {
            Ty::Int => "int",
            Ty::Real => "real",
            Ty::Bool => "bool",
            Ty::String => "string",
            Ty::Color => "color",
            Ty::Enum(_) => "enum",
            Ty::StringList => "list<string>",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Init {
    /// Not set: layout decides (sizes) or element default applies.
    Auto,
    Int(i64),
    Real(f32),
    Bool(bool),
    Str(&'static str),
    Color(u32),
    Enum(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub struct Prop {
    pub name: &'static str,
    pub ty: Ty,
    pub default: Init,
    /// Written by the element itself (user input), so `<=>` makes sense, e.g. `TextInput.text`.
    pub output: bool,
}

impl Prop {
    /// Of what an element writes itself, these cannot be set or bound; the others
    /// (`TextInput.text`) can.
    pub fn read_only(&self) -> bool {
        const NAMES: [&str; 8] =
            ["hovered", "actualWidth", "actualHeight", "pressed", "focused", "open", "path", "paths"];
        self.output && NAMES.contains(&self.name)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Signal {
    pub name: &'static str,
    pub params: &'static [(&'static str, Ty)],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// Children are stacked top to bottom (like Column) unless they set `x`/`y`.
    Stack,
    Row,
    Column,
    Grid,
    /// No children allowed.
    Leaf,
}

#[derive(Debug)]
pub struct ElementDef {
    pub name: &'static str,
    pub props: &'static [Prop],
    pub signals: &'static [Signal],
    pub layout: Layout,
    /// Needs the `gpu` feature.
    pub gpu: bool,
}

impl ElementDef {
    pub fn prop(&self, name: &str) -> Option<&'static Prop> {
        self.props.iter().chain(COMMON).find(|p| p.name == name)
    }
    pub fn signal(&self, name: &str) -> Option<&'static Signal> {
        self.signals.iter().find(|s| s.name == name)
    }
    pub fn all_props(&self) -> impl Iterator<Item = &'static Prop> {
        COMMON.iter().chain(self.props.iter())
    }
}

const fn p(name: &'static str, ty: Ty, default: Init) -> Prop {
    Prop { name, ty, default, output: false }
}
const fn out(name: &'static str, ty: Ty, default: Init) -> Prop {
    Prop { name, ty, default, output: true }
}

pub const ALIGN: &[&str] = &["start", "center", "end", "stretch"];
pub const JUSTIFY: &[&str] = &["start", "center", "end", "between", "around"];
pub const TEXT_ALIGN: &[&str] = &["start", "center", "end"];
pub const FILE_MODE: &[&str] = &["open", "save", "folder"];
pub const FIT: &[&str] = &["contain", "cover", "fill", "none"];

use Init as D;

/// Properties every element has.
pub const COMMON: &[Prop] = &[
    p("x", Ty::Real, D::Auto),
    p("y", Ty::Real, D::Auto),
    p("width", Ty::Real, D::Auto),
    p("height", Ty::Real, D::Auto),
    p("minWidth", Ty::Real, D::Auto),
    p("minHeight", Ty::Real, D::Auto),
    p("maxWidth", Ty::Real, D::Auto),
    p("maxHeight", Ty::Real, D::Auto),
    p("grow", Ty::Real, D::Real(0.0)),
    // width-to-height ratio (e.g. 1.777 for 16:9); taffy derives the missing dimension. 0 = off.
    p("aspectRatio", Ty::Real, D::Real(0.0)),
    p("margin", Ty::Real, D::Real(0.0)),
    p("padding", Ty::Real, D::Real(0.0)),
    p("visible", Ty::Bool, D::Bool(true)),
    p("opacity", Ty::Real, D::Real(1.0)),
    p("enabled", Ty::Bool, D::Bool(true)),
    // A short explanation beside the pointer once it has rested on the element.
    p("tooltip", Ty::String, D::Str("")),
    // Clip children to this element's bounds (rounded when it has a radius).
    p("clip", Ty::Bool, D::Bool(false)),
    out("hovered", Ty::Bool, D::Bool(false)),
    // True while this element holds keyboard focus (set by Tab navigation or a click).
    out("focused", Ty::Bool, D::Bool(false)),
    // read-only geometry after layout
    out("actualWidth", Ty::Real, D::Real(0.0)),
    out("actualHeight", Ty::Real, D::Real(0.0)),
];

/// What a screen reader calls the element. Without it: its text, `tooltip` or `placeholder`.
const NAME: Prop = p("accessibleName", Ty::String, D::Str(""));

const CONTAINER: &[Prop] = &[
    p("spacing", Ty::Real, D::Real(0.0)),
    p("align", Ty::Enum(ALIGN), D::Enum("stretch")),
    p("justify", Ty::Enum(JUSTIFY), D::Enum("start")),
    // `wrap: true` lets children flow onto the next line when they run out of room.
    p("wrap", Ty::Bool, D::Bool(false)),
];

macro_rules! props {
    ($($e:expr),* $(,)?) => { &[$($e),*] };
}

pub const ELEMENTS: &[ElementDef] = &[
    ElementDef {
        name: "Window",
        props: props![
            p("title", Ty::String, D::Str("Weft")),
            // weft, material, fluent, cupertino (+ -dark) or a `theme Name: base { ... }`
            p("theme", Ty::String, D::Str("weft")),
            p("background", Ty::Color, D::Color(0xf4f5f7ff)),
            // A linear gradient background (overrides `background` when `gradient.from` is set).
            p("gradient.from", Ty::Color, D::Color(0x00000000)),
            p("gradient.to", Ty::Color, D::Color(0x00000000)),
            p("gradient.angle", Ty::Real, D::Real(0.0)),
            p("gradient.stops", Ty::StringList, D::Auto),
            p("spacing", Ty::Real, D::Real(0.0)),
            p("align", Ty::Enum(ALIGN), D::Enum("stretch")),
            p("justify", Ty::Enum(JUSTIFY), D::Enum("start")),
            p("font.size", Ty::Real, D::Real(14.0)),
            // false: `animate`, `enter` and `exit` show the result at once.
            p("animations", Ty::Bool, D::Bool(true)),
        ],
        signals: &[
            Signal { name: "closeRequested", params: &[] },
            // "F5", "Ctrl+S", "Ctrl+Shift+F": keys with Ctrl and function keys that no element took.
            Signal { name: "shortcut", params: &[("key", Ty::String)] },
        ],
        layout: Layout::Stack,
        gpu: false,
    },
    ElementDef {
        name: "Rectangle",
        props: props![
            NAME,
            p("color", Ty::Color, D::Color(0x00000000)),
            p("radius", Ty::Real, D::Real(0.0)),
            // Per-corner radii. A corner left at -1 inherits the uniform `radius`.
            p("radius.topLeft", Ty::Real, D::Real(-1.0)),
            p("radius.topRight", Ty::Real, D::Real(-1.0)),
            p("radius.bottomLeft", Ty::Real, D::Real(-1.0)),
            p("radius.bottomRight", Ty::Real, D::Real(-1.0)),
            p("border.width", Ty::Real, D::Real(0.0)),
            // Per-side border widths; a side left at -1 inherits `border.width` (square, ignores radius).
            p("border.top", Ty::Real, D::Real(-1.0)),
            p("border.right", Ty::Real, D::Real(-1.0)),
            p("border.bottom", Ty::Real, D::Real(-1.0)),
            p("border.left", Ty::Real, D::Real(-1.0)),
            p("border.color", Ty::Color, D::Color(0x000000ff)),
            // A linear gradient fill. When `gradient.from` is set (non-transparent) it replaces the
            // flat `color`; `gradient.angle` is in degrees (0 = left→right, 90 = top→bottom).
            p("gradient.from", Ty::Color, D::Color(0x00000000)),
            p("gradient.to", Ty::Color, D::Color(0x00000000)),
            p("gradient.angle", Ty::Real, D::Real(0.0)),
            // Three or more colors for a multi-stop gradient, spaced evenly. When non-empty it
            // takes precedence over `gradient.from`/`gradient.to`.
            p("gradient.stops", Ty::StringList, D::Auto),
            // Shadow. Set `shadow.color` (non-transparent) to enable; `shadow.blur` softens,
            // `shadow.x`/`shadow.y` offset it. `shadow2` is another one, drawn below the first:
            // light from one side, dark on the other. With `shadow.inset` both fall inside the box.
            p("shadow.color", Ty::Color, D::Color(0x00000000)),
            p("shadow.blur", Ty::Real, D::Real(0.0)),
            p("shadow.x", Ty::Real, D::Real(0.0)),
            p("shadow.y", Ty::Real, D::Real(0.0)),
            p("shadow.inset", Ty::Bool, D::Bool(false)),
            p("shadow2.color", Ty::Color, D::Color(0x00000000)),
            p("shadow2.blur", Ty::Real, D::Real(0.0)),
            p("shadow2.x", Ty::Real, D::Real(0.0)),
            p("shadow2.y", Ty::Real, D::Real(0.0)),
            p("spacing", Ty::Real, D::Real(0.0)),
            p("align", Ty::Enum(ALIGN), D::Enum("stretch")),
            p("justify", Ty::Enum(JUSTIFY), D::Enum("start")),
        ],
        signals: &[Signal { name: "clicked", params: &[] }],
        layout: Layout::Stack,
        gpu: false,
    },
    // A modal overlay. When `open`, it covers the window with a scrim and centers its content on
    // top of everything; when closed it renders nothing and takes no space. Put the dialog card
    // (a Rectangle/Column) inside it; close it from a button that sets `open: false`.
    ElementDef {
        name: "Dialog",
        props: props![
            NAME,
            p("open", Ty::Bool, D::Bool(false)),
            p("scrim", Ty::Color, D::Color(0x00000099)),
            p("spacing", Ty::Real, D::Real(0.0)),
            p("align", Ty::Enum(ALIGN), D::Enum("center")),
            p("justify", Ty::Enum(JUSTIFY), D::Enum("center")),
        ],
        signals: &[],
        layout: Layout::Stack,
        gpu: false,
    },
    ElementDef { name: "Row", props: CONTAINER, signals: &[], layout: Layout::Row, gpu: false },
    ElementDef { name: "Column", props: CONTAINER, signals: &[], layout: Layout::Column, gpu: false },
    // Flexible gap: takes the free space in a Row/Column, pushing its siblings apart.
    ElementDef { name: "Spacer", props: &[], signals: &[], layout: Layout::Leaf, gpu: false },
    // `Slot {}` — inside a `component` body, marks where the instance's own children render.
    // The compiler splices the children in and drops the Slot itself.
    ElementDef { name: "Slot", props: &[], signals: &[], layout: Layout::Leaf, gpu: false },
    // Backing element for a `store Name { ... }` singleton: holds the store's properties but is
    // never placed in the render tree. Not meant to be written directly in a UI.
    ElementDef { name: "Store", props: &[], signals: &[], layout: Layout::Leaf, gpu: false },
    // A thin separator line. Horizontal by default; `vertical: true` for a Row.
    ElementDef {
        name: "Divider",
        props: props![
            p("color", Ty::Color, D::Color(0x00000000)),
            p("thickness", Ty::Real, D::Real(1.0)),
            p("vertical", Ty::Bool, D::Bool(false)),
        ],
        signals: &[],
        layout: Layout::Leaf,
        gpu: false,
    },
    ElementDef {
        name: "Grid",
        props: props![
            p("columns", Ty::Int, D::Int(2)),
            p("spacing", Ty::Real, D::Real(0.0)),
            p("align", Ty::Enum(ALIGN), D::Enum("stretch")),
            p("justify", Ty::Enum(JUSTIFY), D::Enum("start")),
        ],
        signals: &[],
        layout: Layout::Grid,
        gpu: false,
    },
    ElementDef {
        name: "Text",
        props: props![
            p("text", Ty::String, D::Str("")),
            p("color", Ty::Color, D::Color(0x1f2328ff)),
            p("font.size", Ty::Real, D::Auto),
            p("font.bold", Ty::Bool, D::Bool(false)),
            p("font.italic", Ty::Bool, D::Bool(false)),
            // Letters and digits of one width (JetBrains Mono, not bold).
            p("font.mono", Ty::Bool, D::Bool(false)),
            p("font.letterSpacing", Ty::Real, D::Real(0.0)),
            p("font.lineHeight", Ty::Real, D::Real(0.0)),
            p("textAlign", Ty::Enum(TEXT_ALIGN), D::Enum("start")),
            p("wrap", Ty::Bool, D::Bool(false)),
            p("maxLines", Ty::Int, D::Int(0)),
            // The reader selects the text with the mouse and copies it.
            p("selectable", Ty::Bool, D::Bool(false)),
        ],
        signals: &[],
        layout: Layout::Leaf,
        gpu: false,
    },
    ElementDef {
        name: "Button",
        props: props![
            NAME,
            p("text", Ty::String, D::Str("")),
            p("primary", Ty::Bool, D::Bool(false)),
            // Only the text: the background and the outline are those of what is behind.
            p("flat", Ty::Bool, D::Bool(false)),
            out("pressed", Ty::Bool, D::Bool(false)),
        ],
        signals: &[Signal { name: "clicked", params: &[] }],
        layout: Layout::Leaf,
        gpu: false,
    },
    ElementDef {
        name: "TextInput",
        props: props![
            NAME,
            out("text", Ty::String, D::Str("")),
            p("placeholder", Ty::String, D::Str("")),
            // As in `Button`; the outline still shows the keyboard focus.
            p("flat", Ty::Bool, D::Bool(false)),
        ],
        signals: &[
            Signal { name: "edited", params: &[("text", Ty::String)] },
            Signal { name: "accepted", params: &[("text", Ty::String)] },
        ],
        layout: Layout::Leaf,
        gpu: false,
    },
    ElementDef {
        name: "Checkbox",
        props: props![NAME, out("checked", Ty::Bool, D::Bool(false)), p("text", Ty::String, D::Str(""))],
        signals: &[Signal { name: "toggled", params: &[("checked", Ty::Bool)] }],
        layout: Layout::Leaf,
        gpu: false,
    },
    ElementDef {
        name: "Slider",
        props: props![
            NAME,
            out("value", Ty::Real, D::Real(0.0)),
            p("min", Ty::Real, D::Real(0.0)),
            p("max", Ty::Real, D::Real(1.0)),
        ],
        signals: &[Signal { name: "moved", params: &[("value", Ty::Real)] }],
        layout: Layout::Leaf,
        gpu: false,
    },
    ElementDef {
        name: "TextArea",
        props: props![NAME, out("text", Ty::String, D::Str("")), p("placeholder", Ty::String, D::Str("")),],
        signals: &[Signal { name: "edited", params: &[("text", Ty::String)] }],
        layout: Layout::Leaf,
        gpu: false,
    },
    ElementDef {
        name: "ComboBox",
        props: props![
            NAME,
            p("options", Ty::StringList, D::Auto),
            out("currentIndex", Ty::Int, D::Int(-1)),
            out("currentText", Ty::String, D::Str("")),
            p("placeholder", Ty::String, D::Str("")),
            out("open", Ty::Bool, D::Bool(false)),
        ],
        signals: &[Signal { name: "activated", params: &[("index", Ty::Int), ("text", Ty::String)] }],
        layout: Layout::Leaf,
        gpu: false,
    },
    ElementDef {
        name: "RadioButton",
        props: props![
            NAME,
            out("checked", Ty::Bool, D::Bool(false)),
            p("text", Ty::String, D::Str("")),
            // Radio buttons with the same group (or, without one, the same parent) exclude each other.
            p("group", Ty::String, D::Str("")),
        ],
        signals: &[Signal { name: "toggled", params: &[("checked", Ty::Bool)] }],
        layout: Layout::Leaf,
        gpu: false,
    },
    ElementDef {
        name: "Switch",
        props: props![NAME, out("checked", Ty::Bool, D::Bool(false)), p("text", Ty::String, D::Str(""))],
        signals: &[Signal { name: "toggled", params: &[("checked", Ty::Bool)] }],
        layout: Layout::Leaf,
        gpu: false,
    },
    ElementDef {
        name: "ProgressBar",
        props: props![
            NAME,
            p("value", Ty::Real, D::Real(0.0)),
            p("min", Ty::Real, D::Real(0.0)),
            p("max", Ty::Real, D::Real(1.0)),
        ],
        signals: &[],
        layout: Layout::Leaf,
        gpu: false,
    },
    ElementDef {
        name: "ScrollView",
        props: props![
            out("scrollY", Ty::Real, D::Real(0.0)),
            p("spacing", Ty::Real, D::Real(0.0)),
            p("align", Ty::Enum(ALIGN), D::Enum("stretch")),
            p("justify", Ty::Enum(JUSTIFY), D::Enum("start")),
        ],
        signals: &[],
        layout: Layout::Column,
        gpu: false,
    },
    ElementDef {
        name: "ListView",
        props: props![
            NAME,
            out("scrollY", Ty::Real, D::Real(0.0)),
            p("spacing", Ty::Real, D::Real(0.0)),
            p("align", Ty::Enum(ALIGN), D::Enum("stretch")),
            p("justify", Ty::Enum(JUSTIFY), D::Enum("start")),
            // A thin line between items.
            p("separators", Ty::Bool, D::Bool(true)),
            // Virtualization: when > 0, every row is this tall and only the rows in view are built
            // and painted (fast for very long lists). 0 = off (rows keep their natural height).
            p("rowHeight", Ty::Real, D::Real(0.0)),
        ],
        signals: &[],
        layout: Layout::Column,
        gpu: false,
    },
    ElementDef {
        name: "TabView",
        props: props![NAME, out("currentIndex", Ty::Int, D::Int(0))],
        signals: &[Signal { name: "changed", params: &[("index", Ty::Int)] }],
        layout: Layout::Column,
        gpu: false,
    },
    ElementDef {
        name: "Tab",
        props: props![
            p("title", Ty::String, D::Str("")),
            p("spacing", Ty::Real, D::Real(0.0)),
            p("align", Ty::Enum(ALIGN), D::Enum("stretch")),
            p("justify", Ty::Enum(JUSTIFY), D::Enum("start")),
        ],
        signals: &[],
        layout: Layout::Stack,
        gpu: false,
    },
    // Named-route navigation. A `Navigator` shows the one `Screen` child whose `name` matches its
    // `route` (or the first screen when nothing matches). Change `route` to navigate.
    ElementDef {
        name: "Navigator",
        props: props![p("route", Ty::String, D::Str(""))],
        signals: &[],
        layout: Layout::Stack,
        gpu: false,
    },
    ElementDef {
        name: "Screen",
        props: props![
            p("name", Ty::String, D::Str("")),
            p("spacing", Ty::Real, D::Real(0.0)),
            p("align", Ty::Enum(ALIGN), D::Enum("stretch")),
            p("justify", Ty::Enum(JUSTIFY), D::Enum("start")),
        ],
        signals: &[],
        layout: Layout::Stack,
        gpu: false,
    },
    // A non-visual data resource: set `url` and it fetches, exposing `loading`, `status`,
    // `response` (the body) and `ok`, and emitting `loaded(response)` or `failed(error)`.
    ElementDef {
        name: "Http",
        props: props![
            p("url", Ty::String, D::Str("")),
            p("method", Ty::String, D::Str("GET")),
            p("body", Ty::String, D::Str("")),
            p("headers", Ty::StringList, D::Auto),
            out("loading", Ty::Bool, D::Bool(false)),
            out("status", Ty::Int, D::Int(0)),
            out("response", Ty::String, D::Str("")),
            out("ok", Ty::Bool, D::Bool(false)),
        ],
        signals: &[
            Signal { name: "loaded", params: &[("response", Ty::String)] },
            Signal { name: "failed", params: &[("error", Ty::String)] },
        ],
        layout: Layout::Leaf,
        gpu: false,
    },
    // A non-visual WebSocket. Set `url` (ws:// or wss://) to connect; assign `send` to send a
    // text message (each assignment sends, even the same text). Exposes `connected` and the last
    // received `message`, and emits `message(text)`, `opened()`, `closed()` and `error(text)`.
    ElementDef {
        name: "WebSocket",
        props: props![
            p("url", Ty::String, D::Str("")),
            p("send", Ty::String, D::Str("")),
            out("connected", Ty::Bool, D::Bool(false)),
            out("message", Ty::String, D::Str("")),
        ],
        signals: &[
            Signal { name: "message", params: &[("text", Ty::String)] },
            Signal { name: "opened", params: &[] },
            Signal { name: "closed", params: &[] },
            Signal { name: "error", params: &[("error", Ty::String)] },
        ],
        layout: Layout::Leaf,
        gpu: false,
    },
    // A non-visual element: the system's window for choosing files. Set `open` to show it.
    ElementDef {
        name: "FileDialog",
        props: props![
            p("open", Ty::Bool, D::Bool(false)),
            p("mode", Ty::Enum(FILE_MODE), D::Enum("open")),
            p("multiple", Ty::Bool, D::Bool(false)),
            p("title", Ty::String, D::Str("")),
            p("directory", Ty::String, D::Str("")),
            p("fileName", Ty::String, D::Str("")),
            p("extensions", Ty::StringList, D::Auto),
            out("path", Ty::String, D::Str("")),
            out("paths", Ty::StringList, D::Auto),
        ],
        signals: &[
            Signal { name: "accepted", params: &[("path", Ty::String)] },
            Signal { name: "cancelled", params: &[] },
        ],
        layout: Layout::Leaf,
        gpu: false,
    },
    ElementDef {
        name: "Timer",
        props: props![
            p("interval", Ty::Int, D::Int(1000)),
            p("running", Ty::Bool, D::Bool(true)),
            out("ticks", Ty::Int, D::Int(0)),
        ],
        signals: &[Signal { name: "tick", params: &[("count", Ty::Int)] }],
        layout: Layout::Leaf,
        gpu: false,
    },
    ElementDef {
        name: "Image",
        props: props![
            NAME,
            p("source", Ty::String, D::Str("")),
            p("fit", Ty::Enum(FIT), D::Enum("contain")),
            // Rounded thumbnail. `radius` rounds all corners; the per-corner props override it
            // (a corner at -1 inherits `radius`).
            p("radius", Ty::Real, D::Real(0.0)),
            p("radius.topLeft", Ty::Real, D::Real(-1.0)),
            p("radius.topRight", Ty::Real, D::Real(-1.0)),
            p("radius.bottomLeft", Ty::Real, D::Real(-1.0)),
            p("radius.bottomRight", Ty::Real, D::Real(-1.0)),
        ],
        signals: &[],
        layout: Layout::Leaf,
        gpu: false,
    },
    ElementDef {
        name: "Svg",
        props: props![
            NAME,
            // A .svg file, or SVG text that starts with `<svg`.
            p("source", Ty::String, D::Str("")),
            p("fit", Ty::Enum(FIT), D::Enum("contain")),
            // Fills `currentColor` in the SVG; default: the theme's text color.
            p("color", Ty::Color, D::Color(0x1f2328ff)),
        ],
        signals: &[],
        layout: Layout::Leaf,
        gpu: false,
    },
    ElementDef {
        name: "Icon",
        props: props![
            NAME,
            p("name", Ty::String, D::Str("")),
            p("size", Ty::Real, D::Real(20.0)),
            p("color", Ty::Color, D::Color(0x1f2328ff)),
        ],
        signals: &[],
        layout: Layout::Leaf,
        gpu: false,
    },
    ElementDef {
        name: "CodeEditor",
        props: props![
            NAME,
            out("text", Ty::String, D::Str("")),
            // A name given to `set_highlighter` in Rust.
            p("language", Ty::String, D::Str("")),
            // Colours of the parts the highlighter finds, by their numbers.
            p("colors", Ty::StringList, D::Auto),
            // The caret, from 1. Setting `line` moves it there and shows the line.
            out("line", Ty::Int, D::Int(1)),
            out("column", Ty::Int, D::Int(1)),
            // The line a debugger has stopped at (0: none).
            p("currentLine", Ty::Int, D::Int(0)),
            // Line numbers: ["11", "27"].
            p("breakpoints", Ty::StringList, D::Auto),
            // Wavy underlines: "line:from:to:error" or "...:warning"; `to` 0: to the end of the line.
            p("marks", Ty::StringList, D::Auto),
            p("readOnly", Ty::Bool, D::Bool(false)),
            // What Ctrl+/ puts at the start of lines.
            p("comment", Ty::String, D::Str("//")),
            // A list is open over the editor: Up, Down, Enter, Tab and Escape go to `popupKey`.
            p("popup", Ty::Bool, D::Bool(false)),
            p("font.size", Ty::Real, D::Real(14.0)),
            p("color", Ty::Color, D::Color(0xd4d4d4ff)),
            p("background", Ty::Color, D::Color(0x1f1f1fff)),
            p("gutterColor", Ty::Color, D::Color(0x858585ff)),
            p("selectionColor", Ty::Color, D::Color(0x264f78ff)),
            p("activeLineColor", Ty::Color, D::Color(0x282828ff)),
            p("currentLineColor", Ty::Color, D::Color(0x4b4a1fff)),
            p("caretColor", Ty::Color, D::Color(0xaeafadff)),
            p("errorColor", Ty::Color, D::Color(0xf48771ff)),
            p("warningColor", Ty::Color, D::Color(0xcca700ff)),
        ],
        signals: &[
            Signal { name: "edited", params: &[("text", Ty::String)] },
            Signal { name: "moved", params: &[("line", Ty::Int), ("column", Ty::Int)] },
            Signal { name: "gutterClicked", params: &[("line", Ty::Int)] },
            Signal { name: "popupKey", params: &[("key", Ty::String)] },
        ],
        layout: Layout::Leaf,
        gpu: false,
    },
    ElementDef {
        name: "Canvas",
        props: props![NAME, p("color", Ty::Color, D::Color(0x00000000))],
        signals: &[Signal { name: "draw", params: &[] }],
        layout: Layout::Leaf,
        gpu: false,
    },
    ElementDef {
        name: "Shader",
        props: props![
            NAME,
            p("source", Ty::String, D::Str("")),
            p("animate", Ty::Bool, D::Bool(true)),
            p("p1", Ty::Real, D::Real(0.0)),
            p("p2", Ty::Real, D::Real(0.0)),
            p("p3", Ty::Real, D::Real(0.0)),
            p("p4", Ty::Real, D::Real(0.0)),
        ],
        signals: &[],
        layout: Layout::Leaf,
        gpu: true,
    },
    ElementDef {
        name: "Viewport3D",
        props: props![NAME, p("renderer", Ty::String, D::Str(""))],
        signals: &[],
        layout: Layout::Leaf,
        gpu: true,
    },
];

/// Can `prop` of this element only be read?
pub fn read_only(element: &str, prop: &str) -> bool {
    self::element(element).and_then(|e| e.prop(prop)).is_some_and(Prop::read_only)
}

pub fn element(name: &str) -> Option<&'static ElementDef> {
    ELEMENTS.iter().find(|e| e.name == name)
}

/// Built-in functions usable in expressions: name, parameter types, return type.
pub struct Builtin {
    pub name: &'static str,
    pub params: &'static [Ty],
    pub ret: Option<Ty>,
}

pub const FUNCTIONS: &[Builtin] = &[
    Builtin { name: "min", params: &[Ty::Real, Ty::Real], ret: Some(Ty::Real) },
    Builtin { name: "max", params: &[Ty::Real, Ty::Real], ret: Some(Ty::Real) },
    Builtin { name: "abs", params: &[Ty::Real], ret: Some(Ty::Real) },
    Builtin { name: "round", params: &[Ty::Real], ret: Some(Ty::Int) },
    Builtin { name: "floor", params: &[Ty::Real], ret: Some(Ty::Int) },
    Builtin { name: "sqrt", params: &[Ty::Real], ret: Some(Ty::Real) },
    Builtin { name: "sin", params: &[Ty::Real], ret: Some(Ty::Real) },
    Builtin { name: "cos", params: &[Ty::Real], ret: Some(Ty::Real) },
    Builtin { name: "tan", params: &[Ty::Real], ret: Some(Ty::Real) },
    Builtin { name: "pow", params: &[Ty::Real, Ty::Real], ret: Some(Ty::Real) },
    Builtin { name: "atan2", params: &[Ty::Real, Ty::Real], ret: Some(Ty::Real) },
    Builtin { name: "sign", params: &[Ty::Real], ret: Some(Ty::Real) },
    Builtin { name: "clamp", params: &[Ty::Real, Ty::Real, Ty::Real], ret: Some(Ty::Real) },
    Builtin { name: "lerp", params: &[Ty::Real, Ty::Real, Ty::Real], ret: Some(Ty::Real) },
    // Text
    Builtin { name: "upper", params: &[Ty::String], ret: Some(Ty::String) },
    Builtin { name: "lower", params: &[Ty::String], ret: Some(Ty::String) },
    Builtin { name: "trim", params: &[Ty::String], ret: Some(Ty::String) },
    Builtin { name: "contains", params: &[Ty::String, Ty::String], ret: Some(Ty::Bool) },
    Builtin { name: "startsWith", params: &[Ty::String, Ty::String], ret: Some(Ty::Bool) },
    Builtin { name: "endsWith", params: &[Ty::String, Ty::String], ret: Some(Ty::Bool) },
    Builtin { name: "indexOf", params: &[Ty::String, Ty::String], ret: Some(Ty::Int) },
    Builtin { name: "replace", params: &[Ty::String, Ty::String, Ty::String], ret: Some(Ty::String) },
    Builtin { name: "repeat", params: &[Ty::String, Ty::Int], ret: Some(Ty::String) },
    Builtin { name: "substring", params: &[Ty::String, Ty::Int, Ty::Int], ret: Some(Ty::String) },
    Builtin { name: "split", params: &[Ty::String, Ty::String], ret: Some(Ty::StringList) },
    Builtin { name: "ceil", params: &[Ty::Real], ret: Some(Ty::Int) },
    // Format a number with a fixed number of decimals: `fixed(3.14159, 2)` -> "3.14".
    Builtin { name: "fixed", params: &[Ty::Real, Ty::Int], ret: Some(Ty::String) },
    // JSON. `toJson(x)` serializes any value to a string. `fromJson(s)` parses a string into the
    // type its context asks for (a `model`, `map`, or `list`); both are typed specially by the
    // checker, so the signatures here are only nominal (for listings and suggestions).
    Builtin { name: "toJson", params: &[Ty::String], ret: Some(Ty::String) },
    Builtin { name: "fromJson", params: &[Ty::String], ret: Some(Ty::String) },
    // Diagnostics. `print`/`log` write a line (terminal, or the browser console on the web);
    // `dbg(x)` prints `x` and returns it, so it can wrap any expression. Typed specially.
    Builtin { name: "print", params: &[Ty::String], ret: None },
    Builtin { name: "log", params: &[Ty::String], ret: None },
    // Put text on the system clipboard.
    Builtin { name: "copyText", params: &[Ty::String], ret: None },
    Builtin { name: "rgb", params: &[Ty::Int, Ty::Int, Ty::Int], ret: Some(Ty::Color) },
    Builtin { name: "rgba", params: &[Ty::Int, Ty::Int, Ty::Int, Ty::Real], ret: Some(Ty::Color) },
    Builtin { name: "lighten", params: &[Ty::Color, Ty::Real], ret: Some(Ty::Color) },
    Builtin { name: "darken", params: &[Ty::Color, Ty::Real], ret: Some(Ty::Color) },
    Builtin { name: "alpha", params: &[Ty::Color, Ty::Real], ret: Some(Ty::Color) },
    Builtin { name: "mix", params: &[Ty::Color, Ty::Color, Ty::Real], ret: Some(Ty::Color) },
    // Canvas drawing (valid inside onDraw)
    Builtin { name: "line", params: &[Ty::Real, Ty::Real, Ty::Real, Ty::Real], ret: None },
    // `polyline(values, lowest, highest)`: a chart line over the whole canvas; takes any list of numbers.
    Builtin { name: "polyline", params: &[Ty::StringList, Ty::Real, Ty::Real], ret: None },
    Builtin { name: "rect", params: &[Ty::Real, Ty::Real, Ty::Real, Ty::Real], ret: None },
    Builtin { name: "circle", params: &[Ty::Real, Ty::Real, Ty::Real], ret: None },
    Builtin { name: "fill", params: &[Ty::Color], ret: None },
    Builtin { name: "stroke", params: &[Ty::Color, Ty::Real], ret: None },
];

pub fn function(name: &str) -> Option<&'static Builtin> {
    FUNCTIONS.iter().find(|f| f.name == name)
}

/// Built-in themes (`Window { theme: "material" }`).
pub const THEMES: &[&str] =
    &["weft", "weft-dark", "material", "material-dark", "fluent", "fluent-dark", "cupertino", "cupertino-dark"];

/// Tokens a `theme Name: base { ... }` declaration may set: (name, is_color).
pub const THEME_TOKENS: &[(&str, bool)] = &[
    ("background", true),
    ("text", true),
    ("muted", true),
    ("primary", true),
    ("primaryHover", true),
    ("primaryPressed", true),
    ("onPrimary", true),
    ("surface", true),
    ("surfaceHover", true),
    ("surfacePressed", true),
    ("border", true),
    ("radius", false),
    ("checkRadius", false),
    ("shadowLight", true),
    ("shadowDark", true),
];

/// `theme.surface` in an expression is a constant that stands for the token and is replaced
/// by the current theme's value when drawing, so switching themes recolors everything at once.
/// Colors: 0x7E5A_ii01 (alpha 1, never drawn as is); numbers: -1e9 - i.
pub fn theme_token_value(name: &str) -> Option<(bool, u32, f64)> {
    let i = THEME_TOKENS.iter().position(|(n, _)| *n == name)?;
    let is_color = THEME_TOKENS[i].1;
    Some((is_color, 0x7E5A_0001 | ((i as u32) << 8), -1.0e9 - i as f64))
}

/// The token behind a `theme.x` color constant.
pub fn theme_color_token(c: u32) -> Option<&'static str> {
    (c & 0xFFFF_00FF == 0x7E5A_0001).then(|| THEME_TOKENS.get(((c >> 8) & 0xff) as usize).map(|t| t.0)).flatten()
}

/// The token behind a `theme.x` number constant.
pub fn theme_real_token(v: f64) -> Option<&'static str> {
    if !(-1.0e9 - 64.0..=-1.0e9 + 0.5).contains(&v) {
        return None;
    }
    THEME_TOKENS.get((-1.0e9 - v).round() as usize).map(|t| t.0)
}
