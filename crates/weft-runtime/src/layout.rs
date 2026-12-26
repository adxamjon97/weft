//! Layout: Weft elements -> taffy (flexbox / grid) -> absolute rectangles.

use taffy::prelude::*;
use taffy::{LayoutInput, LayoutOutput, compute_leaf_layout};

use std::cell::{Cell, Ref, RefCell};
use std::rc::{Rc, Weak};

use crate::node::{Node, NodeRc, Rect};
use crate::shadow;
use crate::text::{self, TextKey};
use crate::value::Value;
use weft_schema::Layout as L;

/// Font size for a node: its own `font.size`, else the nearest ancestor's, else 14. Within what
/// letters can be drawn in.
pub fn font_size(n: &NodeRc) -> f32 {
    let mut cur = Some(n.clone());
    while let Some(c) = cur {
        if let Some(v) = c.peek("font.size").and_then(|v| v.as_len()) {
            return v.clamp(1.0, 1000.0);
        }
        cur = c.parent();
    }
    14.0
}

/// The bytes of a text that are shown: the glyphs take hundreds of times its own memory.
const MOST_SHOWN: usize = 1 << 18;
const MOST_EDITED: usize = 1 << 20;

pub fn text_key(n: &NodeRc, width: Option<f32>) -> TextKey {
    let max_lines = n.peek("maxLines").map(|v| v.as_int().max(0) as u32).unwrap_or(0);
    // maxLines clamps wrapped text, so it implies wrapping against the element's width.
    let wrap = n.kind() == "TextArea" || max_lines > 0 || n.peek("wrap").is_some_and(|v| v.as_bool());
    let mut text = n.text("text");
    let most = if matches!(n.kind(), "TextInput" | "TextArea") { MOST_EDITED } else { MOST_SHOWN };
    if text.len() > most {
        text.truncate(text.floor_char_boundary(most));
    }
    if let Some(mut c) = crate::ime::of(n) {
        c.insert(&mut text);
    }
    TextKey {
        text,
        size: font_size(n),
        bold: n.peek("font.bold").is_some_and(|v| v.as_bool()) || n.kind() == "Button" && n.get("primary").as_bool(),
        italic: n.peek("font.italic").is_some_and(|v| v.as_bool()),
        mono: n.peek("font.mono").is_some_and(|v| v.as_bool()),
        width: if wrap { width } else { None },
        wrap,
        letter_spacing: n.peek("font.letterSpacing").map(|v| v.as_px().clamp(-1000.0, 1000.0)).unwrap_or(0.0),
        line_height: n.peek("font.lineHeight").map(|v| v.as_px().clamp(0.0, 1000.0)).unwrap_or(0.0),
        max_lines,
    }
}

pub const BUTTON_PAD: (f32, f32) = (14.0, 7.0);
/// Height of the TabView header with the tab titles.
pub const TAB_HEADER: f32 = 38.0;
/// Height of one ComboBox option in the open list.
pub const OPTION_H: f32 = 30.0;

/// Size of an arbitrary string in `n`'s font.
pub fn measure_str(n: &NodeRc, s: &str) -> (f32, f32) {
    let mut key = text_key(n, None);
    key.text = s.to_string();
    key.wrap = false;
    key.width = None;
    let mut cache = None;
    text::measure(text::layout(&mut cache, key))
}

/// Is `n` scrollable (ScrollView, ListView)?
pub fn scrolls(n: &NodeRc) -> bool {
    matches!(n.kind(), "ScrollView" | "ListView")
}

/// Uniform row height of a virtualized ListView (`rowHeight > 0`), else None.
pub fn row_height(n: &NodeRc) -> Option<f32> {
    (n.kind() == "ListView").then(|| n.get("rowHeight").as_px()).filter(|&h| h > 0.0)
}

/// A ListView's inter-row spacing (taffy gap), folded into the virtualization row pitch.
fn g_spacing(n: &NodeRc) -> f32 {
    n.get("spacing").as_px()
}

