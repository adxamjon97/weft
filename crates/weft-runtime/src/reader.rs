//! The screen readers of the system. What `mirror.rs` says of a window becomes a tree of AccessKit,
//! which speaks UI Automation on Windows, NSAccessibility on macOS and AT-SPI on Linux. The tree is
//! made only after a screen reader has asked for it.

use std::collections::HashMap;
use std::time::Instant;

use accesskit::{
    Action, ActionData, ActionRequest, Affine, HasPopup, Node, NodeId, Rect, Role, TextPosition, TextSelection,
    Toggled, TreeId, TreeInfo, TreeUpdate,
};
use accesskit_winit::{Adapter, WindowEvent as Asked};
use unicode_segmentation::UnicodeSegmentation;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::window::Window;

use crate::mirror::{self, Item, Key, Told};
use crate::node::NodeRc;
use crate::ui::Ui;

const ROOT: NodeId = NodeId(0);
/// Into how many steps `Increment` divides a slider.
const STEPS: f64 = 20.0;
/// The first line of a field; the others follow.
const LINE: usize = 1;

pub(crate) struct Reader {
    adapter: Adapter,
    /// A screen reader is listening.
    on: bool,
    told: Told,
    /// What it was told with besides the items.
    head: Option<Head>,
}

/// The title, the scale, the caret of the focused field and the other end of its selection.
type Head = (String, f32, Option<(usize, usize)>);

impl Reader {
    /// `window` has not been shown yet.
    pub fn new<T: From<accesskit_winit::Event> + Send>(
        el: &ActiveEventLoop,
        window: &Window,
        proxy: EventLoopProxy<T>,
    ) -> Reader {
        let adapter = Adapter::with_event_loop_proxy(el, window, proxy);
        Reader { adapter, on: false, told: Told::default(), head: None }
    }

    pub fn window_event(&mut self, window: &Window, e: &WindowEvent) {
        self.adapter.process_event(window, e);
    }

    pub fn painted(&mut self) {
        self.told.stale = true;
    }

    pub fn asked(&mut self, what: Asked, ui: &mut Ui) {
        match what {
            Asked::InitialTreeRequested => (self.on, self.told, self.head) = (true, Told::default(), None),
            Asked::AccessibilityDeactivated => (self.on, self.told) = (false, Told::default()),
            Asked::ActionRequested(r) => act(&self.told.items, &r, ui),
        }
    }

    /// Tell what has changed. Answers when there is something left to tell.
    pub fn tell(&mut self, ui: &Ui, scale: f32) -> Option<Instant> {
        if !self.on {
            return None;
        }
        let head = Some((ui.title(), scale, ui.focused().and_then(caret)));
        let other = head != self.head;
        self.told.stale |= other;
        match self.told.refresh(ui) {
            Err(left) => return Some(Instant::now() + left),
            Ok(news) if news || other => {
                let items = &self.told.items;
                self.adapter.update_if_active(|| tree(items, ui.focused(), &ui.title(), (ui.width, ui.height), scale));
                self.head = head;
            }
            Ok(_) => {}
        }
        None
    }
}

/// The parts of an element take the numbers after its address: far fewer than the bytes it lies on,
/// so that no two items share one. The system gives a program addresses of up to 48 bits.
fn id((node, part): Key) -> NodeId {
    NodeId(((node as u64) << 16) + part as u64)
}

/// Where the caret of a field is, and where its selection began, in bytes. A CodeEditor tells only
/// the lines in sight, so its caret has no place in them.
fn caret(n: &NodeRc) -> Option<(usize, usize)> {
    let st = n.state.borrow();
    matches!(n.kind(), "TextInput" | "TextArea").then(|| (st.caret, st.sel_anchor.unwrap_or(st.caret)))
}

/// What the caret goes over at once, with its place in the line. AccessKit takes lengths of one byte,
/// so a letter with too many signs over it falls into parts.
fn letters(line: &str) -> Vec<(usize, u8)> {
    let mut out = Vec::new();
    for (at, g) in line.grapheme_indices(true) {
        match u8::try_from(g.len()) {
            Ok(len) => out.push((at, len)),
            Err(_) => out.extend(g.char_indices().map(|(i, c)| (at + i, c.len_utf8() as u8))),
        }
    }
    out
}

