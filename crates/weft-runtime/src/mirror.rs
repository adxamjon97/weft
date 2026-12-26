//! What is on the screen, in words. A program is one picture to its page or window. From this
//! description `browser.js` keeps invisible elements over it, for screen readers and for the search
//! of the browser, and `reader.rs` tells the screen readers of the system. Roles and states are
//! those the live web gives the same elements.

#[cfg(any(browser, test))]
use std::fmt::Write;
use std::rc::{Rc, Weak};
#[cfg(any(browser, reader))]
use std::time::Duration;

#[cfg(any(browser, reader))]
use crate::clock::Instant;
use crate::layout::{laid_children, popup_rect, row_height, scrolls, shown_children, tab_rects};
use crate::node::{Node, NodeRc, Rect};
use crate::paint::intersect;
#[cfg(any(browser, reader))]
use crate::ui::Ui;
use crate::value::Value;

pub(crate) const CHECKED: u32 = 1;
pub(crate) const DISABLED: u32 = 2;
/// The list of a ComboBox is open.
pub(crate) const EXPANDED: u32 = 4;
/// The open tab, the chosen option.
pub(crate) const SELECTED: u32 = 8;
pub(crate) const MULTILINE: u32 = 16;
pub(crate) const READ_ONLY: u32 = 32;

/// More of a text than this is not passed on: it goes over again with every letter typed.
const LONGEST: usize = 10_000;

/// The address of an element and which part of it is meant. An address is not used again while the
/// last description holds the element.
pub(crate) type Key = (usize, usize);
/// The list of a ComboBox, the row of tabs of a TabView.
pub(crate) const LIST: usize = 1;
/// The place of a row in its list, of a Tab among the tabs.
const PLACE: usize = 2;
/// The first option of a ComboBox; the others follow.
pub(crate) const OPTION: usize = 3;

/// One element of the mirror.
#[derive(Clone)]
pub(crate) struct Item {
    pub node: Weak<Node>,
    part: usize,
    pub parent: Key,
    pub role: &'static str,
    /// Of what is in sight, from the corner of the parent, in whole pixels.
    pub place: [i32; 4],
    pub state: u32,
    /// Slider, ProgressBar: value, least, most. ComboBox: the option in question, if above 0.
    /// A place in a list: which one from 1, of how many.
    pub value: [f64; 3],
    /// The size of the letters.
    #[cfg_attr(not(browser), allow(dead_code))]
    size: i32,
    /// The name, if it is not `text`.
    pub label: Rc<str>,
    pub text: Rc<str>,
    pub note: Rc<str>,
}

impl PartialEq for Item {
    fn eq(&self, o: &Item) -> bool {
        self.key() == o.key()
            && (self.parent, self.role, self.place, self.state, self.value, self.size)
                == (o.parent, o.role, o.place, o.state, o.value, o.size)
            && (&self.label, &self.text, &self.note) == (&o.label, &o.text, &o.note)
    }
}

impl Item {
    pub fn key(&self) -> Key {
        (self.node.as_ptr() as usize, self.part)
    }

    /// Is this the part `part` of the element at `node`?
    #[cfg_attr(not(browser), allow(dead_code))]
    pub fn is(&self, node: usize, part: usize) -> bool {
        self.key() == (node, part)
    }
}

/// An element that others lie in: its key and its corner.
#[derive(Clone, Copy)]
struct Around {
    key: Key,
    x: f32,
    y: f32,
}

const PAGE: Around = Around { key: (0, 0), x: 0.0, y: 0.0 };

struct Walk {
    items: Vec<Item>,
    /// Open lists lie over everything, so they come last.
    lists: Vec<NodeRc>,
}

/// What of the laid-out tree can be seen: all of it, or the open dialog that covers it.
pub(crate) fn describe(root: &NodeRc, dialog: Option<NodeRc>) -> Vec<Item> {
    let mut w = Walk { items: Vec::new(), lists: Vec::new() };
    let view = root.geom.get();
    let mut top = PAGE;
    if let Some(d) = dialog {
        let at = w.items.len();
        top = w.add(&d, 0, "dialog", PAGE, intersect(view, d.geom.get()));
        for c in shown_children(&d) {
            w.visit(&c, view, top, top);
        }
        w.name(at, &d, |w| w.items[1..].iter().find(|i| !i.text.is_empty()).map(|i| i.text.clone()));
    } else {
        w.visit(root, view, PAGE, PAGE);
    }
    for c in std::mem::take(&mut w.lists) {
        w.options(&c, view, top);
    }
    w.items
}