/// The rows of a ListView that pass the visibility filter, before any virtualization window.
fn list_rows(n: &NodeRc) -> Vec<NodeRc> {
    n.children()
        .into_iter()
        .filter(|c| c.peek("visible").is_none_or(|v| v.as_bool()))
        .filter(|c| !(c.kind() == "Dialog" && !c.get("open").as_bool()))
        .collect()
}

/// Rows actually built/painted this frame for a virtualized ListView: the window in view plus a
/// little overscan. Records the window start and total in state so `build` and `store` agree.
fn virt_window(n: &NodeRc, rh: f32) -> Vec<NodeRc> {
    let lazy = n.lazy.borrow().clone();
    let all = list_rows(n); // for lazy rows: brings `total` up to date
    let total = lazy.as_ref().map_or(all.len(), |l| l.total());
    let pitch = (rh + n.get("spacing").as_px()).max(1.0);
    let view_h = n.geom.get().h; // last laid-out viewport height (0 on the first frame)
    // The model may have shrunk under a list scrolled further down: show its end, not nothing.
    let scroll_y = n.px("scrollY").min(total as f32 * pitch - view_h).max(0.0);
    const OVERSCAN: usize = 3;
    let first_vis = (scroll_y / pitch).floor() as usize;
    let first = first_vis.saturating_sub(OVERSCAN).min(total);
    let count_vis = (view_h / pitch).ceil() as usize + 1;
    let last = (first_vis + count_vis + OVERSCAN).min(total);
    {
        let mut st = n.state.borrow_mut();
        st.virt_first = first;
        st.virt_total = total;
    }
    if let Some(l) = lazy {
        l.set_window(first, last.max(first));
        return list_rows(n);
    }
    all[first..last.max(first)].to_vec()
}

/// Children that take part in layout and painting: visible ones; in a TabView only the current tab.
pub fn shown_children(n: &NodeRc) -> Vec<NodeRc> {
    if let Some(rh) = row_height(n) {
        return virt_window(n, rh);
    }
    let kids = n
        .children()
        .into_iter()
        .filter(|c| c.peek("visible").is_none_or(|v| v.as_bool()))
        // A closed Dialog takes no space and paints nothing.
        .filter(|c| !(c.kind() == "Dialog" && !c.get("open").as_bool()));
    if n.kind() == "TabView" {
        let cur = n.get("currentIndex").as_int().max(0) as usize;
        return kids.filter(|c| c.kind() == "Tab").enumerate().filter(|(i, _)| *i == cur).map(|(_, c)| c).collect();
    }
    if n.kind() == "Navigator" {
        // Show the Screen whose `name` matches `route`, or the first Screen if none matches.
        let route = n.text("route");
        let screens: Vec<NodeRc> = kids.filter(|c| c.kind() == "Screen").collect();
        let current = screens.iter().find(|s| s.text("name") == route).or_else(|| screens.first());
        return current.cloned().into_iter().collect();
    }
    kids.collect()
}

/// The children as they were last laid out, which is what is on the screen.
pub(crate) fn laid_children(n: &NodeRc) -> Ref<'_, Vec<NodeRc>> {
    n.laid.kids.borrow()
}

/// Is `n` on screen: visible itself and in every ancestor, and not in a closed tab?
pub fn is_shown(n: &NodeRc) -> bool {
    if !n.get("visible").as_bool() {
        return false;
    }
    let mut cur = n.clone();
    while let Some(parent) = cur.parent() {
        if !shown_children(&parent).iter().any(|c| std::rc::Rc::ptr_eq(c, &cur)) {
            return false;
        }
        cur = parent;
    }
    true
}

/// Header rectangles of a TabView's tabs (absolute, logical pixels).
pub fn tab_rects(n: &NodeRc) -> Vec<Rect> {
    let r = n.geom.get();
    let mut x = r.x;
    n.children()
        .iter()
        .filter(|c| c.kind() == "Tab")
        .map(|c| {
            let (w, _) = measure_str(n, &c.text("title"));
            let tab = Rect { x, y: r.y, w: w + 32.0, h: TAB_HEADER };
            x += tab.w;
            tab
        })
        .collect()
}

