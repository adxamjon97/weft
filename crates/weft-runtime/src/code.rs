//! `CodeEditor`: text of a program with line numbers, colours, breakpoints and marks.
//! Only the visible lines are shaped and painted, so the length of the file does not matter.
//! Colours come from the host: see [`set_highlighter`].

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use cosmic_text::{Attrs, Buffer, Color, Family, Metrics, Shaping, Wrap};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::autoscroll::Content;
use crate::clipboard;
use crate::history::{Edit, History};
use crate::node::{NodeRc, Rect};
use crate::paint::Painter;
use crate::text::{self, is_word};
use crate::ui::Key;
use crate::value::Value;

/// Finds the coloured parts of one line: pushes (first byte, end byte, colour number from `colors`), in order.
/// Gets the state the line above ended in (0 at the top) and returns its own, for strings and comments of many lines.
pub type Highlighter = fn(line: &str, state: u32, spans: &mut Vec<(usize, usize, u8)>) -> u32;

thread_local! {
    static LANGUAGES: RefCell<HashMap<String, Highlighter>> = RefCell::new(HashMap::new());
}

/// Colours for `CodeEditor { language: "<name>" }`.
pub fn set_highlighter(language: &str, f: Highlighter) {
    LANGUAGES.with(|l| l.borrow_mut().insert(language.to_string(), f));
}

const TAB: usize = 4;
/// Room for the breakpoint, before the line numbers.
const POINT_W: f32 = 24.0;
const BAR_W: f32 = 12.0;

/// Line and byte in it.
type Pos = (usize, usize);

#[derive(Clone, Copy, PartialEq)]
enum Drag {
    No,
    Select,
    Bar,
}

/// The state of one editor.
pub struct Code {
    /// The last text taken from the property or given to it.
    text: Rc<str>,
    lines: Vec<String>,
    /// State of the highlighter at the start of each line; known up to its length.
    states: Vec<u32>,
    caret: Pos,
    anchor: Option<Pos>,
    /// The column Up and Down keep to.
    goal: Option<usize>,
    history: History<Pos>,
    scroll: (f32, f32),
    reveal: bool,
    debug_line: i64,
    drag: Drag,
    clicks: text::Clicks<Pos>,
    shaped: HashMap<u64, Buffer>,
}

impl Default for Code {
    fn default() -> Code {
        Code {
            text: "".into(),
            lines: vec![String::new()],
            states: vec![],
            caret: (0, 0),
            anchor: None,
            goal: None,
            history: History::default(),
            scroll: (0.0, 0.0),
            reveal: false,
            debug_line: 0,
            drag: Drag::No,
            clicks: text::Clicks::default(),
            shaped: HashMap::new(),
        }
    }
}

/// Signs of a line as a reader counts them (a letter with its accents, an emoji of several
/// parts): byte, sign, first column on the screen and the column after it.
fn cells(line: &str) -> impl Iterator<Item = (usize, &str, usize, usize)> {
    let mut col = 0;
    line.grapheme_indices(true).map(move |(i, sign)| {
        let from = col;
        col = match sign {
            "\t" => (from / TAB + 1) * TAB,
            // Chinese letters and emoji take two columns.
            _ => from + if sign.is_ascii() { 1 } else { sign.width().max(1) },
        };
        (i, sign, from, col)
    })
}

/// Column on the screen of byte `at`.
fn column(line: &str, at: usize) -> usize {
    cells(line).take_while(|(i, sign, ..)| i + sign.len() <= at).last().map_or(0, |x| x.3)
}

/// The byte closest to a column on the screen.
fn byte_at(line: &str, col: f32) -> usize {
    cells(line).find(|(.., from, to)| col < (from + to) as f32 / 2.0).map_or(line.len(), |x| x.0)
}

fn indent(line: &str) -> &str {
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}

impl Code {
    fn end(&self) -> Pos {
        let l = self.lines.len() - 1;
        (l, self.lines[l].len())
    }

    fn clamp(&self, p: Pos) -> Pos {
        let l = p.0.min(self.lines.len() - 1);
        let mut b = p.1.min(self.lines[l].len());
        while !self.lines[l].is_char_boundary(b) {
            b -= 1;
        }
        (l, b)
    }

    fn selection(&self) -> Option<(Pos, Pos)> {
        let a = self.anchor?;
        (a != self.caret).then(|| (a.min(self.caret), a.max(self.caret)))
    }

    fn slice(&self, a: Pos, b: Pos) -> String {
        if a.0 == b.0 {
            return self.lines[a.0][a.1..b.1].to_string();
        }
        let mut s = self.lines[a.0][a.1..].to_string();
        for l in &self.lines[a.0 + 1..b.0] {
            s.push('\n');
            s.push_str(l);
        }
        s.push('\n');
        s.push_str(&self.lines[b.0][..b.1]);
        s
    }