/// What screen readers were told last.
#[cfg(any(browser, reader))]
#[derive(Default)]
pub(crate) struct Told {
    pub items: Vec<Item>,
    focus: Weak<Node>,
    at: Option<Instant>,
    /// The picture has changed since.
    pub stale: bool,
}

/// The least time between two descriptions of the window.
#[cfg(any(browser, reader))]
const EVERY: Duration = Duration::from_millis(200);

#[cfg(any(browser, reader))]
impl Told {
    /// Describe the window if it has changed: at once when the focus has moved, otherwise not too
    /// often. Answers whether there is something to tell, or in what time there may be.
    pub fn refresh(&mut self, ui: &Ui) -> Result<bool, Duration> {
        let focus = ui.focused().map(Rc::downgrade).unwrap_or_default();
        let moved = !focus.ptr_eq(&self.focus);
        if !moved && !self.stale {
            return Ok(false);
        }
        let left = self.at.map_or(Duration::ZERO, |t| EVERY.saturating_sub(t.elapsed()));
        if !moved && !left.is_zero() {
            return Err(left);
        }
        let items = describe(&ui.root, ui.topmost_open_dialog());
        let news = moved || items != self.items;
        *self = Told { items, focus, at: Some(Instant::now()), stale: false };
        Ok(news)
    }
}

/// A property as text, without a copy.
fn words(n: &NodeRc, prop: &str) -> Rc<str> {
    match n.get(prop) {
        Value::Str(s) => s,
        v => v.to_string().into(),
    }
}

/// The first of the properties that says something.
fn first(n: &NodeRc, props: &[&str]) -> Rc<str> {
    props.iter().map(|p| words(n, p)).find(|t| !t.is_empty()).unwrap_or_default()
}

fn seen(r: Rect) -> bool {
    r.w > 0.0 && r.h > 0.0
}

/// The name of an icon in `n`: all that an element without words says.
fn icon(n: &NodeRc) -> Option<Rc<str>> {
    if n.kind() == "Icon" {
        return Some(first(n, &["accessibleName", "name"]));
    }
    laid_children(n).iter().find_map(icon)
}

/// How an element that takes text is called.
pub(crate) fn field_name(n: &NodeRc) -> Rc<str> {
    first(n, &["accessibleName", "tooltip", "placeholder"])
}

/// What else there is to say about it: what would be its name without `accessibleName`.
fn field_note(n: &NodeRc) -> Rc<str> {
    if words(n, "accessibleName").is_empty() { Rc::default() } else { first(n, &["tooltip", "placeholder"]) }
}

/// What an element that takes text holds.
pub(crate) fn field_text(n: &NodeRc) -> Rc<str> {
    let t = if n.kind() == "CodeEditor" { crate::code::text_in_sight(n).into() } else { words(n, "text") };
    if t.len() > LONGEST { t[..t.floor_char_boundary(LONGEST)].into() } else { t }
}

impl Walk {
    fn add(&mut self, n: &NodeRc, part: usize, role: &'static str, around: Around, r: Rect) -> Around {
        let (x0, y0) = (r.x.round(), r.y.round());
        let (x1, y1) = ((r.x + r.w).round(), (r.y + r.h).round());
        self.items.push(Item {
            node: Rc::downgrade(n),
            part,
            parent: around.key,
            role,
            place: [x0 - around.x, y0 - around.y, x1 - x0, y1 - y0].map(|v| v as i32),
            state: 0,
            value: [0.0; 3],
            size: 14,
            label: Rc::default(),
            text: Rc::default(),
            note: Rc::default(),
        });
        Around { key: (Rc::as_ptr(n) as usize, part), x: x0, y: y0 }
    }

    /// `accessibleName` names item `at`, else its text, else `other`. The tooltip explains it or, where
    /// there is nothing else to call it by, names it.
    fn name(&mut self, at: usize, n: &NodeRc, other: impl FnOnce(&Walk) -> Option<Rc<str>>) {
        let tip = words(n, "tooltip");
        let given = Some(words(n, "accessibleName")).filter(|t| !t.is_empty());
        let own = !self.items[at].text.is_empty();
        let label = given.or_else(|| if own { None } else { other(self) });
        let it = &mut self.items[at];
        match label {
            Some(l) => (it.label, it.note) = (l, tip),
            None if own => it.note = tip,
            None => it.label = tip,
        }
    }