/// The open option list of a ComboBox (absolute, logical pixels).
pub fn popup_rect(n: &NodeRc) -> Rect {
    let r = n.geom.get();
    let count = n.get("options").as_list().len().max(1) as f32;
    Rect { x: r.x, y: r.y + r.h + 4.0, w: r.w, h: count * OPTION_H + 8.0 }
}

/// Natural size of a leaf element.
fn measure(n: &NodeRc, known: Size<Option<f32>>, avail: Size<AvailableSpace>) -> Size<f32> {
    let avail_w = known.width.or(match avail.width {
        AvailableSpace::Definite(w) => Some(w),
        _ => None,
    });
    let text_size = |n: &NodeRc, w: Option<f32>| {
        let mut st = n.state.borrow_mut();
        let c = text::layout(&mut st.text_cache, text_key(n, w));
        text::measure(c)
    };
    let (w, h) = match n.kind() {
        "Text" => text_size(n, avail_w),
        "Button" => {
            let (w, h) = text_size(n, None);
            (w + 2.0 * BUTTON_PAD.0, (h + 2.0 * BUTTON_PAD.1).max(32.0))
        }
        "TextInput" => (200.0, (text::line_height(font_size(n)) + 14.0).max(32.0)),
        "Checkbox" => {
            let (w, h) = text_size(n, None);
            (18.0 + 8.0 + w, h.max(20.0))
        }
        "Slider" => (160.0, 24.0),
        "RadioButton" => {
            let (w, h) = text_size(n, None);
            (18.0 + 8.0 + w, h.max(20.0))
        }
        "Switch" => {
            let (w, h) = text_size(n, None);
            (36.0 + if w > 0.0 { 10.0 + w } else { 0.0 }, h.max(22.0))
        }
        "ProgressBar" => (160.0, 8.0),
        "TextArea" => (240.0, 96.0),
        "CodeEditor" => (480.0, 320.0),
        "ComboBox" => {
            // The first thousand tell enough: measuring a hundred thousand takes seconds.
            let options = n.get("options");
            let widest = options.as_list().iter().take(1000).map(|o| measure_str(n, o.as_str()).0).fold(0.0, f32::max);
            let ph = measure_str(n, &n.text("placeholder")).0;
            ((widest.max(ph) + 48.0).max(160.0), (text::line_height(font_size(n)) + 14.0).max(32.0))
        }
        "Icon" => (n.px("size"), n.px("size")),
        "Svg" => crate::paint::svg_of(n).map_or((24.0, 24.0), |s| s.size()),
        "Divider" => {
            let t = n.px("thickness");
            if n.get("vertical").as_bool() { (t, 0.0) } else { (0.0, t) }
        }
        "Canvas" | "Image" => (100.0, 100.0),
        "Viewport3D" | "Shader" => (320.0, 200.0),
        _ => (0.0, 0.0),
    };
    Size { width: known.width.unwrap_or(w).max(0.0), height: known.height.unwrap_or(h).max(0.0) }
}

fn len_or_auto(v: Option<f32>) -> Dimension {
    match v {
        Some(v) => Dimension::length(v),
        None => Dimension::auto(),
    }
}

fn lpa(v: Option<f32>) -> LengthPercentageAuto {
    match v {
        Some(v) => LengthPercentageAuto::length(v),
        None => LengthPercentageAuto::auto(),
    }
}