    /// Puts `new` in place of a..b without a trace in the history; returns where it ends.
    fn splice(&mut self, a: Pos, b: Pos, new: &str) -> Pos {
        let tail = self.lines[b.0][b.1..].to_string();
        let mut add: Vec<String> = new.split('\n').map(String::from).collect();
        add[0].insert_str(0, &self.lines[a.0][..a.1]);
        let end = (a.0 + add.len() - 1, add.last().map_or(0, String::len));
        if let Some(l) = add.last_mut() {
            l.push_str(&tail);
        }
        self.lines.splice(a.0..=b.0, add);
        self.states.truncate(a.0 + 1);
        end
    }

    fn replace(&mut self, a: Pos, b: Pos, new: &str) {
        let removed = self.slice(a, b);
        let before = (self.caret, self.anchor);
        self.caret = self.splice(a, b, new);
        self.anchor = None;
        self.history.push(Edit { at: a, removed, inserted: new.to_string(), before }, Self::end_of);
    }

    /// Typed or pasted text, over the selection if there is one.
    fn insert(&mut self, new: &str) {
        let (a, b) = self.selection().unwrap_or((self.caret, self.caret));
        self.replace(a, b, new);
    }

    fn end_of(at: Pos, text: &str) -> Pos {
        match text.rsplit_once('\n') {
            Some((head, last)) => (at.0 + head.matches('\n').count() + 1, last.len()),
            None => (at.0, at.1 + text.len()),
        }
    }

    fn undo(&mut self) -> bool {
        let Some(e) = self.history.undo.pop() else { return false };
        self.splice(e.at, Self::end_of(e.at, &e.inserted), &e.removed);
        (self.caret, self.anchor) = e.before;
        self.history.redo.push(e);
        true
    }

    fn redo(&mut self) -> bool {
        let Some(e) = self.history.redo.pop() else { return false };
        self.caret = self.splice(e.at, Self::end_of(e.at, &e.removed), &e.inserted);
        self.anchor = None;
        self.history.undo.push(e);
        true
    }

    fn left(&self, p: Pos) -> Pos {
        match self.lines[p.0][..p.1].grapheme_indices(true).next_back() {
            Some((i, _)) => (p.0, i),
            None if p.0 > 0 => (p.0 - 1, self.lines[p.0 - 1].len()),
            None => p,
        }
    }

    fn right(&self, p: Pos) -> Pos {
        match self.lines[p.0][p.1..].graphemes(true).next() {
            Some(c) => (p.0, p.1 + c.len()),
            None if p.0 + 1 < self.lines.len() => (p.0 + 1, 0),
            None => p,
        }
    }

    fn word_left(&self, p: Pos) -> Pos {
        if p.1 == 0 {
            return self.left(p);
        }
        (p.0, text::word_left(&self.lines[p.0], p.1))
    }

    fn word_right(&self, p: Pos) -> Pos {
        let line = &self.lines[p.0];
        if p.1 == line.len() {
            return self.right(p);
        }
        (p.0, text::word_right(line, p.1))
    }

    /// The word around a place.
    fn word(&self, p: Pos) -> (Pos, Pos) {
        let l = &self.lines[p.0];
        let (a, b) = text::word(l, p.1);
        ((p.0, a), (p.0, b))
    }

    fn vertical(&mut self, by: isize) -> Pos {
        let goal = *self.goal.get_or_insert(column(&self.lines[self.caret.0], self.caret.1));
        let l = (self.caret.0 as isize + by).clamp(0, self.lines.len() as isize - 1) as usize;
        (l, byte_at(&self.lines[l], goal as f32))
    }

    /// Lines of the selection; the last one does not count when nothing of it is taken.
    fn block(&self) -> (usize, usize) {
        match self.selection() {
            Some((a, b)) => (a.0, if b.1 == 0 && b.0 > a.0 { b.0 - 1 } else { b.0 }),
            None => (self.caret.0, self.caret.0),
        }
    }

    /// Changes whole lines as one step and keeps them selected.
    fn change_lines(&mut self, f: impl Fn(&str) -> String) {
        let (a, b) = self.block();
        let selected = self.selection().is_some();
        let old_len = self.lines[self.caret.0].len();
        let caret = self.caret;
        let new: Vec<String> = self.lines[a..=b].iter().map(|l| f(l)).collect();
        self.replace((a, 0), (b, self.lines[b].len()), &new.join("\n"));
        if selected {
            self.anchor = Some((a, 0));
        } else {
            let len = self.lines[caret.0].len();
            self.caret = self.clamp((caret.0, (caret.1 + len).saturating_sub(old_len)));
        }
    }

    fn highlight(&mut self, f: Highlighter, line: usize) -> Vec<(usize, usize, u8)> {
        let mut spans = vec![];
        if self.states.is_empty() {
            self.states.push(0);
        }
        while self.states.len() <= line {
            let l = self.states.len() - 1;
            spans.clear();
            self.states.push(f(&self.lines[l], self.states[l], &mut spans));
        }
        spans.clear();
        f(&self.lines[line], self.states[line], &mut spans);
        spans
    }
}

struct Look {
    size: f32,
    /// Size of one letter with the space between lines.
    cell: (f32, f32),
    gutter: f32,
}

