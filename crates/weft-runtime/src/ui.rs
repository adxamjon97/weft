//! `Ui`: a root element plus interaction state (hover, press, focus, text editing).
//! Platform-independent: the window (or a test) feeds it pointer and key events.

use std::rc::Rc;

use tiny_skia::Pixmap;

use crate::autoscroll::{self, Pull};
use crate::clock::Instant;
use crate::damage::Area;
use crate::history::Edit;
use crate::layout::{
    OPTION_H, TAB_HEADER, laid_children, layout, popup_rect, scrolls, shown_children, tab_rects, text_key,
};
use crate::node::NodeRc;
use crate::node::Rect;
use crate::reactive::flush;
use crate::text;
use crate::value::Value;
use crate::{clipboard, ime};

/// A key that does something in the interface; letters come to `Ui::text_input`.
#[derive(Clone, Debug, PartialEq)]
pub enum Key {
    Backspace,
    Delete,
    Left,
    Right,
    Home,
    End,
    Enter,
    Tab,
    /// Shift+Tab — focus the previous control.
    BackTab,
    /// Space — activate the focused control (toggle, click, open), or type a space in text.
    Space,
    Escape,
    Up,
    Down,
    // Selection + clipboard chords (Shift+move, Ctrl/Cmd+A/C/X/V).
    SelectLeft,
    SelectRight,
    SelectHome,
    SelectEnd,
    SelectAll,
    Copy,
    Cut,
    Paste,
    /// Ctrl/Cmd+Z in a text field and CodeEditor.
    Undo,
    Redo,
    // For CodeEditor; other elements ignore them.
    SelectUp,
    SelectDown,
    PageUp,
    PageDown,
    WordLeft,
    WordRight,
    SelectWordLeft,
    SelectWordRight,
    DocHome,
    DocEnd,
    SelectDocHome,
    SelectDocEnd,
    ToggleComment,
}

/// A tree of elements with its size, mouse and keyboard. A window drives one; a test can do the same
/// by hand: `pointer_down`, `text_input`, `key`, `snapshot`.
pub struct Ui {
    /// The outermost element.
    pub root: NodeRc,
    /// Width in logical pixels.
    pub width: f32,
    /// Height in logical pixels.
    pub height: f32,
    hover: Option<NodeRc>,
    pressed: Option<NodeRc>,
    focus: Option<NodeRc>,
    dragging: Option<NodeRc>,
    /// ComboBox whose option list is open.
    open_combo: Option<NodeRc>,
    /// The selectable `Text` under the mouse.
    text_under: Option<NodeRc>,
    /// The text pressed last. A `Text` is not in `focus`: Tab does not come to it.
    picked: Option<Picked>,
    /// Where the mouse is.
    pointer: (f32, f32),
    /// When a selection dragged past the edge has last scrolled what is there.
    pulled: Option<Instant>,
}

/// A selectable `Text`, a TextInput or a TextArea under the mouse.
struct Picked {
    node: NodeRc,
    /// What the press selected: a drag goes on from there.
    from: (usize, usize),
    /// 1: a drag goes by letters, 2: by words, 3: by paragraphs.
    by: u8,
    clicks: text::Clicks<usize>,
    /// The keyboard has changed the selection and goes on even when nothing is left of it.
    keys: bool,
}

/// What a press at byte `at` takes: nothing, a word, or a paragraph of a TextArea and all of others.
fn span(n: &NodeRc, at: usize, by: u8) -> (usize, usize) {
    let t = n.text("text");
    let at = t.floor_char_boundary(at);
    match by {
        1 => (at, at),
        2 => text::word(&t, at),
        _ if n.kind() == "TextArea" => text::paragraph(&t, at),
        _ => (0, t.len()),
    }
}

impl Picked {
    fn range(&self) -> Option<(usize, usize)> {
        selection_range(&self.node, &self.node.text("text"))
    }

    fn select(&self, anchor: usize, caret: usize) {
        {
            let mut st = self.node.state.borrow_mut();
            // The mouse is there: nothing has to come into sight.
            (st.sel_anchor, st.caret, st.caret_seen) = (Some(anchor), caret, Some(caret));
        }
        crate::reactive::changed();
    }
}