fn style_for(n: &NodeRc, is_root: bool, root_size: (f32, f32)) -> Style {
    let mut s = Style::default();
    let g = |name: &str| n.peek(name).unwrap_or(Value::Void);
    let side = |name: &str| g(name).as_len().map(|v| v.max(0.0));
    let def_layout = n.def.layout;
    s.display = match def_layout {
        L::Grid => Display::Grid,
        _ => Display::Flex,
    };
    s.flex_direction = match def_layout {
        L::Row => FlexDirection::Row,
        _ => FlexDirection::Column,
    };
    // `wrap: true` on a Row/Column lets children flow onto the next line.
    if matches!(def_layout, L::Row | L::Column) && g("wrap").as_bool() {
        s.flex_wrap = FlexWrap::Wrap;
    }
    if is_root {
        s.size = Size { width: Dimension::length(root_size.0), height: Dimension::length(root_size.1) };
    } else {
        s.size = Size { width: len_or_auto(side("width")), height: len_or_auto(side("height")) };
    }
    s.min_size = Size { width: lpa(side("minWidth")), height: lpa(side("minHeight")) };
    s.max_size = Size { width: lpa(side("maxWidth")), height: lpa(side("maxHeight")) };
    let m = g("margin").as_px();
    s.margin = taffy::Rect {
        left: LengthPercentageAuto::length(m),
        right: LengthPercentageAuto::length(m),
        top: LengthPercentageAuto::length(m),
        bottom: LengthPercentageAuto::length(m),
    };
    let p = g("padding").as_px().max(0.0);
    let header = if n.kind() == "TabView" { TAB_HEADER } else { 0.0 };
    s.padding = taffy::Rect {
        left: LengthPercentage::length(p),
        right: LengthPercentage::length(p),
        top: LengthPercentage::length(p + header),
        bottom: LengthPercentage::length(p),
    };
    if scrolls(n) {
        s.overflow = taffy::Point { x: taffy::Overflow::Hidden, y: taffy::Overflow::Scroll };
        s.scrollbar_width = 0.0;
    }
    let ar = g("aspectRatio").as_px();
    if ar > 0.0 {
        s.aspect_ratio = Some(ar);
    }
    s.flex_grow = g("grow").as_px().max(0.0);
    if n.kind() == "Tab" {
        s.flex_grow = s.flex_grow.max(1.0); // the open tab fills the TabView
    }
    if n.kind() == "Spacer" {
        s.flex_grow = s.flex_grow.max(1.0); // a Spacer eats the free space
    }
    // Elements that take the free space may also give it back, so a long list inside
    // scrolls instead of pushing the window content out (CSS `min-height: 0`).
    if s.flex_grow > 0.0 || scrolls(n) || matches!(n.kind(), "TabView" | "CodeEditor") {
        if g("minHeight").as_len().is_none() {
            s.min_size.height = LengthPercentageAuto::length(0.0);
        }
        if g("minWidth").as_len().is_none() {
            s.min_size.width = LengthPercentageAuto::length(0.0);
        }
    }
    s.flex_shrink = if def_layout == L::Leaf && !matches!(n.kind(), "Text" | "CodeEditor") { 0.0 } else { 1.0 };
    let (x, y) = (g("x").as_len(), g("y").as_len());
    if !is_root && (x.is_some() || y.is_some()) {
        s.position = Position::Absolute;
        s.inset =
            taffy::Rect { left: lpa(x.or(Some(0.0))), top: lpa(y.or(Some(0.0))), right: lpa(None), bottom: lpa(None) };
    }
    // An open Dialog is an overlay: absolute, filling the window, so it takes no flow space and its
    // content is centered over everything.
    if n.kind() == "Dialog" {
        s.position = Position::Absolute;
        s.inset = taffy::Rect {
            left: LengthPercentageAuto::length(0.0),
            top: LengthPercentageAuto::length(0.0),
            right: LengthPercentageAuto::length(0.0),
            bottom: LengthPercentageAuto::length(0.0),
        };
    }
    let spacing = g("spacing").as_px();
    s.gap = Size { width: LengthPercentage::length(spacing), height: LengthPercentage::length(spacing) };
    let align = g("align");
    let align = align.as_str();
    s.align_items = match align {
        "start" => AlignItems::FLEX_START,
        "center" => AlignItems::CENTER,
        "end" => AlignItems::FLEX_END,
        _ => AlignItems::STRETCH,
    };
    let justify = g("justify");
    s.justify_content = match justify.as_str() {
        "center" => JustifyContent::CENTER,
        "end" => JustifyContent::FLEX_END,
        "between" => JustifyContent::SPACE_BETWEEN,
        "around" => JustifyContent::SPACE_AROUND,
        _ if def_layout == L::Stack && align == "center" => JustifyContent::CENTER,
        _ => JustifyContent::FLEX_START,
    };
    if def_layout == L::Grid {
        let cols = g("columns").as_int().clamp(1, 1000) as u16;
        s.grid_template_columns = vec![repeat(cols, vec![fr(1.0)])];
    }
    s
}