fn look(n: &NodeRc, lines: usize) -> Look {
    let size = n.real("font.size").clamp(6.0, 72.0);
    let cell = (size * 0.6, (size * 1.5).round());
    let digits = lines.to_string().len().max(3) as f32;
    Look { size, cell, gutter: POINT_W + digits * cell.0 + 2.0 * cell.0 }
}

fn with<R>(n: &NodeRc, f: impl FnOnce(&mut Code) -> R) -> R {
    let text = n.peek("text").unwrap_or_default();
    let line = n.peek("line").map_or(1, |v| v.as_int());
    let stop = n.peek("currentLine").map_or(0, |v| v.as_int());
    let mut st = n.state.borrow_mut();
    let c = st.code.get_or_insert_with(Default::default);
    // the host has put another text
    if let Value::Str(t) = &text
        && !Rc::ptr_eq(t, &c.text)
    {
        if **t != *c.text {
            let caret = c.caret;
            **c = Code { lines: t.split('\n').map(String::from).collect(), scroll: c.scroll, ..Code::default() };
            c.caret = c.clamp(caret);
        }
        c.text = t.clone();
    }
    if line > 0 && line as usize != c.caret.0 + 1 {
        c.caret = c.clamp((line as usize - 1, 0));
        c.anchor = None;
        c.reveal = true;
    }
    if stop != c.debug_line {
        c.debug_line = stop;
        if stop > 0 {
            c.caret = c.clamp((stop as usize - 1, 0));
            c.anchor = None;
            c.reveal = true;
        }
    }
    f(c)
}

/// Tells the properties and the handlers what has changed.
fn publish(n: &NodeRc, edited: bool) {
    let (text, line, col) = with_quiet(n, |c| {
        if edited {
            c.text = c.lines.join("\n").into();
        }
        (c.text.clone(), c.caret.0 as i64 + 1, c.lines[c.caret.0][..c.caret.1].chars().count() as i64 + 1)
    });
    n.set_internal("line", Value::Int(line));
    n.set_internal("column", Value::Int(col));
    n.set_by_user("text", Value::Str(text.clone()));
    if edited {
        n.emit("edited", &[Value::Str(text)]);
    }
    n.emit("moved", &[Value::Int(line), Value::Int(col)]);
}

/// Without looking at the properties: they are behind the state until `publish`.
fn with_quiet<R>(n: &NodeRc, f: impl FnOnce(&mut Code) -> R) -> R {
    f(n.state.borrow_mut().code.get_or_insert_with(Default::default))
}

/// Puts the caret on a line and a column (letters, both from 1) and shows it.
pub fn go_to(n: &NodeRc, line: usize, col: usize) {
    with(n, |c| {
        let l = line.max(1) - 1;
        let b = c.lines.get(l).map_or(0, |s| s.char_indices().nth(col.max(1) - 1).map_or(s.len(), |x| x.0));
        c.caret = c.clamp((l, b));
        c.anchor = None;
        c.reveal = true;
    });
    publish(n, false);
}

/// Takes `back` letters before the caret away and puts `text` there: the choice of a completion list.
pub fn complete(n: &NodeRc, back: usize, text: &str) {
    if n.get("readOnly").as_bool() {
        return;
    }
    with(n, |c| {
        let from = (0..back).fold(c.caret, |p, _| if p.1 == 0 { p } else { c.left(p) });
        c.history.join = false;
        c.replace(from, c.caret, text);
        c.reveal = true;
    });
    publish(n, true);
}

/// The lines that can be seen.
#[cfg(any(browser, reader, test))]
pub(crate) fn text_in_sight(n: &NodeRc) -> String {
    with(n, |c| {
        let h = look(n, c.lines.len()).cell.1;
        let first = ((c.scroll.1 / h) as usize).min(c.lines.len() - 1);
        let last = first + (n.geom.get().h / h) as usize + 2;
        c.lines[first..last.min(c.lines.len())].join("\n")
    })
}

/// The place of the caret in the window: a list of completions opens under it.
pub fn caret_rect(n: &NodeRc) -> Rect {
    let r = n.geom.get();
    with(n, |c| {
        let k = look(n, c.lines.len());
        let x = column(&c.lines[c.caret.0], c.caret.1) as f32 * k.cell.0;
        Rect {
            x: r.x + k.gutter + x - c.scroll.0,
            y: r.y + c.caret.0 as f32 * k.cell.1 - c.scroll.1,
            w: 2.0,
            h: k.cell.1,
        }
    })
}

/// The text of an editor with its history, caret and scroll, kept while the editor shows another one.
#[derive(Default)]
pub struct Document(Box<Code>);

impl Document {
    /// A document with this text, the caret at its start.
    pub fn new(text: &str) -> Document {
        Document(Box::new(Code {
            text: text.into(),
            lines: text.split('\n').map(String::from).collect(),
            ..Code::default()
        }))
    }
    /// The whole text.
    pub fn text(&self) -> &str {
        &self.0.text
    }
    /// The caret: line and column from 1.
    pub fn place(&self) -> (usize, usize) {
        let c = &self.0;
        (c.caret.0 + 1, c.lines[c.caret.0][..c.caret.1].chars().count() + 1)
    }
}