/// The text of field `n` by lines, so that a screen reader can go through it.
fn lines(i: &Item, n: &mut Node, caret: Option<(usize, usize)>) -> Vec<(NodeId, Node)> {
    let mut out = Vec::new();
    // Of the caret and of the start of the selection: the line and the letter in it.
    let mut ends = [None; 2];
    let mut from = 0;
    let last = if i.text.is_empty() || i.text.ends_with('\n') { Some("") } else { None };
    for (k, line) in i.text.split_inclusive('\n').chain(last).enumerate() {
        let node = id((i.key().0, LINE + k));
        let letters = letters(line);
        let nth = |at: usize| letters.partition_point(|l| l.0 < at);
        let mut run = Node::new(Role::TextRun);
        if let Some(b) = n.bounds() {
            run.set_bounds(b);
        }
        run.set_value(line);
        run.set_character_lengths(letters.iter().map(|l| l.1).collect::<Vec<_>>());
        let words = line.split_word_bound_indices().filter(|(_, w)| !w.trim().is_empty());
        run.set_word_starts(words.filter_map(|(at, _)| u8::try_from(nth(at)).ok()).collect::<Vec<_>>());
        if let Some((caret, start)) = caret {
            for (end, at) in ends.iter_mut().zip([caret, start]) {
                if at >= from {
                    *end = Some(TextPosition { node, character_index: nth(at - from) });
                }
            }
        }
        from += line.len();
        n.push_child(node);
        out.push((node, run));
    }
    if let [Some(focus), Some(anchor)] = ends {
        n.set_text_selection(TextSelection { anchor, focus });
    }
    out
}

fn act(items: &[Item], r: &ActionRequest, ui: &mut Ui) {
    let Some(i) = items.iter().find(|i| id(i.key()) == r.target_node) else { return };
    let Some(n) = i.node.upgrade() else { return };
    let step = (n.real("max") - n.real("min")) as f64 / STEPS;
    match (r.action, &r.data) {
        (Action::Click, _) => ui.press_by_name(&n, i.key().1.checked_sub(mirror::OPTION)),
        (Action::Focus, _) => ui.focus_by_name(&n),
        (Action::Increment, _) => ui.slide_by_name(&n, n.get("value").as_real() + step),
        (Action::Decrement, _) => ui.slide_by_name(&n, n.get("value").as_real() - step),
        (Action::SetValue, Some(ActionData::NumericValue(v))) => ui.slide_by_name(&n, *v),
        _ => {}
    }
}

fn tree(items: &[Item], focus: Option<&NodeRc>, title: &str, size: (f32, f32), scale: f32) -> TreeUpdate {
    let mut root = Node::new(Role::Window);
    root.set_label(title);
    root.set_bounds(Rect::new(0.0, 0.0, size.0 as f64, size.1 as f64));
    root.set_transform(Affine::scale(scale as f64));
    let mut nodes = vec![(ROOT, root)];
    // Where each item is in `nodes`, and its corner in the window.
    let mut places: HashMap<Key, (usize, f64, f64)> = HashMap::new();
    for i in items {
        let (parent, x, y) = places.get(&i.parent).copied().unwrap_or_default();
        let (x, y) = (x + i.place[0] as f64, y + i.place[1] as f64);
        places.insert(i.key(), (nodes.len(), x, y));
        let mut n = node(i);
        n.set_bounds(Rect::new(x, y, x + i.place[2] as f64, y + i.place[3] as f64));
        let around = &mut nodes[parent].1;
        let (nth, all) = match i.role {
            "listitem" => (i.value[0] as usize - 1, i.value[1] as usize),
            _ => (around.children().len(), around.children().len() + 1),
        };
        if matches!(i.role, "listitem" | "option" | "tab") {
            n.set_position_in_set(nth);
            around.set_size_of_set(all);
        }
        around.push_child(id(i.key()));
        let mut within = Vec::new();
        if i.role == "textbox" {
            let own = focus.filter(|f| i.is(std::rc::Rc::as_ptr(f) as usize, 0));
            within = lines(i, &mut n, own.and_then(caret));
        }
        nodes.push((id(i.key()), n));
        nodes.append(&mut within);
    }
    // A list is gone through by its rows, so each is called by what is written in it.
    let mut row = None;
    for i in items {
        match i.role {
            "listitem" => row = Some(i.key()),
            "" => {
                if let Some(k) = row.filter(|k| *k == i.parent) {
                    let n = &mut nodes[places[&k].0].1;
                    let name = [n.label().unwrap_or_default(), &i.text].join(" ");
                    n.set_label(name.trim_start());
                }
            }
            _ => {}
        }
    }
    for i in items.iter().filter(|i| i.state & mirror::EXPANDED != 0) {
        let chosen = (i.key().0, i.value[0] as usize);
        let at = places[&i.key()].0;
        if places.contains_key(&chosen) && chosen.1 >= mirror::OPTION {
            nodes[at].1.set_active_descendant(id(chosen));
        }
        nodes[at].1.push_controlled(id((i.key().0, mirror::LIST)));
    }
    let focus = focus.map(|f| (std::rc::Rc::as_ptr(f) as usize, 0)).filter(|k| places.contains_key(k));
    TreeUpdate { nodes, tree: Some(TreeInfo::new(ROOT)), tree_id: TreeId::ROOT, focus: focus.map_or(ROOT, id) }
}