/// What a change of a property means for the layout; bits of `Laid::dirty`.
pub(crate) const SELF: u8 = 1; // the element's style, content or list of children
const PLACE: u8 = 2; // only where things are painted: a scroll offset, a shadow
const SCROLL: u8 = 4; // PLACE, but in a virtualized list the rows change
const PARENT: u8 = 8; // SELF, and the parent's list of children
const FONT: u8 = 16; // inherited by the whole subtree
const BELOW: u8 = 32; // some descendant is dirty

/// Which of these a change of property `name` is; 0 when layout does not read it. An unknown
/// property counts as SELF: that costs time, never a wrong picture.
pub(crate) fn effect(def: &weft_schema::ElementDef, name: &str) -> u8 {
    match name {
        "visible" | "open" | "name" => PARENT,
        "font.size" if def.layout != L::Leaf => FONT,
        "scrollY" => SCROLL,
        _ if name.starts_with("shadow") && def.name == "Rectangle" => PLACE,
        "color" | "background" | "opacity" | "enabled" | "clip" | "hovered" | "focused" | "pressed" | "actualWidth"
        | "actualHeight" | "textAlign" | "separators" | "checked" | "value" | "min" | "max" | "fit" | "scrim"
        | "theme" | "title" | "currentText" | "flat" => 0,
        _ if ["radius", "border.", "gradient."].iter().any(|p| name.starts_with(p)) => 0,
        "text" if matches!(def.name, "TextInput" | "TextArea" | "CodeEditor") => 0,
        _ => SELF,
    }
}

/// An element's part in the layout kept between frames.
#[derive(Default)]
pub(crate) struct Laid {
    dirty: Cell<u8>,
    /// The kept layout that `id` belongs to; 0 for none.
    tree: Cell<u32>,
    id: Cell<Option<taffy::NodeId>>,
    /// `sync` went through it, so something here or below may have changed.
    seen: Cell<bool>,
    /// Position in the parent.
    place: Cell<(f32, f32)>,
    /// The children that were laid out.
    kids: RefCell<Vec<NodeRc>>,
    /// Of the root: the layout.
    kept: RefCell<Option<Box<Kept>>>,
}

/// The layout of a window, kept between frames.
struct Kept {
    /// Unique, so that an element can tell whether its `id` belongs here.
    serial: u32,
    tree: TaffyTree<Weak<Node>>,
    size: (f32, f32),
    theme: u32,
}

/// Note a change of `n` for the next layout, and leave a trail to it from the root.
pub(crate) fn changed(n: &Node, what: u8) {
    n.laid.dirty.set(n.laid.dirty.get() | what);
    let mut cur = n.parent();
    if what & PARENT != 0
        && let Some(p) = &cur
    {
        p.laid.dirty.set(p.laid.dirty.get() | SELF);
    }
    while let Some(p) = cur {
        // The trail goes on from here already. (Or `p` is not shown, and then showing it makes
        // its parent look at it.)
        if p.laid.dirty.get() & BELOW != 0 {
            break;
        }
        p.laid.dirty.set(p.laid.dirty.get() | BELOW);
        cur = p.parent();
    }
}

/// Forget the kept layout: the next one starts from nothing.
pub fn forget(root: &NodeRc) {
    root.laid.kept.take();
}

/// Lay out `root` into a `width` x `height` area; stores absolute rectangles in `Node::geom`.
/// Only what changed since the last call is computed again.
pub fn layout(root: &NodeRc, width: f32, height: f32) {
    // Advance enter/exit transitions first, so elements that are animating out are retained in the
    // tree and get laid out and painted this frame.
    crate::node::tick_lifecycles(root);
    let exits = crate::node::any_exit();
    layout_changes(root, width, height);
    if crate::node::any_exit() && !exits {
        // The first such element was created just now: remember it is here, to see it leave.
        crate::node::tick_lifecycles(root);
    }
}