/// Shows another document and returns the one that was there: tabs over one editor.
pub fn swap(n: &NodeRc, d: Document) -> Document {
    let old = with(n, std::mem::take);
    n.state.borrow_mut().code = Some(d.0);
    publish(n, false);
    Document(Box::new(old))
}

/// Selected text.
pub fn selected(n: &NodeRc) -> String {
    with(n, |c| c.selection().map(|(a, b)| c.slice(a, b)).unwrap_or_default())
}

pub(crate) fn text_input(n: &NodeRc, s: &str) {
    if n.get("readOnly").as_bool() {
        return;
    }
    with(n, |c| {
        c.insert(s);
        c.history.join = s.chars().all(is_word);
        c.goal = None;
        c.reveal = true;
    });
    publish(n, true);
}

/// Does what a key does: for the menu of the host.
pub fn press(n: &NodeRc, k: Key) {
    key(n, &k);
}

/// Handles a key; false: the key is not for the editor.
pub(crate) fn key(n: &NodeRc, k: &Key) -> bool {
    if n.get("popup").as_bool() {
        let name = match k {
            Key::Up => "Up",
            Key::Down => "Down",
            Key::Enter => "Enter",
            Key::Tab => "Tab",
            Key::Escape => "Escape",
            _ => "",
        };
        if !name.is_empty() {
            n.emit("popupKey", &[Value::str(name)]);
            return true;
        }
    }
    let locked = n.get("readOnly").as_bool();
    let comment = n.text("comment");
    let page = {
        let c = look(n, 1).cell.1;
        ((n.geom.get().h / c) as isize - 1).max(1)
    };
    let edited = with(n, |c| {
        let old = c.caret;
        let mut to = None;
        let mut keep = false;
        let mut goal = None;
        let mut edited = false;
        let sel = c.selection();
        match k {
            Key::Left => to = Some(sel.map_or_else(|| c.left(old), |s| s.0)),
            Key::Right => to = Some(sel.map_or_else(|| c.right(old), |s| s.1)),
            Key::WordLeft => to = Some(c.word_left(old)),
            Key::WordRight => to = Some(c.word_right(old)),
            Key::Home | Key::SelectHome => {
                let i = indent(&c.lines[old.0]).len();
                to = Some((old.0, if old.1 == i { 0 } else { i }));
                keep = *k == Key::SelectHome;
            }
            Key::End => to = Some((old.0, c.lines[old.0].len())),
            Key::SelectEnd => (to, keep) = (Some((old.0, c.lines[old.0].len())), true),
            Key::SelectLeft => (to, keep) = (Some(c.left(old)), true),
            Key::SelectRight => (to, keep) = (Some(c.right(old)), true),
            Key::SelectWordLeft => (to, keep) = (Some(c.word_left(old)), true),
            Key::SelectWordRight => (to, keep) = (Some(c.word_right(old)), true),
            Key::DocHome => to = Some((0, 0)),
            Key::DocEnd => to = Some(c.end()),
            Key::SelectDocHome => (to, keep) = (Some((0, 0)), true),
            Key::SelectDocEnd => (to, keep) = (Some(c.end()), true),
            Key::Up | Key::Down | Key::SelectUp | Key::SelectDown | Key::PageUp | Key::PageDown => {
                to = Some(c.vertical(match k {
                    Key::Up | Key::SelectUp => -1,
                    Key::Down | Key::SelectDown => 1,
                    Key::PageUp => -page,
                    _ => page,
                }));
                goal = c.goal;
                keep = matches!(k, Key::SelectUp | Key::SelectDown);
            }
            Key::SelectAll => {
                c.anchor = Some((0, 0));
                c.caret = c.end();
                return false;
            }
            Key::Copy | Key::Cut => {
                // without a selection: the whole line
                let (a, b) = sel.unwrap_or_else(|| {
                    let l = old.0;
                    ((l, 0), if l + 1 < c.lines.len() { (l + 1, 0) } else { (l, c.lines[l].len()) })
                });
                clipboard::set(&c.slice(a, b));
                if *k == Key::Copy || locked {
                    return false;
                }
                c.replace(a, b, "");
                edited = true;
            }
            _ if locked => return false,
            Key::Paste => {
                let text = clipboard::get().replace("\r\n", "\n");
                if !text.is_empty() {
                    c.insert(&text);
                    edited = true;
                }
            }
            Key::Undo => edited = c.undo(),
            Key::Redo => edited = c.redo(),
            Key::Backspace | Key::Delete => {
                let (a, b) =
                    sel.unwrap_or_else(|| if *k == Key::Backspace { (c.left(old), old) } else { (old, c.right(old)) });
                if a != b {
                    c.replace(a, b, "");
                    edited = true;
                }
            }
            Key::Enter => {
                let from = sel.map_or(old, |s| s.0);
                let i = indent(&c.lines[from.0]);
                let new = format!("\n{}", &i[..i.len().min(from.1)]);
                c.insert(&new);
                edited = true;
            }
            Key::Space => {
                c.insert(" ");
                edited = true;
            }
            Key::Tab if sel.is_some_and(|(a, b)| a.0 != b.0) => {
                c.change_lines(|l| if l.is_empty() { String::new() } else { format!("\t{l}") });
                edited = true;
            }
            Key::Tab => {
                c.insert("\t");
                edited = true;
            }
            Key::BackTab => {
                c.change_lines(|l| {
                    l.strip_prefix('\t')
                        .unwrap_or_else(|| &l[l.len().min(TAB).min(l.len() - l.trim_start_matches(' ').len())..])
                        .to_string()
                });
                edited = true;
            }
            Key::ToggleComment if !comment.is_empty() => {
                let (a, b) = c.block();
                let all = c.lines[a..=b]
                    .iter()
                    .filter(|l| !l.trim().is_empty())
                    .all(|l| l.trim_start().starts_with(&comment));
                c.change_lines(|l| {
                    let (i, t) = l.split_at(indent(l).len());
                    if t.is_empty() {
                        l.to_string()
                    } else if all {
                        let t = &t[comment.len()..];
                        format!("{i}{}", t.strip_prefix(' ').unwrap_or(t))
                    } else {
                        format!("{i}{comment} {t}")
                    }
                });
                edited = true;
            }
            _ => return false,
        }
        if let Some(p) = to {
            if keep {
                c.anchor.get_or_insert(old);
            } else {
                c.anchor = None;
            }
            c.caret = p;
        }
        c.goal = goal;
        c.history.join = false;
        c.reveal = true;
        edited
    });
    publish(n, edited);
    !matches!(k, Key::Escape)
}