    /// `inside`: where words go. `outside`: where elements that can be used go; differs inside
    /// something clickable, as a button can not hold another one.
    fn visit(&mut self, n: &NodeRc, clip: Rect, inside: Around, outside: Around) {
        // `ink` covers the descendants: most rows of a long list end here.
        if !n.get("visible").as_bool()
            || !seen(intersect(clip, n.ink.get()))
            || n.get("opacity").as_real() <= 0.0
            || n.state.borrow().exit_start.is_some()
        {
            return;
        }
        let geom = n.geom.get();
        let r = intersect(clip, geom);
        let at = self.items.len();
        let mut around = (inside, outside);
        if seen(r) {
            match n.kind() {
                "Text" => {
                    let text = words(n, "text");
                    if !text.is_empty() {
                        self.add(n, 0, "", inside, r);
                        self.items[at].text = text;
                        self.items[at].size = crate::layout::text_key(n, None).size as i32;
                    }
                }
                "Image" | "Svg" | "Icon" | "Canvas" | "Shader" | "Viewport3D" => {
                    if !first(n, &["accessibleName", "tooltip"]).is_empty() {
                        self.add(n, 0, "img", inside, r);
                        self.name(at, n, |_| None);
                    }
                }
                "Rectangle" if n.has_handler("clicked") => {
                    around.0 = self.add(n, 0, "button", outside, r);
                }
                "Rectangle" if !words(n, "accessibleName").is_empty() => {
                    let a = self.add(n, 0, "group", outside, r);
                    self.name(at, n, |_| None);
                    around = (a, a);
                }
                "ListView" => {
                    let a = self.add(n, 0, "list", outside, r);
                    self.name(at, n, |_| None);
                    return self.rows(n, intersect(clip, geom), a);
                }
                "TabView" => self.tabs(n, clip, outside),
                "Tab" => {
                    let a = self.add(n, 0, "tabpanel", outside, r);
                    self.items[at].label = words(n, "title");
                    around = (a, a);
                }
                _ => self.control(n, outside, r),
            }
        }
        if n.def.layout == weft_schema::Layout::Leaf {
            return;
        }
        let clip = if scrolls(n) || n.get("clip").as_bool() { r } else { clip };
        for c in laid_children(n).iter() {
            self.visit(c, clip, around.0, around.1);
        }
        if around.0.key != inside.key && self.items[at].role == "button" {
            let me = around.0.key;
            let told = self.items[at + 1..].iter().any(|i| i.parent == me);
            if told && words(n, "accessibleName").is_empty() {
                self.items[at].note = words(n, "tooltip");
            } else {
                let sign = if words(n, "tooltip").is_empty() { icon(n) } else { None };
                self.name(at, n, |_| sign);
            }
            self.disabled(at, n);
        }
    }

    fn disabled(&mut self, at: usize, n: &NodeRc) {
        if !n.get("enabled").as_bool() {
            self.items[at].state |= DISABLED;
        }
    }

    fn control(&mut self, n: &NodeRc, around: Around, r: Rect) {
        let role = match n.kind() {
            "Button" => "button",
            "Checkbox" => "checkbox",
            "Switch" => "switch",
            "RadioButton" => "radio",
            "TextInput" | "TextArea" | "CodeEditor" => "textbox",
            "ComboBox" => "combobox",
            "Slider" => "slider",
            "ProgressBar" => "progressbar",
            _ => return,
        };
        let at = self.items.len();
        self.add(n, 0, role, around, r);
        self.disabled(at, n);
        let it = &mut self.items[at];
        match role {
            "textbox" => {
                (it.label, it.text, it.note) = (field_name(n), field_text(n), field_note(n));
                it.state |= if n.kind() == "TextInput" { 0 } else { MULTILINE };
                it.state |= if n.get("readOnly").as_bool() { READ_ONLY } else { 0 };
            }
            "combobox" => {
                (it.label, it.text, it.note) = (field_name(n), words(n, "currentText"), field_note(n));
                if n.get("open").as_bool() {
                    it.state |= EXPANDED;
                    let chosen = usize::try_from(n.get("currentIndex").as_int()).ok();
                    it.value[0] = n.state.borrow().popup_hover.or(chosen).map_or(0.0, |i| (OPTION + i) as f64);
                    self.lists.push(n.clone());
                }
            }
            "slider" | "progressbar" => {
                it.value = ["value", "min", "max"].map(|p| n.get(p).as_real());
                self.name(at, n, |_| None);
            }
            _ => {
                it.text = words(n, "text");
                it.state |= if n.get("checked").as_bool() { CHECKED } else { 0 };
                self.name(at, n, |_| None);
            }
        }
    }