fn node(i: &Item) -> Node {
    let has = |bit| i.state & bit != 0;
    let mut n = Node::new(match i.role {
        "button" => Role::Button,
        "checkbox" => Role::CheckBox,
        "switch" => Role::Switch,
        "radio" => Role::RadioButton,
        "textbox" if has(mirror::MULTILINE) => Role::MultilineTextInput,
        "textbox" => Role::TextInput,
        "combobox" => Role::ComboBox,
        "slider" => Role::Slider,
        "progressbar" => Role::ProgressIndicator,
        "img" => Role::Image,
        "list" => Role::List,
        "listitem" => Role::ListItem,
        "listbox" => Role::ListBox,
        "option" => Role::ListBoxOption,
        "tablist" => Role::TabList,
        "tab" => Role::Tab,
        "tabpanel" => Role::TabPanel,
        "dialog" => Role::Dialog,
        "group" => Role::Group,
        _ => Role::Label,
    });
    match i.role {
        "" | "textbox" | "combobox" => n.set_value(&*i.text),
        "checkbox" | "switch" | "radio" => n.set_toggled(Toggled::from(has(mirror::CHECKED))),
        "tab" | "option" => n.set_selected(has(mirror::SELECTED)),
        "dialog" => n.set_modal(),
        "slider" | "progressbar" => {
            n.set_numeric_value(i.value[0]);
            n.set_min_numeric_value(i.value[1]);
            n.set_max_numeric_value(i.value[2]);
        }
        _ => {}
    }
    let named = matches!(i.role, "" | "textbox" | "combobox");
    let name = if i.label.is_empty() && !named { &i.text } else { &i.label };
    if !name.is_empty() {
        n.set_label(&**name);
    }
    if !i.note.is_empty() {
        n.set_description(&*i.note);
    }
    if i.role == "combobox" {
        n.set_has_popup(HasPopup::Listbox);
        n.set_expanded(has(mirror::EXPANDED));
    }
    if has(mirror::READ_ONLY) {
        n.set_read_only();
    }
    if has(mirror::DISABLED) {
        n.set_disabled();
        return n;
    }
    match i.role {
        "slider" => {
            n.set_numeric_value_step((i.value[2] - i.value[1]) / STEPS);
            for a in [Action::SetValue, Action::Increment, Action::Decrement] {
                n.add_action(a);
            }
        }
        "tab" | "option" => n.add_action(Action::Click),
        "button" | "checkbox" | "switch" | "radio" | "textbox" | "combobox" => {
            n.add_action(Action::Click);
            n.add_action(Action::Focus);
        }
        _ => {}
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::Node as Element;
    use crate::value::Value;

    fn element(kind: &str, props: &[(&str, Value)]) -> NodeRc {
        let n = Element::new(weft_schema::element(kind).unwrap(), kind);
        for (name, v) in props {
            n.set(name, v.clone());
        }
        n
    }

    fn told(ui: &mut Ui) -> (Vec<Item>, TreeUpdate) {
        ui.update();
        let items = mirror::describe(&ui.root, ui.topmost_open_dialog());
        let t = tree(&items, ui.focused(), "title", (300.0, 400.0), 2.0);
        (items, t)
    }

    fn request(action: Action, target_node: NodeId, data: Option<ActionData>) -> ActionRequest {
        ActionRequest { action, target_tree: TreeId::ROOT, target_node, data }
    }

    #[test]
    fn a_window_becomes_a_tree_and_does_what_is_asked() {
        let s = Value::str;
        let options = Value::List(std::rc::Rc::new(vec![s("a"), s("b")]));
        let check = element("Checkbox", &[("text", s("Agree"))]);
        let slider = element("Slider", &[("accessibleName", s("Volume")), ("max", Value::Real(10.0))]);
        let combo = element("ComboBox", &[("options", options), ("placeholder", s("Size"))]);
        let off = element("Button", &[("text", s("Send")), ("enabled", Value::Bool(false))]);
        let list = element("ListView", &[]);
        for t in ["x", "y"] {
            list.add_child(element("Text", &[("text", s(t))]));
        }
        let root = element("Window", &[("width", Value::Real(300.0)), ("height", Value::Real(400.0))]);
        for n in [&check, &slider, &combo, &off, &list] {
            root.add_child(n.clone());
        }
        let mut ui = Ui::new(root);
        let (items, t) = told(&mut ui);
        let find = |t: &TreeUpdate, role| {
            t.nodes.iter().find(|n| n.1.role() == role).cloned().unwrap_or_else(|| panic!("{role:?}"))
        };
        let (_, window) = &t.nodes[0];
        assert_eq!((window.role(), window.label(), window.children().len()), (Role::Window, Some("title"), 5));
        assert_eq!((window.transform(), t.focus), (Some(&Affine::scale(2.0)), ROOT));
        let (check_id, c) = find(&t, Role::CheckBox);
        assert_eq!((c.label(), c.toggled()), (Some("Agree"), Some(Toggled::False)));
        let (slider_id, c) = find(&t, Role::Slider);
        assert_eq!((c.label(), c.numeric_value(), c.max_numeric_value()), (Some("Volume"), Some(0.0), Some(10.0)));
        assert!(c.supports_action(Action::SetValue));
        let c = find(&t, Role::Button).1;
        assert!(c.is_disabled() && !c.supports_action(Action::Click));
        let rows: Vec<_> = t.nodes.iter().filter(|n| n.1.role() == Role::ListItem).collect();
        assert_eq!(rows.iter().map(|r| r.1.position_in_set()).collect::<Vec<_>>(), [Some(0), Some(1)]);
        assert_eq!(rows[1].1.label(), Some("y"));
        assert_eq!(find(&t, Role::List).1.size_of_set(), Some(2));
        let (b, geom) = (rows[1].1.bounds().unwrap(), list.children()[1].geom.get());
        assert_eq!((b.x0, b.y0), (geom.x.round() as f64, geom.y.round() as f64), "from the corner of the window");

        act(&items, &request(Action::Click, check_id, None), &mut ui);
        act(&items, &request(Action::Increment, slider_id, None), &mut ui);
        assert_eq!((check.get("checked"), slider.get("value")), (Value::Bool(true), Value::Real(0.5)));
        act(&items, &request(Action::SetValue, slider_id, Some(ActionData::NumericValue(99.0))), &mut ui);
        act(&items, &request(Action::Click, NodeId(12345), None), &mut ui);
        assert_eq!(slider.get("value"), Value::Real(10.0));
        assert_eq!(told(&mut ui).1.focus, check_id);

        act(&items, &request(Action::Click, find(&t, Role::ComboBox).0, None), &mut ui);
        ui.key(crate::ui::Key::Down);
        let (items, t) = told(&mut ui);
        let options: Vec<_> = t.nodes.iter().filter(|n| n.1.role() == Role::ListBoxOption).collect();
        let c = find(&t, Role::ComboBox).1;
        assert_eq!((c.is_expanded(), c.active_descendant()), (Some(true), Some(options[0].0)));
        act(&items, &request(Action::Click, options[1].0, None), &mut ui);
        let c = find(&told(&mut ui).1, Role::ComboBox).1;
        assert_eq!((c.value(), c.is_expanded(), c.label()), (Some("b"), Some(false), Some("Size")));
    }

    #[test]
    fn a_field_is_read_by_letters() {
        let area = element("TextArea", &[("text", Value::str("одно, два\nе\u{301}\n"))]);
        let root = element("Window", &[("width", Value::Real(300.0)), ("height", Value::Real(400.0))]);
        root.add_child(area.clone());
        let mut ui = Ui::new(root);
        ui.focus_by_name(&area);
        let selection = |ui: &mut Ui| {
            let t = told(ui).1;
            let field = t.nodes.iter().find(|n| n.1.role() == Role::MultilineTextInput).unwrap().1.clone();
            let s = *field.text_selection().unwrap();
            let line = |p: TextPosition| (field.children().iter().position(|c| *c == p.node), p.character_index);
            (line(s.focus), line(s.anchor))
        };
        assert_eq!(selection(&mut ui), ((Some(2), 0), (Some(2), 0)), "the empty line at the end");
        ui.key(crate::ui::Key::Left);
        assert_eq!(selection(&mut ui).0, (Some(1), 1));
        ui.key(crate::ui::Key::Up);
        ui.key(crate::ui::Key::SelectRight);
        let (focus, anchor) = selection(&mut ui);
        assert_eq!((focus.0, anchor.0, focus.1), (Some(0), Some(0), anchor.1 + 1));
        let t = told(&mut ui).1;
        let lines: Vec<_> = t.nodes.iter().filter(|n| n.1.role() == Role::TextRun).map(|n| &n.1).collect();
        assert_eq!(lines.iter().map(|l| l.value().unwrap()).collect::<String>(), area.text("text"));
        assert_eq!(lines[1].character_lengths(), [4, 1]);
        assert_eq!(lines[0].word_starts(), [0, 4, 6]);

        let tall = format!("a{}b", "\u{301}".repeat(200));
        let l = letters(&tall);
        assert_eq!((l.iter().map(|l| l.1 as usize).sum::<usize>(), l.last()), (tall.len(), Some(&(401, 1))));
    }

    #[test]
    fn no_two_items_share_a_number() {
        let (a, next) = (0x7fff_ffff_f000, 0x7fff_ffff_f000 + size_of::<Element>());
        assert!(id((a, mirror::OPTION + 100_000)) < id((next, 0)));
    }
}
