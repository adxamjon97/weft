//! The window in a browser: the page (`browser.js`) gives events and asks for frames, the picture is
//! drawn here as in a native window and copied to a canvas. There is no thread to block, so `run`
//! returns at once and the page goes on calling.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::time::Duration;

use crate::clock::Instant;
use crate::damage::Frame;
use crate::mirror::{self, Told};
use crate::node::Node;
use crate::page_font::Drawn;
use crate::ui::{Key, Ui};

/// What `on_wake` is given to do.
type OnWake = Box<dyn FnMut(&mut Ui)>;
type OnAnswer = Box<dyn FnOnce(Result<(u16, String), String>)>;

#[link(wasm_import_module = "weft")]
unsafe extern "C" {
    safe fn now() -> f64;
    safe fn zone(at: f64) -> f64;
    safe fn wake_up();
    fn show(pixels: *const u8, w: u32, h: u32, x: i32, y: i32, dw: i32, dh: i32);
    fn title(text: *const u8, len: usize);
    fn copy(text: *const u8, len: usize);
    fn failed(text: *const u8, len: usize);
    /// Is there a caret, its place and size.
    safe fn caret(on: u32, x: f32, y: f32, w: f32, h: f32);
    /// The caret is in another field: its name, what it holds, whether it has several lines.
    fn field(name: *const u8, name_len: usize, text: *const u8, len: usize, multiline: u32);
    /// What the window shows, in words: see `mirror::written`.
    fn reflect(text: *const u8, len: usize);
    /// `parts` is the method, address, headers and body, each a pointer and a length.
    fn send(id: u32, parts: *const [usize; 8], has_body: u32);
    /// The width of a text in letters of size 1.
    fn width_of(text: *const u8, len: usize, bold: u32) -> f32;
    /// Draws a text; the picture comes as input, its length is the answer.
    fn draw_text(text: *const u8, len: usize, size: f32, bold: u32) -> usize;
    /// What `store` kept, as input: its length, or less than 0 if there is nothing.
    safe fn recall() -> i32;
    fn store(text: *const u8, len: usize);
    #[cfg(feature = "net")]
    fn socket_open(id: u32, url: *const u8, len: usize);
    #[cfg(feature = "net")]
    fn socket_send(id: u32, text: *const u8, len: usize);
    #[cfg(feature = "net")]
    safe fn socket_close(id: u32);
    /// Lets the reader choose files; `kinds` are extensions, as in `<input accept>`.
    fn choose(id: u32, several: u32, kinds: *const u8, len: usize);
    fn save_file(name: *const u8, name_len: usize, data: *const u8, len: usize);
}

struct App {
    ui: Ui,
    frame: Frame,
    size: (u32, u32),
    scale: f32,
    title: String,
    caret: Option<crate::node::Rect>,
    /// The field with the caret.
    field: Weak<Node>,
    mirror: Told,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static ON_WAKE: RefCell<Option<OnWake>> = const { RefCell::new(None) };
    static WOKEN: Cell<bool> = const { Cell::new(false) };
    static DIRTY: Cell<bool> = const { Cell::new(true) };
    /// What the page passes in: it writes here, then calls with the length.
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static ADDRESS: RefCell<String> = const { RefCell::new(String::new()) };
    static ASKED: RefCell<(u32, HashMap<u32, OnAnswer>)> = RefCell::new((0, HashMap::new()));
}

/// Show `ui` in the page. Returns at once.
pub fn run(ui: Ui) {
    crate::persist::install(&ui.root);
    crate::reactive::set_change_hook(Some(Rc::new(redraw)));
    APP.set(Some(App {
        ui,
        frame: Frame::default(),
        size: (0, 0),
        scale: 1.0,
        title: String::new(),
        caret: None,
        field: Weak::new(),
        mirror: Told::default(),
    }));
    redraw();
}

/// Work for the window: `f` runs each time `wake` is called.
pub fn on_wake(f: impl FnMut(&mut Ui) + 'static) {
    ON_WAKE.set(Some(Box::new(f)));
}

/// A page is closed by its reader, without asking the program.
pub fn keep_open() {}

/// Call when there is something new to show.
pub fn wake() {
    WOKEN.set(true);
    wake_up();
}