    fn rows(&mut self, n: &NodeRc, clip: Rect, list: Around) {
        let kids = laid_children(n);
        // Of a virtualized list only the rows in view are there.
        let (first, all) = match row_height(n) {
            Some(_) => (n.state.borrow().virt_first, n.state.borrow().virt_total),
            None => (0, kids.len()),
        };
        for (i, c) in kids.iter().enumerate() {
            let r = intersect(clip, c.geom.get());
            if !seen(r) {
                continue;
            }
            let at = self.items.len();
            let row = self.add(c, PLACE, "listitem", list, r);
            self.items[at].value = [(first + i + 1) as f64, all as f64, 0.0];
            self.visit(c, clip, row, row);
        }
    }

    fn tabs(&mut self, n: &NodeRc, clip: Rect, around: Around) {
        let places = tab_rects(n);
        let Some(last) = places.last() else { return };
        let head = Rect { w: last.x + last.w - n.geom.get().x, h: last.h, ..n.geom.get() };
        let head = intersect(clip, head);
        if !seen(head) {
            return;
        }
        let at = self.items.len();
        let list = self.add(n, LIST, "tablist", around, head);
        self.items[at].label = words(n, "accessibleName");
        let open = n.get("currentIndex").as_int();
        let tabs = n.children().into_iter().filter(|c| c.kind() == "Tab");
        for (i, (tab, r)) in tabs.zip(places).enumerate() {
            let at = self.items.len();
            self.add(&tab, PLACE, "tab", list, intersect(clip, r));
            self.items[at].text = words(&tab, "title");
            self.items[at].state = if i as i64 == open { SELECTED } else { 0 };
            self.disabled(at, n);
        }
    }

    fn options(&mut self, n: &NodeRc, clip: Rect, top: Around) {
        let r = popup_rect(n);
        let list = self.add(n, LIST, "listbox", top, intersect(clip, r));
        let chosen = n.get("currentIndex").as_int();
        for (i, o) in n.get("options").as_list().iter().enumerate() {
            let h = crate::layout::OPTION_H;
            let at = self.items.len();
            let r = Rect { y: r.y + 4.0 + i as f32 * h, h, ..r };
            self.add(n, OPTION + i, "option", list, intersect(clip, r));
            self.items[at].text = o.as_str().into();
            self.items[at].state = if i as i64 == chosen { SELECTED } else { 0 };
        }
    }
}

/// Between the fields of an item, and between items: control characters that no text needs.
#[cfg(any(browser, test))]
const FIELD: char = '\u{1f}';
#[cfg(any(browser, test))]
const ITEM: char = '\u{1e}';