fn layout_changes(root: &NodeRc, width: f32, height: f32) {
    thread_local! {
        static SERIAL: Cell<u32> = const { Cell::new(0) };
    }
    let size = (width, height);
    let theme = crate::theme::version();
    // Virtualized lists pick their rows from the height they had. If that turns out different
    // (first frame, a resize), they are marked again and a second pass follows.
    for _ in 0..3 {
        let mut kept = root.laid.kept.take().filter(|k| k.theme == theme);
        if root.laid.dirty.get() == 0 && kept.as_ref().is_some_and(|k| k.size == size) {
            root.laid.kept.replace(kept);
            return;
        }
        let k = kept.get_or_insert_with(|| {
            SERIAL.set(SERIAL.get() + 1);
            Box::new(Kept { serial: SERIAL.get(), tree: TaffyTree::new(), size, theme })
        });
        let Some(changed) = sync(k, root, Fit::Root(size)) else {
            continue; // an inherited font changed: start over
        };
        let id = root.laid.id.get().expect("synced");
        let computed = changed || k.size != size;
        if computed {
            k.size = size;
            let _ = k.tree.compute_layout_with_measure(
                id,
                Size { width: AvailableSpace::Definite(width), height: AvailableSpace::Definite(height) },
                |inputs: LayoutInput, _id, ctx: Option<&mut Weak<Node>>, style: &Style| -> LayoutOutput {
                    match ctx.and_then(|n| n.upgrade()) {
                        Some(n) => {
                            compute_leaf_layout(inputs, style, |_, _| 0.0, |known, avail| measure(&n, known, avail))
                        }
                        None => compute_leaf_layout(inputs, style, |_, _| 0.0, |_, _| Size::ZERO),
                    }
                },
            );
        }
        let again = store(&k.tree, root, 0.0, 0.0, computed).again;
        root.laid.kept.replace(kept);
        if !again {
            return;
        }
    }
}

/// What the parent demands from an element's style.
#[derive(Clone, Copy)]
enum Fit {
    Root((f32, f32)),
    Free,
    /// Items of a scroller keep their natural height; the view scrolls instead of squeezing them.
    Unsqueezed,
    /// A row of a virtualized ListView: `height`, with margins that stand in for the rows above
    /// and below, so the scroll height and every row's position match a full list.
    Row {
        height: f32,
        above: f32,
        below: f32,
    },
}

fn fitted_style(n: &NodeRc, fit: Fit) -> Style {
    let (is_root, root_size) = match fit {
        Fit::Root(s) => (true, s),
        _ => (false, (0.0, 0.0)),
    };
    let mut st = style_for(n, is_root, root_size);
    match fit {
        Fit::Root(_) | Fit::Free => {}
        Fit::Unsqueezed => st.flex_shrink = 0.0,
        Fit::Row { height, above, below } => {
            st.flex_shrink = 0.0;
            st.size.height = Dimension::length(height);
            st.min_size.height = LengthPercentageAuto::length(height);
            st.margin.top = LengthPercentageAuto::length(above);
            st.margin.bottom = LengthPercentageAuto::length(below);
        }
    }
    st
}