fn redraw() {
    DIRTY.set(true);
    wake_up();
}

pub(crate) fn now_ms() -> f64 {
    now()
}

pub(crate) fn copied(text: &str) {
    // SAFETY: the page reads the text before it returns.
    unsafe { copy(text.as_ptr(), text.len()) }
}

/// Ask over the network; `answered` gets the status and the text, or why there is none.
pub(crate) fn request(
    method: &str,
    url: &str,
    headers: &str,
    body: Option<&str>,
    answered: impl FnOnce(Result<(u16, String), String>) + 'static,
) {
    let id = ASKED.with_borrow_mut(|(last, waiting)| {
        *last += 1;
        waiting.insert(*last, Box::new(answered));
        *last
    });
    let text = body.unwrap_or("");
    let at = |s: &str| (s.as_ptr() as usize, s.len());
    let [m, u, h, b] = [method, url, headers, text].map(at);
    let parts = [m.0, m.1, u.0, u.1, h.0, h.1, b.0, b.1];
    // SAFETY: the page copies all four before it returns.
    unsafe { send(id, &parts, body.is_some() as u32) }
}

// SAFETY, for all of these: the page is done with the text before it returns.

pub(crate) fn width(text: &str, bold: bool) -> f32 {
    unsafe { width_of(text.as_ptr(), text.len(), bold as u32) }
}

pub(crate) fn draw(text: &str, size: f32, bold: bool) -> Drawn {
    let len = unsafe { draw_text(text.as_ptr(), text.len(), size, bold as u32) };
    INPUT.with_borrow(|b| {
        let Some((head, data)) = b[..len].split_at_checked(20) else { return Drawn::default() };
        let (head, _) = head.as_chunks::<4>();
        let [left, top, w, h, color] = [0, 1, 2, 3, 4].map(|i| i32::from_le_bytes(head[i]));
        Drawn { left, top, w, h, color: color != 0, data: data.to_vec() }
    })
}

/// What the page kept from the last time.
pub(crate) fn kept() -> Option<String> {
    usize::try_from(recall()).ok().map(input)
}

pub(crate) fn keep(text: &str) {
    unsafe { store(text.as_ptr(), text.len()) }
}

#[cfg(feature = "net")]
pub(crate) fn connect(id: u64, url: &str) {
    unsafe { socket_open(id as u32, url.as_ptr(), url.len()) }
}

#[cfg(feature = "net")]
pub(crate) fn tell(id: u64, text: &str) {
    unsafe { socket_send(id as u32, text.as_ptr(), text.len()) }
}

#[cfg(feature = "net")]
pub(crate) fn disconnect(id: u64) {
    socket_close(id as u32)
}

pub(crate) fn pick(id: u32, several: bool, kinds: &str) {
    unsafe { choose(id, several as u32, kinds.as_ptr(), kinds.len()) }
}

/// What only a program in a browser has.
pub mod page {
    /// The address of the page, with what is after `?` and `#`.
    pub fn address() -> String {
        super::ADDRESS.with_borrow(|a| a.clone())
    }

    /// Ask over the network. `headers` are lines `Name: value`. `answered` gets the status and the
    /// text, or why there is no answer; it runs later, in turn with the events of the window.
    pub fn fetch(
        method: &str,
        url: &str,
        headers: &str,
        body: Option<&str>,
        answered: impl FnOnce(Result<(u16, String), String>) + 'static,
    ) {
        super::request(method, url, headers, body, answered)
    }

    /// What is in a file that the reader chose with `FileDialog`, by its `path`. It is kept until
    /// the same dialog brings other files.
    pub fn read(path: &str) -> Option<std::rc::Rc<[u8]>> {
        crate::dialogs::chosen(path)
    }

    /// Give the reader a file: the browser saves it as it saves what is downloaded.
    pub fn save(name: &str, data: impl AsRef<[u8]>) {
        let data = data.as_ref();
        // SAFETY: the page copies both before it returns.
        unsafe { super::save_file(name.as_ptr(), name.len(), data.as_ptr(), data.len()) }
    }

    /// How many minutes the clock of the reader is ahead of UTC at `at` (milliseconds since 1970).
    pub fn minutes_from_utc(at: i64) -> i32 {
        super::zone(at as f64) as i32
    }
}