fn at(c: &Code, n: &NodeRc, x: f32, y: f32) -> Pos {
    let r = n.geom.get();
    let k = look(n, c.lines.len());
    let l = (((y - r.y + c.scroll.1) / k.cell.1).max(0.0) as usize).min(c.lines.len() - 1);
    (l, byte_at(&c.lines[l], (x - r.x - k.gutter + c.scroll.0) / k.cell.0))
}

fn scroll_max(n: &NodeRc, c: &Code) -> f32 {
    // the last line can go up to the top but one, as in other editors
    let h = look(n, 1).cell.1;
    ((c.lines.len() as f32 * h) - n.geom.get().h + n.geom.get().h.min(h * 4.0)).max(0.0)
}

fn bar_to(n: &NodeRc, c: &mut Code, y: f32) {
    let r = n.geom.get();
    c.scroll.1 = ((y - r.y) / r.h.max(1.0)).clamp(0.0, 1.0) * scroll_max(n, c);
}

/// Whether the mouse is selecting text.
pub(crate) fn selecting(n: &NodeRc) -> bool {
    with(n, |c| c.drag == Drag::Select)
}

/// The text for a selection that goes past the edge: down to the last line, and to the end of the
/// line with the caret.
pub(crate) fn content(n: &NodeRc) -> Content {
    let r = n.geom.get();
    with(n, |c| {
        let k = look(n, c.lines.len());
        let view = Rect { x: r.x + k.gutter, w: (r.w - k.gutter - BAR_W).max(k.cell.0), ..r };
        let line = &c.lines[c.caret.0];
        let wide = (column(line, line.len()) + 4) as f32 * k.cell.0;
        let high = c.lines.len() as f32 * k.cell.1;
        Content { view, at: c.scroll, max: ((wide - view.w).max(0.0), (high - view.h).max(0.0)) }
    })
}

pub(crate) fn scroll_to(n: &NodeRc, x: f32, y: f32) {
    with(n, |c| c.scroll = (x, y));
}

/// `extend`: with Shift, the selection goes on to this place.
pub(crate) fn pointer_down(n: &NodeRc, x: f32, y: f32, extend: bool) {
    let r = n.geom.get();
    let mut gutter = None;
    with(n, |c| {
        let p = at(c, n, x, y);
        if x > r.x + r.w - BAR_W && scroll_max(n, c) > 0.0 {
            c.drag = Drag::Bar;
            bar_to(n, c, y);
            return;
        }
        if x < r.x + look(n, c.lines.len()).gutter {
            c.drag = Drag::No;
            gutter = Some(p.0 as i64 + 1);
            return;
        }
        c.drag = Drag::Select;
        c.history.join = false;
        c.goal = None;
        if extend {
            c.anchor.get_or_insert(c.caret);
            c.caret = p;
            return;
        }
        let times = c.clicks.press(p);
        (c.anchor, c.caret) = match times {
            2 => {
                let (a, b) = c.word(p);
                (Some(a), b)
            }
            3 => (Some((p.0, 0)), if p.0 + 1 < c.lines.len() { (p.0 + 1, 0) } else { c.end() }),
            _ => (Some(p), p),
        };
        if times > 1 {
            c.drag = Drag::No;
        }
    });
    match gutter {
        Some(l) => n.emit("gutterClicked", &[Value::Int(l)]),
        None => publish(n, false),
    }
}