fn same(a: &Option<NodeRc>, b: &Option<NodeRc>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

fn interactive(n: &NodeRc) -> bool {
    matches!(
        n.kind(),
        "Button"
            | "TextInput"
            | "TextArea"
            | "Checkbox"
            | "Slider"
            | "ComboBox"
            | "RadioButton"
            | "Switch"
            | "CodeEditor"
    ) || (n.kind() == "Rectangle" && n.has_handler("clicked"))
}

/// Elements that take keyboard focus and sit in the Tab order (Slider is drag-only for now).
fn focusable(n: &NodeRc) -> bool {
    interactive(n) && n.kind() != "Slider" && n.get("enabled").as_bool() && n.get("visible").as_bool()
}

fn is_text(n: &NodeRc) -> bool {
    matches!(n.kind(), "TextInput" | "TextArea")
}

/// A side of a window: as large as a picture can be, and not nothing.
fn side(v: f32) -> f32 {
    within(v, 1.0, 16384.0)
}

/// Unlike `clamp`, never NaN.
#[allow(clippy::manual_clamp)]
fn within(v: f32, least: f32, most: f32) -> f32 {
    v.max(least).min(most)
}

impl Ui {
    /// Root size comes from its `width`/`height` (default 640x480).
    pub fn new(root: NodeRc) -> Ui {
        let width = root.len("width").unwrap_or(640.0);
        let height = root.len("height").unwrap_or(480.0);
        Ui {
            root,
            width: side(width),
            height: side(height),
            hover: None,
            pressed: None,
            focus: None,
            dragging: None,
            open_combo: None,
            text_under: None,
            picked: None,
            pointer: (-1.0, -1.0),
            pulled: None,
        }
    }

    /// Swap in a new root (hot reload) keeping the window size.
    pub fn replace_root(&mut self, root: NodeRc) {
        self.root = root;
        self.hover = None;
        self.pressed = None;
        self.focus = None;
        self.dragging = None;
        self.open_combo = None;
        self.text_under = None;
        self.picked = None;
        self.pulled = None;
    }

    /// Is something held with the mouse (a slider, a scroll bar)?
    pub fn is_dragging(&self) -> bool {
        self.dragging.is_some()
    }

    /// Give it another size.
    pub fn resize(&mut self, w: f32, h: f32) {
        self.width = side(w);
        self.height = side(h);
    }

    /// The title of the window.
    pub fn title(&self) -> String {
        self.root.text("title")
    }

    /// Run pending change handlers and lay out.
    pub fn update(&mut self) {
        flush();
        if self.root.kind() == "Window" {
            crate::node::set_animations(self.root.get("animations").as_bool());
            // Bindings that count with its colors follow before anything is laid out.
            crate::theme::set_current(&self.root.text("theme"));
            flush();
        }
        layout(&self.root, self.width, self.height);
        flush();
    }

    /// Lay out and paint into `pm` (device pixels = logical * scale).
    pub fn render(&mut self, pm: &mut Pixmap, scale: f32) {
        self.update();
        let all = Area { x0: 0, y0: 0, x1: pm.width() as i32, y1: pm.height() as i32 };
        crate::paint::clear(&self.root, pm, all, scale);
        crate::paint::paint(&self.root, pm, scale);
    }

    /// Lay out, then repaint in `frame` only what changed since its last update.
    pub fn render_changes(&mut self, frame: &mut crate::damage::Frame, w: u32, h: u32, scale: f32) -> Vec<Area> {
        self.update();
        frame.update(&self.root, w, h, scale)
    }

    /// Render to a new pixmap of the current size.
    pub fn snapshot(&mut self, scale: f32) -> Pixmap {
        let scale = within(scale, 0.1, 16.0);
        let pixels = |v: f32| side((v * scale).ceil()) as u32;
        let mut pm = Pixmap::new(pixels(self.width), pixels(self.height)).expect("not too large");
        self.render(&mut pm, scale);
        pm
    }

    /// The interactive element at a point.
    pub fn hit(&self, x: f32, y: f32) -> Option<NodeRc> {
        self.under(x, y).element
    }

    fn under(&self, x: f32, y: f32) -> Under {
        if let Some(c) = &self.open_combo
            && popup_rect(c).contains(x, y)
        {
            return Under { element: Some(c.clone()), text: None };
        }
        let all = Rect { x: f32::MIN / 4.0, y: f32::MIN / 4.0, w: f32::MAX / 2.0, h: f32::MAX / 2.0 };
        // A modal dialog captures all input: only its own content is hittable, and the scrim
        // swallows clicks so nothing underneath reacts.
        if let Some(d) = self.topmost_open_dialog() {
            let mut found = Under::default();
            for c in shown_children(&d) {
                hit_in(&c, x, y, all, &mut found);
            }
            found.element.get_or_insert(d);
            return found;
        }
        let mut found = Under::default();
        hit_in(&self.root, x, y, all, &mut found);
        found
    }

    /// The last open `Dialog` in the tree (the one drawn on top), if any.
    pub(crate) fn topmost_open_dialog(&self) -> Option<NodeRc> {
        let mut d = None;
        self.root.walk_kinds(&["Dialog"], &mut |n| {
            if n.get("open").as_bool() {
                d = Some(n.clone());
            }
        });
        d
    }

    /// Mouse wheel / touchpad over (x, y): `dy` > 0 scrolls the content down. True if something scrolled.
    pub fn wheel(&mut self, x: f32, y: f32, dy: f32) -> bool {
        self.hide_tooltip();
        let Some(n) = scroller_at(&self.root, x, y) else { return false };
        if n.kind() == "CodeEditor" {
            let moved = crate::code::wheel(&n, dy);
            if moved {
                n.set_internal("hovered", Value::Bool(false)); // repaint
                n.set_internal("hovered", Value::Bool(true));
            }
            return moved;
        }
        if n.kind() == "TextArea" {
            let room = crate::paint::area_room(&n);
            let was = n.state.borrow().text_top;
            let now = (was + dy).clamp(0.0, room);
            n.state.borrow_mut().text_top = now;
            let moved = (now - was).abs() > 0.01;
            if moved {
                crate::reactive::changed();
                self.pointer_move(x, y);
            }
            return moved;
        }
        let max = n.state.borrow().scroll_max;
        let v = (n.px("scrollY") + dy).clamp(0.0, max);
        if (v - n.px("scrollY")).abs() < 0.01 {
            return false;
        }
        n.set_internal("scrollY", Value::Real(v as f64));
        flush();
        if self.dragging.is_some() {
            self.update(); // the selection goes on to what is under the mouse now
        }
        self.pointer_move(x, y);
        true
    }

    fn close_combo(&mut self) {
        if let Some(c) = self.open_combo.take() {
            c.state.borrow_mut().popup_hover = None;
            c.set_internal("open", Value::Bool(false));
        }
    }

    /// The mouse is at a point.
    pub fn pointer_move(&mut self, x: f32, y: f32) {
        self.pointer = (x, y);
        if let Some(s) = self.dragging.clone() {
            let (to_x, to_y) = self.pull().map_or((x, y), |p| p.reach((x, y)));
            match s.kind() {
                "Slider" => set_slider(&s, x),
                "CodeEditor" => crate::code::pointer_drag(&s, to_x, to_y),
                "TextInput" | "TextArea" | "Text" => self.drag_text(to_x, to_y),
                _ => {}
            }
        }
        if let Some(c) = &self.open_combo {
            let pr = popup_rect(c);
            let idx = pr.contains(x, y).then(|| ((y - pr.y - 4.0) / OPTION_H).max(0.0) as usize);
            let idx = idx.filter(|i| *i < c.get("options").as_list().len());
            if c.state.borrow().popup_hover != idx {
                c.state.borrow_mut().popup_hover = idx;
                c.set_internal("open", Value::Bool(true)); // repaint
            }
        }
        let Under { element: h, text } = self.under(x, y);
        self.text_under = text;
        if !same(&h, &self.hover) {
            if let Some(old) = &self.hover {
                old.set_internal("hovered", Value::Bool(false));
            }
            if let Some(new) = &h {
                new.set_internal("hovered", Value::Bool(true));
            }
            self.hover = h;
        }
        // Nothing is explained while something is held or a list is open.
        let busy = self.dragging.is_some() || self.pressed.is_some() || self.open_combo.is_some();
        let top = (!busy).then(|| self.topmost_open_dialog().unwrap_or_else(|| self.root.clone()));
        if crate::tooltip::point(&self.root, top.as_ref(), x, y) {
            crate::reactive::changed();
        }
        flush();
    }

    /// Show the `tooltip` whose time has come; returns when to call it again.
    pub fn pump_tooltip(&mut self) -> Option<Instant> {
        let (appeared, next) = crate::tooltip::pump(&self.root);
        if appeared {
            crate::reactive::changed();
        }
        next
    }

    /// What a selection dragged past the edge scrolls.
    fn pull(&self) -> Option<Pull> {
        let n = self.dragging.as_ref()?;
        let text = match n.kind() {
            "CodeEditor" => crate::code::selecting(n),
            kind => kind != "Slider",
        };
        text.then(|| autoscroll::pull(n, (self.width, self.height), self.pointer)).flatten()
    }

    /// Scroll under a selection that is dragged past the edge, also while the mouse is still; returns
    /// when to call it again.
    pub fn pump_drag(&mut self) -> Option<Instant> {
        let Some(pull) = self.pull() else {
            self.pulled = None;
            return None;
        };
        let now = crate::node::now();
        let last = *self.pulled.get_or_insert(now);
        let time = now.duration_since(last);
        if time < autoscroll::STEP {
            return Some(last + autoscroll::STEP);
        }
        if pull.scroll(time) {
            self.pulled = Some(now);
            self.update();
            self.pointer_move(self.pointer.0, self.pointer.1);
            crate::reactive::changed();
        }
        Some(now + autoscroll::STEP)
    }

    fn hide_tooltip(&self) {
        if crate::tooltip::hide(&self.root) {
            crate::reactive::changed();
        }
    }

    /// The left button went down.
    pub fn pointer_down(&mut self, x: f32, y: f32) {
        self.press(x, y, false)
    }

    /// The same with Shift held: in the text that was pressed or typed in last, the selection goes on
    /// to this place.
    pub fn pointer_down_with_shift(&mut self, x: f32, y: f32) {
        self.press(x, y, true)
    }

    fn press(&mut self, x: f32, y: f32, shift: bool) {
        self.pointer_move(x, y);
        self.hide_tooltip();
        self.dragging = None;
        if let Some(c) = self.open_combo.clone() {
            // A click while the list is open picks an option or just closes the list.
            let idx = c.state.borrow().popup_hover;
            if popup_rect(&c).contains(x, y)
                && let Some(i) = idx
            {
                choose(&c, i);
            }
            self.close_combo();
            self.pressed = None;
            flush();
            return;
        }
        let h = self.hover.clone();
        let focus = h.clone().filter(focusable);
        let typed = h.as_ref().is_some_and(|h| is_text(h) || h.kind() == "CodeEditor");
        let extend = shift && (!typed || same(&h, &self.focus));
        // A click focuses a control but shows no focus ring (ring is for keyboard focus only).
        crate::node::set_focus_visible(false);
        if !same(&focus, &self.focus) {
            if let Some(old) = &self.focus {
                old.set_internal("focused", Value::Bool(false));
            }
            if let Some(new) = &focus {
                new.set_internal("focused", Value::Bool(true));
            }
            self.focus = focus;
        }
        if let Some(n) = &h {
            match n.kind() {
                "Button" => n.set_internal("pressed", Value::Bool(true)),
                "Slider" => {
                    set_slider(n, x);
                    self.dragging = Some(n.clone());
                }
                "TextInput" | "TextArea" => self.dragging = Some(n.clone()),
                "CodeEditor" => {
                    crate::code::pointer_down(n, x, y, extend);
                    self.dragging = Some(n.clone());
                }
                "TabView" => {
                    if let Some(i) = tab_rects(n).iter().position(|t| t.contains(x, y)) {
                        open_tab(n, i);
                    }
                }
                _ => {}
            }
        }
        self.pick_text(x, y, extend);
        self.pressed = h;
        flush();
    }

    /// A press on a text: once, twice for a word, three times for all of it. A press anywhere else
    /// ends the selection of a `Text`.
    fn pick_text(&mut self, x: f32, y: f32, extend: bool) {
        let n = match &self.dragging {
            None => self.text_under.clone(),
            // A slider or an editor under the mouse has taken the drag.
            Some(d) => Some(d.clone()).filter(is_text),
        };
        let Some(n) = n else { return self.unpick() };
        let last = self.picked.take_if(|p| Rc::ptr_eq(&p.node, &n));
        self.unpick();
        let at = index_at(&n, x, y);
        let start = {
            let st = n.state.borrow();
            st.sel_anchor.unwrap_or(st.caret)
        };
        let known = is_text(&n) || last.is_some();
        let mut p = Picked { node: n.clone(), from: (start, start), by: 1, clicks: Default::default(), keys: false };
        if extend && known {
            p.select(start, at);
        } else {
            p.clicks = last.map(|p| p.clicks).unwrap_or_default();
            p.by = p.clicks.press(at);
            p.from = span(&n, at, p.by);
            p.select(p.from.0, p.from.1);
        }
        self.dragging = Some(n);
        self.picked = Some(p);
    }

    /// The mouse with a pressed text has moved.
    fn drag_text(&self, x: f32, y: f32) {
        let Some(p) = &self.picked else { return };
        let ((lo, hi), at) = (p.from, index_at(&p.node, x, y));
        let to = span(&p.node, at, p.by);
        if at < lo { p.select(hi, to.0) } else { p.select(lo, to.1.max(hi)) }
    }

    /// The `Text` pressed last.
    fn picked_label(&self) -> Option<&Picked> {
        self.picked.as_ref().filter(|p| p.node.kind() == "Text")
    }

    fn unpick(&mut self) {
        if self.picked_label().is_some_and(|p| p.node.state.borrow_mut().sel_anchor.take().is_some()) {
            crate::reactive::changed();
        }
        self.picked = None;
    }

    /// Whether the mouse is over text that it can select: the window shows a text cursor there.
    pub fn over_text(&self) -> bool {
        match &self.dragging {
            Some(d) => d.kind() == "Text" || is_text(d),
            None => self.text_under.is_some() || self.hover.as_ref().is_some_and(is_text),
        }
    }

    /// The left button went up: this is what clicks.
    pub fn pointer_up(&mut self, x: f32, y: f32) {
        let text = self.dragging.take().is_some_and(|d| d.kind() == "Text");
        // What selected a text is not a click on the card around it.
        let selected = text && self.picked.as_ref().is_some_and(|p| p.range().is_some_and(|range| range != p.from));
        if let Some(p) = self.pressed.take() {
            if p.kind() == "Button" {
                p.set_internal("pressed", Value::Bool(false));
            }
            if p.geom.get().contains(x, y) && !selected {
                self.activate(&p);
            }
        }
        flush();
    }

    /// Perform an element's primary action: click a Button/Rectangle, toggle a Checkbox/Switch,
    /// select a RadioButton (clearing its group), or open a ComboBox. Shared by pointer release
    /// and keyboard activation (Space/Enter).
    fn activate(&mut self, p: &NodeRc) {
        match p.kind() {
            "Button" | "Rectangle" => p.emit("clicked", &[]),
            "Checkbox" | "Switch" => {
                let v = !p.get("checked").as_bool();
                p.set_by_user("checked", v);
                p.emit("toggled", &[Value::Bool(v)]);
            }
            "RadioButton" if !p.get("checked").as_bool() => {
                let group = p.text("group");
                let mut others = Vec::new();
                let scope = if group.is_empty() { p.parent() } else { Some(self.root.clone()) };
                if let Some(scope) = scope {
                    scope.walk(&mut |n| {
                        let peer = if group.is_empty() {
                            n.parent().is_some_and(|q| p.parent().is_some_and(|pp| Rc::ptr_eq(&q, &pp)))
                        } else {
                            n.text("group") == group
                        };
                        if n.kind() == "RadioButton" && peer && !Rc::ptr_eq(n, p) && n.get("checked").as_bool() {
                            others.push(n.clone());
                        }
                    });
                }
                for o in others {
                    o.set_by_user("checked", false);
                    o.emit("toggled", &[Value::Bool(false)]);
                }
                p.set_by_user("checked", true);
                p.emit("toggled", &[Value::Bool(true)]);
            }
            "ComboBox" => {
                p.state.borrow_mut().popup_hover = None;
                p.set_internal("open", Value::Bool(true));
                self.open_combo = Some(p.clone());
            }
            _ => {}
        }
    }

    /// A key with Ctrl, Alt or a function key that no element took: `shortcut("Ctrl+S")` of the window.
    pub fn shortcut(&mut self, name: &str) {
        self.root.emit("shortcut", &[Value::str(name)]);
        flush();
    }

    /// Put the keyboard on an element.
    pub fn focus_on(&mut self, n: &NodeRc) {
        self.unpick();
        if let Some(old) = self.focus.take() {
            old.set_internal("focused", Value::Bool(false));
        }
        n.set_internal("focused", Value::Bool(true));
        self.focus = Some(n.clone());
        flush();
    }

    /// The element that the keyboard works on.
    #[cfg(any(browser, reader))]
    pub(crate) fn focused(&self) -> Option<&NodeRc> {
        self.focus.as_ref()
    }

    /// Focus for a reader without a mouse.
    #[cfg(any(browser, reader, test))]
    pub(crate) fn focus_by_name(&mut self, n: &NodeRc) {
        if !focusable(n) || self.focus.as_ref().is_some_and(|f| Rc::ptr_eq(f, n)) {
            return;
        }
        crate::node::set_focus_visible(true);
        if is_text(n) {
            let end = n.text("text").len();
            let mut st = n.state.borrow_mut();
            (st.caret, st.sel_anchor) = (end, None);
        }
        self.focus_on(n);
    }

    /// What a click does, without a place: a screen reader names the element, `option` of its list
    /// if it is a ComboBox.
    #[cfg(any(browser, reader, test))]
    pub(crate) fn press_by_name(&mut self, n: &NodeRc, option: Option<usize>) {
        self.hide_tooltip();
        let open = self.open_combo.clone();
        self.close_combo();
        if let Some(c) = open.filter(|c| Rc::ptr_eq(c, n)) {
            if let Some(i) = option {
                choose(&c, i);
            }
        } else if n.kind() == "Tab" {
            if let Some(view) = n.parent().filter(|v| v.get("enabled").as_bool())
                && let Some(i) = view.children().iter().filter(|c| c.kind() == "Tab").position(|c| Rc::ptr_eq(c, n))
            {
                open_tab(&view, i);
            }
        } else if n.get("enabled").as_bool() {
            self.focus_by_name(n);
            self.activate(n);
        }
        flush();
    }

    /// Move a Slider to a value.
    #[cfg(any(browser, reader, test))]
    pub(crate) fn slide_by_name(&mut self, n: &NodeRc, value: f64) {
        if n.kind() == "Slider" && n.get("enabled").as_bool() {
            slide_to(n, value.clamp(n.real("min") as f64, n.real("max").max(n.real("min")) as f64));
            flush();
        }
    }

    /// The caret, if text can be typed now: where an input method opens its list.
    pub fn caret(&self) -> Option<Rect> {
        let f = self.focus.as_ref().filter(|f| f.get("enabled").as_bool())?;
        match f.kind() {
            "TextInput" | "TextArea" => Some(crate::paint::caret_rect(f)),
            "CodeEditor" => Some(crate::code::caret_rect(f)),
            _ => None,
        }
    }

    /// What an input method is composing, with the caret in it (bytes); empty when it ends.
    /// Accepted text comes to `text_input`.
    pub fn compose(&mut self, s: &str, caret: Option<usize>) {
        ime::clear();
        if s.is_empty() || self.caret().is_none() {
            return;
        }
        // Like typing, it takes the place of the selection.
        let Some(f) = self.focus.clone() else { return };
        let selected = f.kind() != "CodeEditor" && selection_range(&f, &f.text("text")).is_some();
        if selected {
            self.key(Key::Backspace);
            join(&f, true); // one step with the accepted text
        }
        let at = f.state.borrow().caret;
        ime::set(&f, at, s, caret);
    }

    /// Typed text (already composed by the platform).
    pub fn text_input(&mut self, s: &str) {
        self.hide_tooltip();
        ime::clear();
        let Some(f) = self.focus.clone() else { return };
        let s: String = s.chars().filter(|c| !c.is_control()).collect();
        if s.is_empty() {
            return;
        }
        if f.kind() == "CodeEditor" {
            crate::code::text_input(&f, &s);
            flush();
            return;
        }
        if !is_text(&f) {
            return;
        }
        let t = f.text("text");
        let (lo, hi) = selection_range(&f, &t).unwrap_or_else(|| (caret_in(&f, &t), caret_in(&f, &t)));
        edit(&f, &t, lo, hi, &s);
        join(&f, s.chars().all(text::is_word));
        flush();
    }

    /// A key was pressed.
    pub fn key(&mut self, k: Key) {
        self.hide_tooltip();
        if let Some(c) = self.open_combo.clone() {
            let count = c.get("options").as_list().len();
            let cur = c.state.borrow().popup_hover.or_else(|| usize::try_from(c.get("currentIndex").as_int()).ok());
            match k {
                Key::Down if count > 0 => {
                    c.state.borrow_mut().popup_hover = Some(cur.map_or(0, |i| (i + 1).min(count - 1)));
                }
                Key::Up if count > 0 => c.state.borrow_mut().popup_hover = Some(cur.map_or(0, |i| i.saturating_sub(1))),
                Key::Enter => {
                    if let Some(i) = cur {
                        choose(&c, i);
                    }
                    self.close_combo();
                }
                Key::Escape | Key::Tab => self.close_combo(),
                _ => {}
            }
            if self.open_combo.is_some() {
                c.set_internal("open", Value::Bool(true));
            }
            flush();
            return;
        }
        if self.picked_key(&k) {
            return;
        }
        let Some(f) = self.focus.clone() else {
            match k {
                Key::Tab => self.focus_next(false),
                Key::BackTab => self.focus_next(true),
                Key::Escape => self.shortcut("Escape"),
                _ => {}
            }
            return;
        };
        // A list under a search field is moved with the same keys.
        if f.kind() == "TextInput" {
            match k {
                Key::Up => self.shortcut("Up"),
                Key::Down => self.shortcut("Down"),
                Key::Escape => self.shortcut("Escape"),
                _ => {}
            }
        }
        if f.kind() == "CodeEditor" {
            // Escape leaves the editor, then Tab goes on to the next control
            if !crate::code::key(&f, &k) && k == Key::Escape {
                f.set_internal("focused", Value::Bool(false));
                self.focus = None;
                self.shortcut("Escape");
            }
            flush();
            return;
        }
        // A focused non-text control (Button, Checkbox, Switch, RadioButton, ComboBox) is driven by
        // the keyboard: Tab moves focus, Space/Enter activates, Escape drops focus.
        if !is_text(&f) {
            self.widget_key(&f, k);
            return;
        }
        join(&f, false);
        let t = f.text("text");
        let mut caret = caret_in(&f, &t);
        let sel = selection_range(&f, &t);
        // What typed or pasted text takes the place of.
        let (lo, hi) = sel.unwrap_or((caret, caret));
        // The part to replace, and with what.
        let mut change = None;
        let mut anchor = f.state.borrow().sel_anchor;
        match k {
            Key::SelectAll => {
                anchor = Some(0);
                caret = t.len();
            }
            // Clipboard: copy keeps the selection; cut removes it; paste replaces it.
            Key::Copy | Key::Cut if sel.is_some() => {
                clipboard::set(&t[lo..hi]);
                if k == Key::Cut {
                    change = Some((lo, hi, String::new()));
                }
            }
            Key::Paste => {
                // Text of other programs may have several lines, and marks that are not text.
                let area = f.kind() == "TextArea";
                let paste: String = clipboard::get()
                    .replace("\r\n", "\n")
                    .chars()
                    .filter_map(|c| match c {
                        '\n' if area => Some('\n'),
                        '\n' | '\r' | '\t' => Some(' '),
                        c if c.is_control() => None,
                        c => Some(c),
                    })
                    .collect();
                // A picture, or nothing: what is selected stays.
                if paste.is_empty() {
                    return;
                }
                change = Some((lo, hi, paste));
            }
            Key::Undo | Key::Redo => {
                let done = f.state.borrow_mut().history.as_mut().and_then(|h| h.step(&t, k == Key::Undo));
                if let Some((t, caret, anchor)) = done {
                    edited(&f, t, caret, anchor);
                    flush();
                }
                return;
            }
            // Backspace or Delete over a selection removes the selected range.
            Key::Backspace | Key::Delete if sel.is_some() => change = Some((lo, hi, String::new())),
            // Left/Right collapse a selection to its near/far edge instead of moving.
            Key::Left if sel.is_some() => caret = lo,
            Key::Right if sel.is_some() => caret = hi,
            Key::Backspace if caret > 0 => change = Some((text::sign_before(&t, caret), caret, String::new())),
            Key::Delete if caret < t.len() => change = Some((caret, text::sign_after(&t, caret), String::new())),
            Key::Enter if f.kind() == "TextArea" => change = Some((lo, hi, "\n".into())),
            Key::Enter => f.emit("accepted", &[Value::str(&t)]),
            // Space types a literal space (it arrives as a named key, not as text input).
            Key::Space => change = Some((lo, hi, " ".into())),
            // These move a list under the field.
            Key::Up | Key::Down if f.kind() == "TextInput" => {}
            Key::Tab => self.focus_next(false),
            Key::BackTab => self.focus_next(true),
            Key::Escape => {
                f.set_internal("focused", Value::Bool(false));
                self.focus = None;
            }
            _ => {
                if let Some(to) = caret_after(&f, &t, caret, &k) {
                    if extends(&k) {
                        // From the caret if nothing is selected yet.
                        anchor = anchor.or(Some(caret));
                    }
                    caret = to;
                }
            }
        }
        if let Some((lo, hi, new)) = change {
            edit(&f, &t, lo, hi, &new);
            flush();
            return;
        }
        // Selection-extending and copy keys keep the anchor; every other key collapses it.
        let preserves = extends(&k) || matches!(k, Key::SelectAll | Key::Copy);
        {
            let mut st = f.state.borrow_mut();
            st.caret = caret;
            st.sel_anchor = if preserves { anchor } else { None };
        }
        f.set_internal("text", Value::str(&t)); // repaint caret
        flush();
    }

    /// A key for the `Text` pressed last; false if it has no use for it.
    fn picked_key(&mut self, k: &Key) -> bool {
        let Some(p) = self.picked_label() else { return false };
        let (t, range) = (p.node.text("text"), p.range());
        if extends(k) && (range.is_some() || p.keys) {
            let to = caret_after(&p.node, &t, caret_in(&p.node, &t), k);
            let anchor = p.node.state.borrow().sel_anchor;
            if let (Some(to), Some(anchor)) = (to, anchor) {
                p.select(anchor, to);
            }
            if let Some(p) = &mut self.picked {
                p.keys = true;
            }
            return true;
        }
        match (k, range) {
            (Key::Copy, Some((lo, hi))) => clipboard::set(&t[lo..hi]),
            (Key::SelectAll, _) => p.select(0, t.len()),
            (Key::Escape, Some(_)) => self.unpick(),
            _ => return false,
        }
        true
    }

    /// Keyboard operation of a focused non-text control: move focus, activate, or drop focus.
    fn widget_key(&mut self, f: &NodeRc, k: Key) {
        match k {
            Key::Tab => self.focus_next(false),
            Key::BackTab => self.focus_next(true),
            Key::Space | Key::Enter => self.activate(f),
            Key::Escape => {
                f.set_internal("focused", Value::Bool(false));
                self.focus = None;
            }
            _ => {}
        }
        flush();
    }

    /// Move focus to the next (or, with `backward`, previous) focusable control in reading order,
    /// wrapping around. With no current focus, Tab lands on the first and Shift+Tab on the last.
    fn focus_next(&mut self, backward: bool) {
        // Keyboard-driven focus shows a focus ring (unlike a mouse click).
        crate::node::set_focus_visible(true);
        let mut items = Vec::new();
        self.root.walk(&mut |n| {
            if focusable(n) {
                items.push(n.clone());
            }
        });
        if items.is_empty() {
            return;
        }
        let pos = self.focus.as_ref().and_then(|f| items.iter().position(|n| Rc::ptr_eq(n, f)));
        let idx = match pos {
            Some(p) if backward => (p + items.len() - 1) % items.len(),
            Some(p) => (p + 1) % items.len(),
            None if backward => items.len() - 1,
            None => 0,
        };
        self.unpick();
        let next = items[idx].clone();
        if let Some(old) = &self.focus {
            old.set_internal("focused", Value::Bool(false));
        }
        next.set_internal("focused", Value::Bool(true));
        if is_text(&next) {
            let end = next.text("text").len();
            let mut st = next.state.borrow_mut();
            (st.caret, st.sel_anchor) = (end, None);
        }
        self.focus = Some(next);
    }
}

/// Whether a key moves the end of the selection.
fn extends(k: &Key) -> bool {
    use Key::*;
    matches!(
        k,
        SelectLeft
            | SelectRight
            | SelectWordLeft
            | SelectWordRight
            | SelectHome
            | SelectEnd
            | SelectDocHome
            | SelectDocEnd
            | SelectUp
            | SelectDown
    )
}

/// Where a key takes the caret in the text `t` of `n`; None if it does not move it.
fn caret_after(n: &NodeRc, t: &str, caret: usize, k: &Key) -> Option<usize> {
    Some(match k {
        Key::Left | Key::SelectLeft => text::sign_before(t, caret),
        Key::Right | Key::SelectRight => text::sign_after(t, caret),
        Key::WordLeft | Key::SelectWordLeft => text::word_left(t, caret),
        Key::WordRight | Key::SelectWordRight => text::word_right(t, caret),
        Key::DocHome | Key::SelectDocHome => 0,
        Key::DocEnd | Key::SelectDocEnd => t.len(),
        Key::Home | Key::SelectHome => shaped(n, |c| text::line_ends(c, caret).0),
        Key::End | Key::SelectEnd => shaped(n, |c| text::line_ends(c, caret).1),
        Key::Up | Key::SelectUp => shaped(n, |c| text::line_beside(c, caret, true)),
        Key::Down | Key::SelectDown => shaped(n, |c| text::line_beside(c, caret, false)),
        _ => return None,
    })
}

/// The text of `n` as it is on the screen.
fn shaped<R>(n: &NodeRc, f: impl FnOnce(&text::TextCache) -> R) -> R {
    let width = if n.kind() == "Text" { crate::paint::label_place(n).2 } else { n.geom.get().w - 20.0 };
    f(text::layout(&mut n.state.borrow_mut().text_cache, text_key(n, Some(width))))
}

/// The byte of the text of `n` closest to a point of the window.
fn index_at(n: &NodeRc, x: f32, y: f32) -> usize {
    let (left, top, _) = if n.kind() == "Text" { crate::paint::label_place(n) } else { crate::paint::text_place(n) };
    shaped(
        n,
        |c| if n.kind() == "TextInput" { text::hit_index(c, x - left) } else { text::hit_pos(c, x - left, y - top) },
    )
}

/// The current text selection of `f` as a byte range `(lo, hi)` over `t`, or None when there is
/// no selection (the anchor is unset or equal to the caret).
pub(crate) fn selection_range(f: &NodeRc, t: &str) -> Option<(usize, usize)> {
    let st = f.state.borrow();
    let caret = t.floor_char_boundary(st.caret);
    let anchor = t.floor_char_boundary(st.sel_anchor?);
    (anchor != caret).then(|| (anchor.min(caret), anchor.max(caret)))
}

/// The caret of `f` in `t`; the program may have put a text where it does not fit.
fn caret_in(f: &NodeRc, t: &str) -> usize {
    t.floor_char_boundary(f.state.borrow().caret)
}

/// Whether the next typed letters belong to the last step of the history.
fn join(f: &NodeRc, on: bool) {
    if let Some(h) = &mut f.state.borrow_mut().history {
        h.steps.join = on;
    }
}

/// Puts `new` in place of lo..hi of the text `t` of a text field: a step of its history.
fn edit(f: &NodeRc, t: &str, lo: usize, hi: usize, new: &str) {
    let before = (caret_in(f, t), f.state.borrow().sel_anchor.map(|a| t.floor_char_boundary(a)));
    let step = Edit { at: lo, removed: t[lo..hi].to_string(), inserted: new.to_string(), before };
    let text = {
        let mut st = f.state.borrow_mut();
        let clicked = st.sel_anchor.is_some();
        let h = st.history.get_or_insert_default();
        h.steps.join &= !clicked;
        h.edit(t, step)
    };
    edited(f, text, lo + new.len(), None);
}

/// The user has changed the text of a text field.
fn edited(f: &NodeRc, text: Rc<str>, caret: usize, anchor: Option<usize>) {
    {
        let mut st = f.state.borrow_mut();
        (st.caret, st.sel_anchor) = (caret, anchor);
    }
    f.set_by_user("text", Value::Str(text.clone()));
    f.emit("edited", &[Value::Str(text)]);
}

fn set_slider(n: &NodeRc, x: f32) {
    let r = n.geom.get();
    let (min, max) = (n.real("min") as f64, n.real("max") as f64);
    let t = ((x - r.x - 8.0) / (r.w - 16.0).max(1.0)).clamp(0.0, 1.0) as f64;
    slide_to(n, min + (max - min) * t);
}

fn slide_to(n: &NodeRc, v: f64) {
    if (n.get("value").as_real() - v).abs() > f64::EPSILON {
        n.set_by_user("value", v);
        n.emit("moved", &[Value::Real(v)]);
    }
}

/// Open tab `i` of a TabView.
fn open_tab(n: &NodeRc, i: usize) {
    if n.get("currentIndex").as_int() != i as i64 {
        n.set_by_user("currentIndex", i as i64);
        n.emit("changed", &[Value::Int(i as i64)]);
    }
}

/// Pick option `i` of a ComboBox.
fn choose(c: &NodeRc, i: usize) {
    let text = c.get("options").as_list().get(i).map(|v| v.as_str().to_string());
    let Some(text) = text else { return };
    c.set_by_user("currentIndex", i as i64);
    c.set_by_user("currentText", text.as_str());
    c.emit("activated", &[Value::Int(i as i64), Value::str(&text)]);
}

fn intersect(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    Rect { x, y, w: ((a.x + a.w).min(b.x + b.w) - x).max(0.0), h: ((a.y + a.h).min(b.y + b.h) - y).max(0.0) }
}

/// Topmost interactive element at (x, y), ignoring what a ScrollView has scrolled out of view.
/// The innermost element at (x, y) that the wheel scrolls.
fn scroller_at(n: &NodeRc, x: f32, y: f32) -> Option<NodeRc> {
    // `ink` covers the descendants, and what a scroller has scrolled out of view is not in it.
    if !n.get("visible").as_bool() || !n.ink.get().contains(x, y) {
        return None;
    }
    let inner = laid_children(n).iter().rev().find_map(|c| scroller_at(c, x, y));
    inner.or_else(|| {
        let can = match n.kind() {
            "CodeEditor" => true,
            "TextArea" => crate::paint::area_room(n) > 0.0,
            _ => scrolls(n) && n.state.borrow().scroll_max > 0.0,
        };
        (can && n.geom.get().contains(x, y)).then(|| n.clone())
    })
}

/// What is at a point.
#[derive(Default)]
struct Under {
    /// The interactive element.
    element: Option<NodeRc>,
    /// The selectable `Text`, if it is above that element.
    text: Option<NodeRc>,
}

fn hit_in(n: &NodeRc, x: f32, y: f32, clip: Rect, found: &mut Under) {
    // `ink` covers the descendants: most rows of a long list end here.
    if !clip.contains(x, y) || !n.ink.get().contains(x, y) || !n.get("visible").as_bool() {
        return;
    }
    let r = n.geom.get();
    let header = n.kind() == "TabView" && Rect { h: TAB_HEADER, ..r }.contains(x, y);
    if (interactive(n) || header) && n.get("enabled").as_bool() && r.contains(x, y) {
        *found = Under { element: Some(n.clone()), text: None };
    }
    if n.kind() == "Text" && n.get("selectable").as_bool() && n.get("enabled").as_bool() && r.contains(x, y) {
        found.text = Some(n.clone());
    }
    if n.def.layout == weft_schema::Layout::Leaf {
        return;
    }
    let clip = if scrolls(n) { intersect(clip, r) } else { clip };
    for c in laid_children(n).iter() {
        hit_in(c, x, y, clip, found);
    }
}

#[cfg(test)]
mod selection_tests {
    use super::*;
    use crate::node::Node;
    use weft_schema::element;

    fn text_input_ui(text: &str) -> (Ui, NodeRc) {
        let win = Node::new(element("Window").unwrap(), "Window");
        win.add_prop("width", Value::Real(300.0));
        win.add_prop("height", Value::Real(80.0));
        let inp = Node::new(element("TextInput").unwrap(), "TextInput");
        inp.add_prop("text", Value::str(""));
        inp.add_prop("enabled", Value::Bool(true));
        inp.set("text", Value::str(text));
        win.add_child(inp.clone());
        let mut ui = Ui::new(win);
        ui.update();
        (ui, inp)
    }

    #[test]
    fn mouse_drag_selects_then_typing_replaces() {
        let (mut ui, inp) = text_input_ui("Hello World");
        let r = inp.geom.get();
        let midy = r.y + r.h / 2.0;
        // Press at the start of the text, drag well to the right.
        ui.pointer_down(r.x + 11.0, midy);
        ui.pointer_move(r.x + 70.0, midy);
        let (caret, anchor) = {
            let st = inp.state.borrow();
            (st.caret, st.sel_anchor)
        };
        assert!(anchor.is_some(), "drag started a selection");
        assert_ne!(anchor.unwrap(), caret, "a non-empty range is selected (anchor={anchor:?}, caret={caret})");

        // Typing replaces the selection with the typed text.
        let before = inp.text("text");
        ui.text_input("X");
        let after = inp.text("text");
        assert!(after.len() < before.len(), "selection was replaced (before={before:?}, after={after:?})");
        assert!(after.contains('X'));
        assert!(inp.state.borrow().sel_anchor.is_none(), "selection cleared after typing");
    }

    #[test]
    fn textarea_multiline_highlight_png() {
        let win = Node::new(element("Window").unwrap(), "Window");
        win.add_prop("width", Value::Real(320.0));
        win.add_prop("height", Value::Real(140.0));
        let ta = Node::new(element("TextArea").unwrap(), "TextArea");
        ta.add_prop("text", Value::str(""));
        ta.add_prop("enabled", Value::Bool(true));
        ta.set("text", Value::str("First line here\nSecond line too\nThird line end"));
        win.add_child(ta.clone());
        let mut ui = Ui::new(win);
        ui.update();
        let r = ta.geom.get();
        // Select from early on line 1 to the middle of line 2 by dragging.
        ui.pointer_down(r.x + 30.0, r.y + 14.0);
        ui.pointer_move(r.x + 90.0, r.y + 36.0);
        assert!(ta.state.borrow().sel_anchor.is_some());
        let mut pm = tiny_skia::Pixmap::new(320, 140).unwrap();
        ui.render(&mut pm, 1.0);
        // A two-line selection fills a large light-blue area (far more than a single-line caret or
        // band would). The exact layout is confirmed visually; here we guard the pixel volume.
        let data = pm.data();
        let mut bluish = 0;
        for y in 0..140u32 {
            for x in 12..308u32 {
                let i = ((y * 320 + x) * 4) as usize;
                if i + 2 < data.len() && data[i + 2] as u16 > data[i] as u16 + 20 && data[i] > 150 {
                    bluish += 1;
                }
            }
        }
        assert!(bluish > 300, "a multi-line selection band was painted (bluish pixels = {bluish})");
    }

    #[test]
    fn keyboard_shift_select_copy_paste() {
        let (mut ui, inp) = text_input_ui("abcdef");
        let r = inp.geom.get();
        ui.pointer_down(r.x + 11.0, r.y + r.h / 2.0); // focus
        {
            let mut st = inp.state.borrow_mut();
            st.caret = 0;
            st.sel_anchor = None;
        }
        ui.key(Key::SelectRight);
        ui.key(Key::SelectRight);
        ui.key(Key::SelectRight); // select "abc"
        ui.key(Key::Copy);
        ui.key(Key::End); // caret to end, selection collapsed
        ui.key(Key::Paste);
        assert_eq!(inp.text("text"), "abcdefabc");
    }

    #[test]
    fn text_of_other_programs_fits_one_line() {
        let (mut ui, inp) = text_input_ui("");
        let r = inp.geom.get();
        ui.pointer_down(r.x + 11.0, r.y + r.h / 2.0); // focus
        clipboard::set("one\r\ntwo\tth\u{0}ree");
        ui.key(Key::Paste);
        assert_eq!(inp.text("text"), "one two three");
        // A picture on the clipboard reads as no text: the selection stays.
        clipboard::set("");
        ui.key(Key::SelectAll);
        ui.key(Key::Paste);
        assert_eq!(inp.text("text"), "one two three");
    }

    #[test]
    fn long_text_stays_inside_its_field() {
        let (mut ui, inp) = text_input_ui(&"wide ".repeat(40));
        inp.set("width", 120.0);
        ui.update();
        let r = inp.geom.get();
        assert_eq!(r.w, 120.0);
        // Nothing is drawn beside the field.
        let beside = |ui: &mut Ui| {
            let pm = ui.snapshot(1.0);
            let (x, y) = ((r.x + r.w) as u32 + 2, (r.y + r.h / 2.0) as u32);
            (y - 6..y + 6).all(|y| (x..300).all(|x| pm.pixel(x, y) == pm.pixel(299, 79)))
        };
        assert!(beside(&mut ui));
        ui.pointer_down(r.x + 11.0, r.y + r.h / 2.0);
        ui.key(Key::End);
        let c = ui.caret().unwrap();
        assert!(c.x > r.x + r.w - 20.0 && c.x < r.x + r.w, "the end is in sight: {c:?}");
        assert!(beside(&mut ui));
        // A click goes to the letter that is shown there.
        let end = inp.state.borrow().caret;
        ui.pointer_down(r.x + r.w / 2.0, r.y + r.h / 2.0);
        assert!(inp.state.borrow().caret > end - 20);
        ui.key(Key::Home);
        assert_eq!(ui.caret().unwrap().x, r.x + 10.0);
    }

    #[test]
    fn composed_text_is_shown_but_not_yet_in_the_text() {
        let (mut ui, inp) = text_input_ui("ab cd");
        assert!(ui.caret().is_none(), "nothing to type in");
        let r = inp.geom.get();
        ui.pointer_down(r.x + 11.0, r.y + r.h / 2.0);
        ui.key(Key::DocHome);
        ui.key(Key::SelectWordRight); // "ab" or "ab "
        let rest = inp.text("text")[inp.state.borrow().caret..].to_string();
        let (before, start) = (ui.snapshot(1.0), ui.caret().unwrap().x);

        ui.compose("ni", None);
        assert_eq!(inp.text("text"), rest, "the selection is gone, the new text not there yet");
        assert_eq!(crate::layout::text_key(&inp, None).text, format!("ni{rest}"));
        let end = ui.caret().unwrap().x;
        ui.compose("ni", Some(0));
        assert!(ui.caret().unwrap().x < end && end != start, "the caret is where the input method says");
        assert!(ui.snapshot(1.0).data() != before.data());

        // The program replaces the text meanwhile: no panic.
        inp.set("text", "я");
        ui.snapshot(1.0);
        inp.set("text", rest.as_str());

        ui.compose("", None);
        ui.text_input("你");
        assert_eq!(inp.text("text"), format!("你{rest}"));
        ui.compose("hao", None);
        ui.compose("", None); // given up
        assert_eq!(crate::layout::text_key(&inp, None).text, format!("你{rest}"));
    }

    #[test]
    fn keyboard_select_all_and_cut() {
        let (mut ui, inp) = text_input_ui("hello");
        let r = inp.geom.get();
        ui.pointer_down(r.x + 11.0, r.y + r.h / 2.0); // focus
        ui.key(Key::SelectAll);
        let sel = {
            let st = inp.state.borrow();
            (st.sel_anchor, st.caret)
        };
        assert_eq!(sel, (Some(0), 5), "select-all spans the whole text");
        ui.key(Key::Cut);
        assert_eq!(inp.text("text"), "", "cut emptied the field");
        ui.key(Key::Paste);
        assert_eq!(inp.text("text"), "hello", "paste restored the cut text");
    }

    #[test]
    fn backspace_deletes_selection() {
        let (mut ui, inp) = text_input_ui("abcdef");
        let r = inp.geom.get();
        let midy = r.y + r.h / 2.0;
        ui.pointer_down(r.x + 11.0, midy);
        ui.pointer_move(r.x + 50.0, midy);
        assert!(inp.state.borrow().sel_anchor.is_some());
        ui.key(Key::Backspace);
        let after = inp.text("text");
        assert!(after.len() < 6, "backspace removed the selected range: {after:?}");
    }

    #[test]
    fn selection_highlight_is_painted() {
        let (mut ui, inp) = text_input_ui("Hello World");
        let r = inp.geom.get();
        let midy = r.y + r.h / 2.0;
        ui.pointer_down(r.x + 11.0, midy);
        ui.pointer_move(r.x + 80.0, midy);
        let mut pm = tiny_skia::Pixmap::new(300, 80).unwrap();
        ui.render(&mut pm, 1.0);
        // Scan the text band for a bluish (selection) pixel: blue dominant over red.
        let data = pm.data();
        let y = midy as u32;
        let mut bluish = 0;
        for x in (r.x as u32 + 11)..(r.x as u32 + 80) {
            let i = ((y * 300 + x) * 4) as usize;
            if i + 2 < data.len() {
                let (rr, bb) = (data[i] as u16, data[i + 2] as u16);
                if bb > rr + 20 {
                    bluish += 1;
                }
            }
        }
        // A selection band spans many pixels; a lone caret would be only 1–2 — require a real band.
        assert!(bluish > 12, "a wide selection highlight was painted (bluish pixels = {bluish})");
    }

    /// Build a window with a TextInput, a Button and a Checkbox, in that reading order.
    fn mixed_form_ui() -> (Ui, NodeRc, NodeRc, NodeRc) {
        let win = Node::new(element("Window").unwrap(), "Window");
        win.add_prop("width", Value::Real(300.0));
        win.add_prop("height", Value::Real(160.0));
        let mk = |kind: &str| {
            let n = Node::new(element(kind).unwrap(), kind);
            n.add_prop("enabled", Value::Bool(true));
            n
        };
        let inp = mk("TextInput");
        inp.add_prop("text", Value::str(""));
        let btn = mk("Button");
        btn.add_prop("text", Value::str("OK"));
        let chk = mk("Checkbox");
        chk.add_prop("checked", Value::Bool(false));
        chk.add_prop("text", Value::str("Agree"));
        win.add_child(inp.clone());
        win.add_child(btn.clone());
        win.add_child(chk.clone());
        let mut ui = Ui::new(win);
        ui.update();
        (ui, inp, btn, chk)
    }

    fn is_focused(n: &NodeRc) -> bool {
        n.get("focused").as_bool()
    }

    #[test]
    fn tab_cycles_focus_across_mixed_controls() {
        let (mut ui, inp, btn, chk) = mixed_form_ui();
        // No focus yet: first Tab lands on the first control in reading order.
        ui.key(Key::Tab);
        assert!(is_focused(&inp) && !is_focused(&btn) && !is_focused(&chk), "Tab focuses the TextInput first");
        ui.key(Key::Tab);
        assert!(!is_focused(&inp) && is_focused(&btn) && !is_focused(&chk), "second Tab focuses the Button");
        ui.key(Key::Tab);
        assert!(!is_focused(&inp) && !is_focused(&btn) && is_focused(&chk), "third Tab focuses the Checkbox");
        ui.key(Key::Tab);
        assert!(is_focused(&inp) && !is_focused(&chk), "Tab wraps back to the first control");
    }

    #[test]
    fn shift_tab_moves_focus_backward() {
        let (mut ui, inp, btn, chk) = mixed_form_ui();
        // No focus yet: Shift+Tab lands on the last control.
        ui.key(Key::BackTab);
        assert!(is_focused(&chk), "Shift+Tab with no focus lands on the last control");
        ui.key(Key::BackTab);
        assert!(is_focused(&btn), "Shift+Tab moves to the previous control");
        ui.key(Key::BackTab);
        assert!(is_focused(&inp), "Shift+Tab reaches the first control");
        ui.key(Key::BackTab);
        assert!(is_focused(&chk), "Shift+Tab wraps around to the last control");
    }

    #[test]
    fn space_toggles_a_focused_checkbox() {
        let (mut ui, _inp, _btn, chk) = mixed_form_ui();
        ui.key(Key::Tab); // TextInput
        ui.key(Key::Tab); // Button
        ui.key(Key::Tab); // Checkbox
        assert!(is_focused(&chk));
        assert!(!chk.get("checked").as_bool(), "checkbox starts unchecked");
        ui.key(Key::Space);
        assert!(chk.get("checked").as_bool(), "Space toggled the focused checkbox on");
        ui.key(Key::Space);
        assert!(!chk.get("checked").as_bool(), "Space toggled it back off");
    }

    #[test]
    fn space_types_a_literal_space_in_a_text_field() {
        let (mut ui, inp) = text_input_ui("ab");
        let r = inp.geom.get();
        ui.pointer_down(r.x + 11.0, r.y + r.h / 2.0); // focus the field
        let len = inp.text("text").len();
        {
            let mut st = inp.state.borrow_mut();
            st.caret = len;
            st.sel_anchor = None; // the click left an anchor; clear it so Space doesn't replace a range
        }
        ui.key(Key::Space);
        assert_eq!(inp.text("text"), "ab ", "Space inserts a literal space in a focused text field");
    }

    #[test]
    fn escape_drops_focus() {
        let (mut ui, _inp, btn, _chk) = mixed_form_ui();
        ui.key(Key::Tab);
        ui.key(Key::Tab); // Button focused
        assert!(is_focused(&btn));
        ui.key(Key::Escape);
        assert!(!is_focused(&btn), "Escape clears focus");
        // A following Tab starts over from the first control.
        ui.key(Key::Tab);
        assert!(is_focused(&ui.root.children()[0]));
    }

    #[test]
    fn disabled_controls_are_skipped_in_the_tab_order() {
        let (mut ui, inp, btn, chk) = mixed_form_ui();
        btn.set("enabled", false);
        ui.update();
        ui.key(Key::Tab);
        assert!(is_focused(&inp), "first focusable is the TextInput");
        ui.key(Key::Tab);
        assert!(is_focused(&chk) && !is_focused(&btn), "the disabled Button is skipped");
    }

    #[test]
    fn focus_ring_shows_for_keyboard_not_mouse() {
        let (mut ui, inp, _btn, chk) = mixed_form_ui();
        let shot = |ui: &mut Ui| {
            let mut pm = tiny_skia::Pixmap::new(300, 160).unwrap();
            ui.render(&mut pm, 1.0);
            pm.data().to_vec()
        };
        let plain = shot(&mut ui);
        // Tab to the Checkbox: a keyboard focus ring is painted, so the frame changes.
        ui.key(Key::Tab);
        ui.key(Key::Tab);
        ui.key(Key::Tab);
        assert!(is_focused(&chk) && crate::node::focus_visible());
        assert_ne!(plain, shot(&mut ui), "keyboard focus paints a ring");
        // A mouse click focuses without a ring (like CSS `:focus-visible`).
        let r = inp.geom.get();
        ui.pointer_down(r.x + 11.0, r.y + r.h / 2.0);
        assert!(is_focused(&inp) && !crate::node::focus_visible(), "a click focuses but suppresses the ring");
    }
}