/// Bring the kept tree up to date with `n` and what is below it. Returns whether anything there
/// has to be laid out again; `None` when the kept tree can not be used any more.
fn sync(k: &mut Kept, n: &NodeRc, fit: Fit) -> Option<bool> {
    let l = &n.laid;
    let new = l.tree.get() != k.serial;
    if !new && l.dirty.get() == 0 && matches!(fit, Fit::Free | Fit::Unsqueezed) {
        return Some(false);
    }
    let dirty = l.dirty.replace(0);
    l.seen.set(true);
    if dirty & FONT != 0 && !new {
        return None;
    }
    let row_h = row_height(n);
    let own = new || dirty & (SELF | PARENT) != 0 || dirty & SCROLL != 0 && row_h.is_some();
    if own {
        n.refresh_cells();
    }
    let mut changed = false;
    // Rows of a virtualized list and the root get a style that also depends on things outside.
    if own || matches!(fit, Fit::Row { .. } | Fit::Root(_)) {
        let style = fitted_style(n, fit);
        if new {
            l.id.set(Some(k.tree.new_leaf(style).unwrap()));
            l.tree.set(k.serial);
            l.kids.take();
            changed = true;
        } else {
            let id = l.id.get().expect("in the tree");
            if *k.tree.style(id).unwrap() != style {
                k.tree.set_style(id, style).unwrap();
                changed = true;
            }
        }
    }
    let id = l.id.get().expect("in the tree");
    if n.def.layout == L::Leaf {
        if new {
            k.tree.set_node_context(id, Some(Rc::downgrade(n))).unwrap();
        }
        if own {
            k.tree.mark_dirty(id).unwrap();
        }
        return Some(changed || own);
    }
    if !own && dirty & BELOW == 0 {
        return Some(changed);
    }
    let old = l.kids.take();
    let kids = if own { shown_children(n) } else { old.clone() };
    // Choosing the rows of a virtualized list creates them, which is a change; they are here now.
    l.dirty.set(l.dirty.get() & !SELF);
    let in_scroll = scrolls(n);
    let pitch = row_h.map(|h| h + g_spacing(n));
    let (first, total) = {
        let st = n.state.borrow();
        (st.virt_first, st.virt_total)
    };
    let mut relink = own && !same_nodes(&old, &kids);
    for (i, c) in kids.iter().enumerate() {
        if own && !c.parent().is_some_and(|p| Rc::ptr_eq(&p, n)) {
            n.adopt(c);
        }
        let fit = match (row_h, pitch) {
            (Some(height), Some(pitch)) => Fit::Row {
                height,
                above: if i == 0 { first as f32 * pitch } else { 0.0 },
                below: if i + 1 == kids.len() { (total - first - kids.len()) as f32 * pitch } else { 0.0 },
            },
            _ if in_scroll => Fit::Unsqueezed,
            _ => Fit::Free,
        };
        let id = (c.laid.tree.get() == k.serial).then(|| c.laid.id.get());
        changed |= sync(k, c, fit)?;
        relink |= id != Some(c.laid.id.get());
    }
    if relink {
        let ids: Vec<_> = kids.iter().filter_map(|c| c.laid.id.get()).collect();
        k.tree.set_children(id, &ids).unwrap();
        changed = true;
        for c in &old {
            // Not a child any more, and not taken over by another element.
            if c.laid.tree.get() == k.serial && c.laid.id.get().is_some_and(|id| k.tree.parent(id).is_none()) {
                forget_below(k, c);
            }
        }
    }
    if kids.is_empty() && !old.is_empty() {
        // taffy (0.16) takes an element without children for a leaf and keeps its list of absolute
        // children from before, now removed. A new node has no such list. The parent links it.
        let style = k.tree.style(id).unwrap().clone();
        k.tree.remove(id).unwrap();
        l.id.set(Some(k.tree.new_leaf(style).unwrap()));
    } else if changed {
        k.tree.mark_dirty(id).unwrap();
    }
    l.kids.replace(kids);
    Some(changed)
}

fn same_nodes(a: &[NodeRc], b: &[NodeRc]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| Rc::ptr_eq(a, b))
}

/// Take `n` and everything below it out of the kept tree.
fn forget_below(k: &mut Kept, n: &NodeRc) {
    if n.laid.tree.replace(0) != k.serial {
        return;
    }
    for c in n.laid.kids.take() {
        forget_below(k, &c);
    }
    if let Some(id) = n.laid.id.take() {
        let _ = k.tree.remove(id);
    }
}

/// `r` grown by the shadows around the element.
fn with_shadow(n: &NodeRc, r: Rect) -> Rect {
    if n.kind() != "Rectangle" || n.touched("shadow.inset") && n.get("shadow.inset").as_bool() {
        return r;
    }
    let grow = |[color, blur, x, y]: [&str; 4]| {
        if !n.touched(color) || n.color(color) & 0xff == 0 {
            return 0.0;
        }
        shadow::reach(n.px(blur)) + n.px(x).abs().max(n.px(y).abs())
    };
    let grow = shadow::PROPS.map(grow).into_iter().fold(0.0, f32::max);
    Rect { x: r.x - grow, y: r.y - grow, w: r.w + 2.0 * grow, h: r.h + 2.0 * grow }
}