pub(crate) fn pointer_drag(n: &NodeRc, x: f32, y: f32) {
    let moved = with(n, |c| match c.drag {
        Drag::No => false,
        Drag::Bar => {
            bar_to(n, c, y);
            false
        }
        Drag::Select => {
            let p = at(c, n, x, y);
            let moved = p != c.caret;
            c.caret = p;
            moved
        }
    });
    if moved {
        publish(n, false);
    }
}

pub(crate) fn wheel(n: &NodeRc, dy: f32) -> bool {
    with(n, |c| {
        let y = (c.scroll.1 + dy).clamp(0.0, scroll_max(n, c));
        let moved = (y - c.scroll.1).abs() > 0.01;
        c.scroll.1 = y;
        moved
    })
}

/// Colours of a part of the look set in the element.
fn color(n: &NodeRc, name: &str) -> u32 {
    n.get(name).as_color()
}

fn parse_color(s: &str) -> Option<u32> {
    let h = s.strip_prefix('#')?;
    let v = u32::from_str_radix(h, 16).ok()?;
    match h.len() {
        6 => Some(v << 8 | 0xff),
        8 => Some(v),
        _ => None,
    }
}

fn number(v: &Value) -> i64 {
    match v {
        Value::Str(s) => s.trim().parse().unwrap_or(0),
        v => v.as_int(),
    }
}

/// `"line:from:to:warning"`: a wavy line under letters from..to (from 1; `to` 0: to the end of the line).
fn parse_mark(v: &Value) -> Option<(usize, usize, usize, bool)> {
    let mut p = v.as_str().split(':');
    let mut num = || p.next()?.parse::<usize>().ok();
    let (l, a, b) = (num()?, num()?, num()?);
    Some((l.checked_sub(1)?, a.max(1) - 1, b, p.next() == Some("warning")))
}