fn input(len: usize) -> String {
    INPUT.with_borrow(|b| String::from_utf8_lossy(&b[..len.min(b.len())]).into_owned())
}

/// `f` with the window, if it is open.
fn with(f: impl FnOnce(&mut App)) {
    APP.with_borrow_mut(|a| {
        if let Some(a) = a {
            f(a)
        }
    });
}

// ---- What the page calls.

/// Room for `len` bytes that the page is about to pass.
#[unsafe(no_mangle)]
extern "C" fn weft_input(len: usize) -> *mut u8 {
    INPUT.with_borrow_mut(|b| {
        b.clear();
        b.resize(len, 0);
        b.as_mut_ptr()
    })
}

/// Before `main`: the address of the page.
#[unsafe(no_mangle)]
extern "C" fn weft_start(len: usize) {
    ADDRESS.set(input(len));
    std::panic::set_hook(Box::new(|e| {
        let text = e.to_string();
        // SAFETY: the page reads the text before it returns.
        unsafe { failed(text.as_ptr(), text.len()) }
    }));
}

/// The least size of the window, width or height.
#[unsafe(no_mangle)]
extern "C" fn weft_least(height: u32) -> f32 {
    let mut least = 0.0;
    with(|a| least = a.ui.root.len(if height == 0 { "minWidth" } else { "minHeight" }).unwrap_or(0.0));
    least
}

#[unsafe(no_mangle)]
extern "C" fn weft_resize(w: u32, h: u32, scale: f32) {
    with(|a| (a.size, a.scale) = ((w, h), scale));
    redraw();
}

/// The mouse: 0 moved, 1 pressed, 2 released, 3 left the page, 4 pressed with Shift. Answers whether
/// it is over a text that can be selected or typed in.
#[unsafe(no_mangle)]
extern "C" fn weft_pointer(what: u32, x: f32, y: f32) -> u32 {
    with(|a| match what {
        0 => a.ui.pointer_move(x, y),
        1 => a.ui.pointer_down(x, y),
        2 => a.ui.pointer_up(x, y),
        4 => a.ui.pointer_down_with_shift(x, y),
        _ => a.ui.pointer_move(-1.0, -1.0),
    });
    with(App::tell_caret);
    redraw();
    let mut text = false;
    with(|a| text = a.ui.over_text());
    text as u32
}

/// A screen reader works on part `part` of the element `node`, as named in the last description:
/// 0 presses it, 1 puts the focus on it, 2 moves it to `value`.
#[unsafe(no_mangle)]
extern "C" fn weft_act(node: usize, part: usize, what: u32, value: f64) {
    with(|a| {
        let Some(n) = a.mirror.items.iter().find(|i| i.is(node, part)).and_then(|i| i.node.upgrade()) else { return };
        match what {
            0 => a.ui.press_by_name(&n, part.checked_sub(mirror::OPTION)),
            1 => a.ui.focus_by_name(&n),
            _ => a.ui.slide_by_name(&n, value),
        }
        a.tell_caret();
    });
    redraw();
}

#[unsafe(no_mangle)]
extern "C" fn weft_wheel(x: f32, y: f32, dy: f32) -> u32 {
    let mut moved = false;
    with(|a| moved = a.ui.wheel(x, y, dy));
    moved as u32
}

#[unsafe(no_mangle)]
extern "C" fn weft_text(len: usize) {
    let text = input(len);
    with(|a| a.ui.text_input(&text));
    redraw();
}

/// What an input method is composing, `caret` in bytes.
#[unsafe(no_mangle)]
extern "C" fn weft_compose(len: usize, caret: usize) {
    let text = input(len);
    with(|a| a.ui.compose(&text, Some(caret)));
    redraw();
}

#[unsafe(no_mangle)]
extern "C" fn weft_paste(len: usize) {
    crate::clipboard::pasted(&input(len));
    with(|a| a.ui.key(Key::Paste));
    redraw();
}