fn union(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect { x, y, w: (a.x + a.w).max(b.x + b.w) - x, h: (a.y + a.h).max(b.y + b.h) - y }
}

/// Where sums of places and sizes still fit an `i32` when painting counts pixels.
fn near(v: f32) -> f32 {
    v.clamp(-1e8, 1e8)
}

/// `store` for a subtree in which nothing changed: at most it moves as a whole.
fn shift(n: &NodeRc, ox: f32, oy: f32) {
    let was = n.geom.get();
    let (x, y) = n.laid.place.get();
    let r = Rect { x: near(ox + x), y: near(oy + y), ..was };
    if r == was {
        return;
    }
    n.geom.set(r);
    let mut ink = with_shadow(n, r);
    let scroller = scrolls(n);
    let dy = if scroller { n.px("scrollY").clamp(0.0, n.state.borrow().scroll_max) } else { 0.0 };
    for c in n.laid.kids.borrow().iter() {
        shift(c, r.x, r.y - dy);
        if !scroller {
            ink = union(ink, c.ink.get());
        }
    }
    n.ink.set(ink);
}

/// What `store` found.
#[derive(Clone, Copy)]
struct Stored {
    /// A virtualized list got another height and has to choose its rows again.
    again: bool,
    /// The element, or something that adds to its `ink`, is not where it was.
    moved: bool,
}

/// Set the rectangles of `n` and what is below it. `computed`: taffy ran. Then every element has
/// to be looked at: one that keeps its place and size can still have children that move.
fn store(tree: &TaffyTree<Weak<Node>>, n: &NodeRc, ox: f32, oy: f32, computed: bool) -> Stored {
    let seen = n.laid.seen.replace(false);
    let was = n.geom.get();
    if !seen && !computed {
        shift(n, ox, oy);
        return Stored { again: false, moved: n.geom.get() != was };
    }
    let l = tree.layout(n.laid.id.get().expect("in the tree")).unwrap();
    let r =
        Rect { x: near(ox + l.location.x), y: near(oy + l.location.y), w: near(l.size.width), h: near(l.size.height) };
    let mut out = Stored { again: false, moved: seen || r != was };
    if out.moved {
        n.laid.place.set((l.location.x, l.location.y));
        n.geom.set(r);
        if was.w != r.w {
            n.set_internal("actualWidth", Value::Real(r.w as f64));
        }
        if was.h != r.h {
            n.set_internal("actualHeight", Value::Real(r.h as f64));
        }
    }
    if seen && n.kind() == "ComboBox" {
        // Keep `currentText` in step with `currentIndex` (which the user may set or bind).
        let idx = n.get("currentIndex").as_int();
        let text =
            usize::try_from(idx).ok().and_then(|i| n.get("options").as_list().get(i).map(|v| v.as_str().to_string()));
        let text = text.unwrap_or_default();
        if n.text("currentText") != text {
            n.set_internal("currentText", Value::str(&text));
        }
    }
    let scroller = scrolls(n);
    let mut dy = 0.0;
    if scroller {
        let max = l.scroll_height();
        n.state.borrow_mut().scroll_max = max;
        let y = n.px("scrollY").clamp(0.0, max);
        if (y - n.px("scrollY")).abs() > 0.01 {
            n.set_internal("scrollY", Value::Real(y as f64));
        }
        dy = y;
    }
    // The very children that were laid out: asking for them anew could give another window.
    let kids = n.laid.kids.borrow();
    for child in kids.iter() {
        let c = store(tree, child, r.x, r.y - dy, computed);
        out.again |= c.again;
        // A scroller clips its content, so nothing below it reaches past its own box.
        out.moved |= c.moved && !scroller;
    }
    if out.moved {
        let ink = with_shadow(n, r);
        n.ink.set(if scroller { ink } else { kids.iter().fold(ink, |ink, c| union(ink, c.ink.get())) });
    }
    if was.h != r.h && row_height(n).is_some() {
        changed(n, SELF);
        out.again = true;
    }
    out
}