pub(crate) fn paint(p: &mut Painter, n: &NodeRc, r: Rect, opacity: f32) {
    let (text, muted) = (color(n, "color"), color(n, "gutterColor"));
    p.fill_rect(r, 0.0, color(n, "background"), opacity);
    let palette: Vec<u32> = n.get("colors").as_list().iter().map(|c| parse_color(c.as_str()).unwrap_or(text)).collect();
    let points: Vec<i64> = n.get("breakpoints").as_list().iter().map(number).collect();
    let marks: Vec<_> = n.get("marks").as_list().iter().filter_map(parse_mark).collect();
    let language = LANGUAGES.with(|l| l.borrow().get(&n.text("language")).copied());
    let focused = n.get("focused").as_bool();
    let clip = match p.clip {
        Some(c) => crate::paint::intersect(c, r),
        None => r,
    };
    with(n, |c| {
        let k = look(n, c.lines.len());
        let (cw, lh) = k.cell;
        let view = (r.w - k.gutter - BAR_W).max(cw);
        let caret_x = column(&c.lines[c.caret.0], c.caret.1) as f32 * cw;
        if std::mem::take(&mut c.reveal) {
            let y = c.caret.0 as f32 * lh;
            // far away: to the middle; near the edge: just enough
            if y < c.scroll.1 - r.h || y > c.scroll.1 + 2.0 * r.h {
                c.scroll.1 = y - r.h / 2.0;
            }
            c.scroll.1 = c.scroll.1.max(y + 2.0 * lh - r.h).min(y);
            // the start of the lines comes back as soon as the caret fits beside it
            let right = (caret_x + 4.0 * cw - view).max(0.0);
            c.scroll.0 = if right == 0.0 { 0.0 } else { c.scroll.0.clamp(right, (caret_x - 2.0 * cw).max(right)) };
        }
        c.scroll.1 = c.scroll.1.clamp(0.0, scroll_max(n, c));
        let first = (c.scroll.1 / lh) as usize;
        let last = (((c.scroll.1 + r.h) / lh) as usize + 1).min(c.lines.len());
        let sel = c.selection();
        let body = crate::paint::intersect(clip, Rect { x: r.x + k.gutter - 2.0, y: r.y, w: view + 2.0, h: r.h });
        let left = r.x + k.gutter - c.scroll.0;
        let from = r.y - c.scroll.1;
        let top = |l: usize| from + l as f32 * lh;
        let stop = c.debug_line;
        let old = p.set_clip(Some(clip));
        for l in first..last {
            let band = Rect { x: r.x, y: top(l), w: r.w, h: lh };
            if l as i64 + 1 == stop {
                p.fill_rect(band, 0.0, color(n, "currentLineColor"), opacity);
            } else if focused && l == c.caret.0 && sel.is_none() {
                p.fill_rect(band, 0.0, color(n, "activeLineColor"), opacity);
            }
            if points.contains(&(l as i64 + 1)) {
                p.fill_rect(
                    Rect { x: r.x + 8.0, y: band.y + lh / 2.0 - 5.0, w: 10.0, h: 10.0 },
                    5.0,
                    0xe51400ff,
                    opacity,
                );
            }
        }
        p.set_clip(Some(body));
        for (l, line) in c.lines.iter().enumerate().take(last).skip(first) {
            if let Some((a, b)) = sel.filter(|(a, b)| a.0 <= l && l <= b.0) {
                let x0 = if a.0 == l { column(line, a.1) } else { 0 } as f32 * cw;
                let x1 = if b.0 == l { column(line, b.1) as f32 } else { column(line, line.len()) as f32 + 0.5 } * cw;
                p.fill_rect(
                    Rect { x: left + x0, y: top(l), w: x1 - x0, h: lh },
                    0.0,
                    color(n, "selectionColor"),
                    opacity,
                );
            }
            for (_, a, b, warn) in marks.iter().filter(|m| m.0 == l) {
                let byte = |i: usize| line.char_indices().nth(i).map_or(line.len(), |x| x.0);
                let from = if *a == 0 { indent(line).len() } else { byte(*a) };
                let to = if *b == 0 { line.len() } else { byte(*b) };
                let (x0, x1) = (
                    column(line, from) as f32 * cw,
                    (column(line, to) as f32 * cw).max(column(line, from) as f32 * cw + cw),
                );
                let col = if *warn { color(n, "warningColor") } else { color(n, "errorColor") };
                let y = top(l) + lh - 3.0;
                let mut x = x0;
                while x < x1 {
                    p.line(left + x, y + 1.5, left + x + 2.0, y - 0.5, col, 1.0, opacity);
                    p.line(left + x + 2.0, y - 0.5, left + x + 4.0, y + 1.5, col, 1.0, opacity);
                    x += 4.0;
                }
            }
        }
        let mut used = HashMap::with_capacity(2 * (last - first));
        let size = k.size * p.scale;
        let dy = (lh - k.size * 1.32) / 2.0;
        for l in first..last {
            let spans = language.map(|f| c.highlight(f, l)).unwrap_or_default();
            for run in expand(&c.lines[l], &spans, &palette, text) {
                let x = left + run.col as f32 * cw;
                let room = run.room as f32 * cw;
                draw(p, &mut c.shaped, &mut used, &run.parts, size, (x, top(l) + dy), room, opacity);
            }
        }
        p.set_clip(Some(clip));
        for l in first..last {
            let s = (l + 1).to_string();
            let x = r.x + k.gutter - (s.len() as f32 + 2.0) * cw + cw * 0.5;
            let col = if l == c.caret.0 { text } else { muted };
            draw(p, &mut c.shaped, &mut used, &[(s, col)], size, (x, top(l) + dy), 0.0, opacity);
        }
        c.shaped = used;
        if focused && (first..last).contains(&c.caret.0) {
            p.set_clip(Some(body));
            let (x, y) = (left + caret_x, top(c.caret.0));
            let mut caret_x = caret_x;
            if let Some(new) = crate::ime::of(n) {
                // Over the rest of the line: the text itself has not changed.
                let size = |s: &str| crate::layout::measure_str(n, s);
                let (w, h) = size(&new.text);
                p.fill_rect(Rect { x, y, w, h: lh }, 0.0, color(n, "background"), opacity);
                crate::paint::draw_plain(p, n, &new.text, x, y + ((lh - h) / 2.0).round(), text, opacity);
                p.fill_rect(Rect { x, y: y + lh - 2.0, w, h: 1.0 }, 0.0, text, opacity);
                caret_x += if new.caret > 0 { size(&new.text[..new.caret]).0 } else { 0.0 };
            }
            p.fill_rect(
                Rect { x: left + caret_x - 0.5, y: top(c.caret.0) + 2.0, w: 2.0, h: lh - 4.0 },
                0.0,
                color(n, "caretColor"),
                opacity,
            );
        }
        p.set_clip(old);
        let max = scroll_max(n, c);
        if max > 0.0 {
            let h = (r.h * r.h / (r.h + max)).max(24.0);
            let y = r.y + (r.h - h) * (c.scroll.1 / max).clamp(0.0, 1.0);
            p.fill_rect(Rect { x: r.x + r.w - BAR_W + 2.0, y, w: BAR_W - 4.0, h }, 2.0, muted, opacity * 0.5);
        }
    });
}

/// A piece of a line that is drawn from its own column, so that letters of other fonts, which have
/// other widths, do not move what comes after them.
#[derive(Default)]
struct Run {
    col: usize,
    /// Columns to put a lone sign in the middle of; 0: the text just starts at `col`.
    room: usize,
    /// Text and its colour.
    parts: Vec<(String, u32)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Letters of the editor's own font: all of one width.
    Own,
    /// Letters of other scripts, which may join into words.
    Other,
    /// Signs that stand alone: Chinese letters, emoji, arrows.
    Alone,
}

fn kind(sign: &str, width: usize) -> Kind {
    match sign.chars().next() {
        Some('\0'..='\u{52f}') if width == 1 => Kind::Own,
        Some('\u{2000}'..='\u{2bff}') => Kind::Alone,
        _ if width == 2 && sign.chars().count() == 1 => Kind::Alone,
        Some('\u{1f000}'..='\u{1faff}') => Kind::Alone,
        _ => Kind::Other,
    }
}