/// A key by its name in `KeyboardEvent.key`; `code` is its place, so Ctrl+C works in any layout.
/// The input is both, divided by a line feed. `mods`: 1 Shift, 2 Ctrl or Cmd, 4 Alt.
/// Answers whether the key was for the program; the others are left to the browser.
#[unsafe(no_mangle)]
extern "C" fn weft_key(len: usize, mods: u32) -> u32 {
    let text = input(len);
    let (name, code) = text.split_once('\n').unwrap_or((&text, ""));
    let (shift, cmd, alt) = (mods & 1 != 0, mods & 2 != 0, mods & 4 != 0);
    let mut used = true;
    with(|a| match key(name, code, shift, cmd) {
        Some(k) => a.ui.key(k),
        None => {
            let function = name.len() > 1 && name.starts_with('F') && name[1..].parse::<u8>().is_ok();
            let place = code.strip_prefix("Key").or(code.strip_prefix("Digit"));
            let named = if function { Some(name) } else { place.filter(|_| cmd) };
            used = named.is_some() && a.ui.root.has_handler("shortcut");
            if let (true, Some(n)) = (used, named) {
                let held = [(cmd, "Ctrl+"), (shift, "Shift+"), (alt, "Alt+")];
                let held: String = held.iter().filter(|m| m.0).map(|m| m.1).collect();
                a.ui.shortcut(&format!("{held}{n}"));
            }
        }
    });
    with(App::tell_caret);
    redraw();
    used as u32
}

fn key(name: &str, code: &str, shift: bool, cmd: bool) -> Option<Key> {
    let pick = |plain, shifted| Some(if shift { shifted } else { plain });
    match name {
        "Backspace" => Some(Key::Backspace),
        "Delete" => Some(Key::Delete),
        "ArrowLeft" if cmd => pick(Key::WordLeft, Key::SelectWordLeft),
        "ArrowRight" if cmd => pick(Key::WordRight, Key::SelectWordRight),
        "ArrowLeft" => pick(Key::Left, Key::SelectLeft),
        "ArrowRight" => pick(Key::Right, Key::SelectRight),
        "Home" if cmd => pick(Key::DocHome, Key::SelectDocHome),
        "End" if cmd => pick(Key::DocEnd, Key::SelectDocEnd),
        "Home" => pick(Key::Home, Key::SelectHome),
        "End" => pick(Key::End, Key::SelectEnd),
        "Enter" if !cmd => Some(Key::Enter),
        "Tab" if !cmd => pick(Key::Tab, Key::BackTab),
        " " if !cmd => Some(Key::Space),
        "Escape" => Some(Key::Escape),
        "ArrowUp" => pick(Key::Up, Key::SelectUp),
        "ArrowDown" => pick(Key::Down, Key::SelectDown),
        "PageUp" => Some(Key::PageUp),
        "PageDown" => Some(Key::PageDown),
        _ if cmd => match code {
            "KeyA" => Some(Key::SelectAll),
            "KeyC" => Some(Key::Copy),
            "KeyX" => Some(Key::Cut),
            "KeyZ" => pick(Key::Undo, Key::Redo),
            "KeyY" => Some(Key::Redo),
            "Slash" => Some(Key::ToggleComment),
            _ => None,
        },
        _ => None,
    }
}

/// The answer to a request; `status` 0 means there is none and the text says why.
#[unsafe(no_mangle)]
extern "C" fn weft_answer(id: u32, status: u32, len: usize) {
    let text = input(len);
    if let Some(f) = ASKED.with_borrow_mut(|a| a.1.remove(&id)) {
        f(if status == 0 { Err(text) } else { Ok((status as u16, text)) });
    }
    crate::flush();
    wake_up();
}

/// News of a WebSocket: 0 open, 1 a message, 2 closed, 3 failed.
#[unsafe(no_mangle)]
extern "C" fn weft_socket(id: u32, what: u32, len: usize) {
    crate::ws::news(id as u64, what, input(len));
    wake_up();
}

/// One of the files chosen in dialog `id`: the input is its name, `name` bytes long, and the file.
#[unsafe(no_mangle)]
extern "C" fn weft_file(id: u32, name: usize, len: usize) {
    INPUT.with_borrow(|b| {
        let (name, data) = b[..len].split_at(name);
        crate::dialogs::add_file(id, String::from_utf8_lossy(name).into_owned(), data);
    });
}