/// The description as the page takes it: the element with the focus, then the items.
#[cfg(any(browser, test))]
pub(crate) fn written(items: &[Item], focus: Option<&NodeRc>) -> String {
    let mut out = String::with_capacity(items.len() * 64);
    let _ = write!(out, "{}.0", focus.map_or(0, |f| Rc::as_ptr(f) as usize));
    for i in items {
        let (id, part) = i.key();
        let _ = write!(out, "{ITEM}{id}.{part}{FIELD}{}.{}{FIELD}{}", i.parent.0, i.parent.1, i.role);
        for v in i.place.into_iter().chain([i.size, i.state as i32]) {
            let _ = write!(out, "{FIELD}{v}");
        }
        for v in i.value {
            let _ = write!(out, "{FIELD}{v}");
        }
        for t in [&i.label, &i.text, &i.note] {
            out.push(FIELD);
            if t.contains([FIELD, ITEM]) {
                out.extend(t.chars().filter(|c| ![FIELD, ITEM].contains(c)));
            } else {
                out.push_str(t);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::Ui;

    fn node(kind: &str, props: &[(&str, Value)], kids: &[&NodeRc]) -> NodeRc {
        let n = Node::new(weft_schema::element(kind).unwrap(), kind);
        for (name, v) in props {
            n.set(name, v.clone());
        }
        for k in kids {
            n.add_child((*k).clone());
        }
        n
    }

    fn text(t: &str) -> NodeRc {
        node("Text", &[("text", Value::str(t))], &[])
    }

    fn at(y: f64, w: f64, h: f64) -> [(&'static str, Value); 4] {
        [("x", 10.0), ("y", y), ("width", w), ("height", h)].map(|(n, v)| (n, Value::Real(v)))
    }

    fn window(kids: &[&NodeRc]) -> Ui {
        let mut ui = Ui::new(node("Window", &[("width", Value::Real(300.0)), ("height", Value::Real(400.0))], kids));
        ui.update();
        ui
    }

    fn seen_in(ui: &mut Ui) -> Vec<Item> {
        ui.update();
        describe(&ui.root, ui.topmost_open_dialog())
    }

    /// Role, name, and text of each item.
    fn told(items: &[Item]) -> Vec<String> {
        items.iter().map(|i| format!("{} {}|{}", i.role, i.label, i.text)).collect()
    }

    #[test]
    fn controls_have_names_and_states() {
        let field = node("TextInput", &[("placeholder", Value::str("Name")), ("text", Value::str("Ann"))], &[]);
        let check = node("Checkbox", &[("text", Value::str("Agree")), ("checked", Value::Bool(true))], &[]);
        let button = node(
            "Button",
            &[("text", Value::str("OK")), ("tooltip", Value::str("Saves")), ("enabled", Value::Bool(false))],
            &[],
        );
        let bar = node("ProgressBar", &[("value", Value::Real(0.5)), ("tooltip", Value::str("Done"))], &[]);
        let area = node("TextArea", &[], &[]);
        let mut ui = window(&[&field, &check, &button, &bar, &area]);
        let items = seen_in(&mut ui);
        assert_eq!(
            told(&items),
            ["textbox Name|Ann", "checkbox |Agree", "button |OK", "progressbar Done|", "textbox |"]
        );
        assert_eq!(items.iter().map(|i| i.state).collect::<Vec<_>>(), [0, CHECKED, DISABLED, 0, MULTILINE]);
        assert_eq!((&*items[2].note, items[3].value), ("Saves", [0.5, 0.0, 1.0]));
        assert!(items == seen_in(&mut ui), "nothing has changed");
        check.set("checked", false);
        assert!(items != seen_in(&mut ui));
    }

    #[test]
    fn the_name_given_by_the_program_comes_first() {
        let named = |kind: &str, name: &str, more: &[(&str, Value)], kids: &[&NodeRc]| {
            let n = node(kind, more, kids);
            n.set("accessibleName", Value::str(name));
            n
        };
        let tip = || ("tooltip", Value::str("tip"));
        let button = named("Button", "Save the file", &[("text", Value::str("OK")), tip()], &[]);
        let field = named("TextInput", "City", &[("placeholder", Value::str("Tashkent"))], &[]);
        let slider = named("Slider", "Volume", &[tip()], &[]);
        let chart = named("Canvas", "Sales by month", &at(120.0, 50.0, 20.0), &[]);
        let card = named("Rectangle", "Ann, a friend", &at(150.0, 100.0, 40.0), &[&text("Ann")]);
        card.on("clicked", |_| {});
        let part = named("Rectangle", "Totals", &at(200.0, 100.0, 40.0), &[&text("5")]);
        let items = seen_in(&mut window(&[&button, &field, &slider, &chart, &card, &part]));
        assert_eq!(
            told(&items),
            [
                "button Save the file|OK",
                "textbox City|",
                "slider Volume|",
                "img Sales by month|",
                "button Ann, a friend|",
                " |Ann",
                "group Totals|",
                " |5"
            ]
        );
        assert_eq!([0, 1, 2, 3].map(|i| items[i].note.to_string()), ["tip", "Tashkent", "tip", ""]);
    }

    #[test]
    fn a_card_is_a_button_with_its_words() {
        let inner = node("Button", &[("text", Value::str("Delete"))], &[]);
        let card = node("Rectangle", &at(20.0, 200.0, 100.0), &[&text("Title"), &inner]);
        let sign = node("Icon", &[("name", Value::str("trash"))], &[]);
        let bare = node("Rectangle", &at(150.0, 40.0, 40.0), &[&sign]);
        for n in [&card, &bare] {
            n.on("clicked", |_| {});
        }
        let items = seen_in(&mut window(&[&card, &bare]));
        assert_eq!(told(&items), ["button |", " |Title", "button |Delete", "button trash|"]);
        assert_eq!(items[1].parent, items[0].key(), "words are inside");
        assert_eq!(items[2].parent, PAGE.key, "a button is not inside a button");
        assert_eq!((items[0].place, items[1].place[0]), ([10, 20, 200, 100], 0));
    }

    #[test]
    fn only_what_is_in_sight() {
        let rows: Vec<_> = (0..50).map(|i| text(&format!("row {i}"))).collect();
        let list = node("ListView", &at(0.0, 100.0, 60.0), &rows.iter().collect::<Vec<_>>());
        let hidden = node("Text", &[("text", Value::str("hidden")), ("visible", Value::Bool(false))], &[]);
        let clear = node("Column", &[("opacity", Value::Real(0.0))], &[&text("clear")]);
        let dialog = node("Dialog", &[], &[&text("Sure?")]);
        let mut ui = window(&[&list, &hidden, &clear, &dialog]);
        let items = seen_in(&mut ui);
        assert_eq!(told(&items)[..3], ["list |", "listitem |", " |row 0"]);
        assert_eq!(items[1].value, [1.0, 50.0, 0.0]);
        let bottom = |i: &Item| i.place[1] + i.place[3];
        assert!(items.len() < 15 && items[1..].iter().all(|i| bottom(i) <= 60), "{:?}", told(&items));
        ui.wheel(20.0, 20.0, 1e6);
        assert_eq!(&*seen_in(&mut ui).last().unwrap().text, "row 49");
        dialog.set("open", true);
        assert_eq!(told(&seen_in(&mut ui)), ["dialog Sure?|", " |Sure?"]);
    }

    #[test]
    fn a_screen_reader_acts_by_name() {
        let options = Value::List(Rc::new(vec![Value::str("a"), Value::str("b")]));
        let combo = node("ComboBox", &[("options", options)], &[]);
        let tab = |t: &str| node("Tab", &[("title", Value::str(t))], &[&text(t)]);
        let (one, two) = (tab("one"), tab("two"));
        let tabs = node("TabView", &[("height", Value::Real(80.0))], &[&one, &two]);
        let field = node("TextInput", &[("text", Value::str("abc"))], &[]);
        let slider = node("Slider", &[], &[]);
        let mut ui = window(&[&combo, &tabs, &field, &slider]);
        ui.press_by_name(&combo, None);
        let items = seen_in(&mut ui);
        assert_eq!(items[0].state, EXPANDED);
        assert_eq!(told(&items)[items.len() - 3..], ["listbox |", "option |a", "option |b"]);
        assert!(items.last().unwrap().is(Rc::as_ptr(&combo) as usize, OPTION + 1));
        ui.press_by_name(&combo, Some(1));
        ui.press_by_name(&two, None);
        ui.press_by_name(&field, None);
        ui.slide_by_name(&slider, 9.0);
        let items = seen_in(&mut ui);
        assert_eq!(
            told(&items),
            ["combobox |b", "tablist |", "tab |one", "tab |two", "tabpanel two|", " |two", "textbox |abc", "slider |"]
        );
        assert_eq!((items[3].state, items[7].value[0]), (SELECTED, 1.0));
        ui.text_input("d");
        assert_eq!(field.text("text"), "abcd", "the caret is at the end");
    }

    #[test]
    fn the_description_is_divided_by_signs_that_no_text_has() {
        let odd = text("a\u{1e}b\u{1f}c");
        let mut ui = window(&[&odd]);
        let all = written(&seen_in(&mut ui), Some(&odd));
        let items: Vec<_> = all.split(ITEM).collect();
        let fields: Vec<_> = items[1].split(FIELD).collect();
        assert_eq!((items.len(), fields.len(), fields[13]), (2, 15, "abc"));
        assert_eq!(fields[0], items[0], "the text has the focus");
    }
}