/// Text of a line for the screen: tabs become spaces, each part has its colour.
fn expand(line: &str, spans: &[(usize, usize, u8)], palette: &[u32], text: u32) -> Vec<Run> {
    let mut out: Vec<Run> = vec![];
    let (mut s, mut last) = (0, Kind::Alone);
    for (i, sign, col, next) in cells(line) {
        while s < spans.len() && spans[s].1 <= i {
            s += 1;
        }
        let color = match spans.get(s) {
            Some(x) if x.0 <= i => palette.get(x.2 as usize).copied().unwrap_or(text),
            _ => text,
        };
        let kind = if sign == "\t" { Kind::Own } else { kind(sign, next - col) };
        if kind != last || kind == Kind::Alone {
            let room = if kind == Kind::Alone { next - col } else { 0 };
            out.push(Run { col, room, parts: vec![] });
            last = kind;
        }
        let Some(run) = out.last_mut() else { continue };
        if run.parts.last().is_none_or(|p| p.1 != color) {
            run.parts.push((String::new(), color));
        }
        let Some((o, _)) = run.parts.last_mut() else { continue };
        if sign.starts_with(char::is_control) {
            o.extend(std::iter::repeat_n(' ', next - col));
        } else {
            o.push_str(sign);
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn draw(
    p: &mut Painter,
    old: &mut HashMap<u64, Buffer>,
    used: &mut HashMap<u64, Buffer>,
    parts: &[(String, u32)],
    size: f32,
    at: (f32, f32),
    room: f32,
    opacity: f32,
) {
    if parts.iter().all(|x| x.0.trim().is_empty()) {
        return;
    }
    let mut h = std::hash::DefaultHasher::new();
    (parts, size.to_bits()).hash(&mut h);
    let id = h.finish();
    let b = used.entry(id).or_insert_with(|| {
        old.remove(&id).unwrap_or_else(|| {
            crate::text::with_fonts(|f| {
                let mut b = Buffer::new(&mut f.system, Metrics::new(size, size * 1.32));
                b.set_wrap(Wrap::None);
                b.set_size(None, None);
                let mono = Attrs::new().family(Family::Name("JetBrains Mono"));
                // Only the advanced way looks in other fonts for a letter that is missing.
                let ascii = parts.iter().all(|p| p.0.is_ascii());
                let shaping = if ascii { Shaping::Basic } else { Shaping::Advanced };
                let rich = parts.iter().map(|(s, c)| {
                    (&**s, mono.clone().color(Color::rgba((c >> 24) as u8, (c >> 16) as u8, (c >> 8) as u8, *c as u8)))
                });
                f.shape(&mut b, |b| b.set_rich_text(rich.clone(), &mono, shaping, None));
                b
            })
        })
    });
    let wide = b.layout_runs().next().map_or(0.0, |l| l.line_w) / p.scale;
    let x = if room > 0.0 { at.0 + (room - wide) / 2.0 } else { at.0 };
    p.buffer(b, x, at.1, 0, opacity);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_letters_take_two_columns() {
        let line = "a中🙂b\tc";
        let at = |s: &str| line.find(s).unwrap();
        assert_eq!(column(line, at("中")), 1);
        assert_eq!(column(line, at("🙂")), 3);
        assert_eq!(column(line, at("b")), 5);
        assert_eq!(column(line, at("c")), 8, "a tab still ends at its stop");
        assert_eq!(byte_at(line, 1.9), at("中"));
        assert_eq!(byte_at(line, 2.1), at("🙂"));
        assert_eq!(byte_at(line, 99.0), line.len());
        for (i, _, col, _) in cells(line) {
            assert_eq!((column(line, i), byte_at(line, col as f32)), (col, i));
        }
    }

    #[test]
    fn a_sign_of_several_parts_is_one() {
        // e with a separate accent; a family of three joined emoji
        let line = "e\u{301}x👨\u{200d}👩\u{200d}👧y";
        assert_eq!(cells(line).map(|c| (c.2, c.3)).collect::<Vec<_>>(), [(0, 1), (1, 2), (2, 4), (4, 5)]);
    }

    #[test]
    fn text_after_other_letters_starts_at_its_column() {
        let runs = expand("ab 中文 = გა;", &[(0, 2, 0)], &[7], 1);
        let got: Vec<(usize, usize, String)> =
            runs.iter().map(|r| (r.col, r.room, r.parts.iter().map(|p| &*p.0).collect())).collect();
        let want = [(0, 0, "ab "), (3, 2, "中"), (5, 2, "文"), (7, 0, " = "), (10, 0, "გა"), (12, 0, ";")];
        assert_eq!(got, want.map(|(a, b, s)| (a, b, s.to_string())));
        assert_eq!(runs[0].parts, [("ab".to_string(), 7), (" ".to_string(), 1)]);
    }
}