/// The reader has chosen, or closed the dialog without a choice.
#[unsafe(no_mangle)]
extern "C" fn weft_chosen(id: u32) {
    crate::dialogs::done(id);
    wake_up();
}

/// Do what is due and draw what changed. Answers in how many milliseconds to call again: 0 with the
/// next picture of the screen, less than 0 only after an event.
#[unsafe(no_mangle)]
extern "C" fn weft_frame() -> f64 {
    let mut next = -1.0;
    with(|a| next = a.frame());
    next
}

impl App {
    /// The page types into a field of its own, which stands at the caret. It has to know at once: the
    /// next letter may come before the next frame, and a phone shows its keyboard only for a touch.
    fn tell_caret(&mut self) {
        let at = self.ui.caret();
        if at.is_none() && self.caret.is_none() {
            return;
        }
        let now = self.ui.focused().filter(|_| at.is_some()).map(Rc::downgrade).unwrap_or_default();
        if !now.ptr_eq(&self.field) {
            if let Some(n) = now.upgrade() {
                self.caret = None;
                let (name, text) = (mirror::field_name(&n), mirror::field_text(&n));
                // SAFETY: the page reads both before it returns.
                unsafe { field(name.as_ptr(), name.len(), text.as_ptr(), text.len(), (n.kind() != "TextInput") as u32) }
            }
            self.field = now;
        }
        if at != self.caret {
            let r = at.unwrap_or(crate::node::Rect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 });
            caret(at.is_some() as u32, r.x, r.y, r.w, r.h);
            self.caret = at;
        }
    }

    fn frame(&mut self) -> f64 {
        if WOKEN.take()
            && let Some(mut f) = ON_WAKE.take()
        {
            // out of its place while it runs: it may set another one
            f(&mut self.ui);
            ON_WAKE.with_borrow_mut(|w| {
                w.get_or_insert(f);
            });
            crate::flush();
        }
        let mut wake = crate::net::pump(&self.ui.root).then(|| Instant::now() + Duration::from_millis(30));
        crate::ws::pump(&self.ui.root);
        crate::dialogs::pump_page(&self.ui.root);
        let next = [self.ui.pump_tooltip(), self.ui.pump_drag(), crate::timer::pump(&self.ui.root)];
        for t in next.into_iter().flatten() {
            wake = Some(wake.map_or(t, |w| w.min(t)));
        }
        let (w, h) = self.size;
        if w > 0 && h > 0 && (DIRTY.take() || crate::node::animations_active()) {
            self.paint(w, h);
            if crate::node::animations_active() {
                self.tell_mirror();
                return 0.0;
            }
        }
        let mirror = self.tell_mirror();
        if DIRTY.get() {
            return 0.0;
        }
        let wake = wake.map(|t| t.duration_since(Instant::now()).as_secs_f64() * 1000.0);
        wake.into_iter().chain(mirror).reduce(f64::min).unwrap_or(-1.0)
    }

    /// Answers in how many milliseconds there is something left to tell.
    fn tell_mirror(&mut self) -> Option<f64> {
        match self.mirror.refresh(&self.ui) {
            Ok(true) => {
                let text = mirror::written(&self.mirror.items, self.ui.focused());
                // SAFETY: the page reads the text before it returns.
                unsafe { reflect(text.as_ptr(), text.len()) };
                None
            }
            Ok(false) => None,
            Err(left) => Some(left.as_secs_f64() * 1000.0),
        }
    }

    fn paint(&mut self, w: u32, h: u32) {
        self.ui.resize(w as f32 / self.scale, h as f32 / self.scale);
        let changed = self.ui.render_changes(&mut self.frame, w, h, self.scale);
        self.mirror.stale = true;
        let now = self.ui.title();
        if now != self.title {
            // SAFETY: the page reads the text before it returns.
            unsafe { title(now.as_ptr(), now.len()) };
            self.title = now;
        }
        self.tell_caret();
        let Some(pm) = self.frame.pixmap() else { return };
        for a in changed {
            // SAFETY: the picture is w * h pixels, and the page copies the area before it returns.
            unsafe { show(pm.data().as_ptr(), w, h, a.x0, a.y0, a.x1 - a.x0, a.y1 - a.y0) };
        }
    }
}
