//! Native window (winit + softbuffer): feeds events into a `Ui` and presents CPU-rendered frames.

use std::cell::{Cell, RefCell};
use std::num::NonZeroU32;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, Ime, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key as WKey, KeyCode, NamedKey, PhysicalKey};
use winit::window::{CursorIcon, Window, WindowId};

use crate::damage::{Area, Frame};
use crate::ui::{Key, Ui};

/// Called about 5 times a second; return `true` after changing the UI (used for hot reload).
pub type Tick = Box<dyn FnMut(&mut Ui) -> bool>;

/// What `on_wake` is given to do.
type OnWake = Box<dyn FnMut(&mut Ui)>;

/// What comes to the loop of the window from other threads.
enum Call {
    Wake,
    #[cfg(reader)]
    Reader(accesskit_winit::WindowEvent),
}

#[cfg(reader)]
impl From<accesskit_winit::Event> for Call {
    fn from(e: accesskit_winit::Event) -> Call {
        Call::Reader(e.window_event)
    }
}

/// The way to the loop of the window, and whether `wake` was called before the window opened.
static PROXY: Mutex<(Option<EventLoopProxy<Call>>, bool)> = Mutex::new((None, false));
thread_local! {
    static ON_WAKE: RefCell<Option<OnWake>> = const { RefCell::new(None) };
    static KEEP_OPEN: Cell<bool> = const { Cell::new(false) };
}

/// Work for the thread of the window: `f` runs there each time `wake` is called.
pub fn on_wake(f: impl FnMut(&mut Ui) + 'static) {
    ON_WAKE.with(|w| *w.borrow_mut() = Some(Box::new(f)));
}

/// Called in the handler of `closeRequested`: the window stays, to ask about unsaved work.
pub fn keep_open() {
    KEEP_OPEN.set(true);
}

/// Call from any thread when there is something new to show; several calls may be answered at once.
pub fn wake() {
    let mut p = PROXY.lock().unwrap_or_else(|e| e.into_inner());
    match &p.0 {
        Some(x) => {
            let _ = x.send_event(Call::Wake);
        }
        None => p.1 = true,
    }
}

struct App {
    ui: Ui,
    tick: Option<Tick>,
    window: Option<Arc<Window>>,
    surface: Option<softbuffer::Surface<Arc<Window>, Arc<Window>>>,
    /// The picture of the last frame.
    frame: Frame,
    #[cfg(reader)]
    reader: Option<crate::reader::Reader>,
    #[cfg(feature = "gpu")]
    gpu: Option<crate::gpu::Gpu>,
    /// The UI changed since the last upload (GPU path re-renders the UI layer only then).
    dirty: Rc<Cell<bool>>,
    /// A property transition is mid-flight, so keep rendering frames until it settles.
    #[cfg(feature = "gpu")]
    animating: Cell<bool>,
    cursor: (f32, f32),
    /// The mouse is shown as a text cursor.
    over_text: bool,
    /// The caret as the input method knows it.
    caret: Option<crate::node::Rect>,
    /// Current keyboard modifiers, for selection (Shift) and clipboard (Ctrl/Cmd) chords.
    mods: winit::keyboard::ModifiersState,
    title: String,
    next_tick: Instant,
    /// When the next frame of a transition is due.
    next_frame: Option<Instant>,
}

/// Open a window showing `ui` and run until it is closed.
pub fn run(ui: Ui) {
    run_with(ui, None)
}

pub fn run_with(ui: Ui, tick: Option<Tick>) {
    // Restore @persist properties and keep them saved as they change.
    crate::persist::install(&ui.root);
    let event_loop = EventLoop::with_user_event().build().unwrap_or_else(|e| {
        eprintln!("error: cannot open a window: {e}");
        std::process::exit(1)
    });
    {
        let mut p = PROXY.lock().unwrap_or_else(|e| e.into_inner());
        p.0 = Some(event_loop.create_proxy());
        if std::mem::take(&mut p.1)
            && let Some(x) = &p.0
        {
            let _ = x.send_event(Call::Wake);
        }
    }
    let mut app = App {
        ui,
        tick,
        window: None,
        surface: None,
        frame: Frame::default(),
        #[cfg(reader)]
        reader: None,
        #[cfg(feature = "gpu")]
        gpu: None,
        dirty: Rc::new(Cell::new(true)),
        #[cfg(feature = "gpu")]
        animating: Cell::new(false),
        cursor: (0.0, 0.0),
        over_text: false,
        caret: None,
        mods: winit::keyboard::ModifiersState::empty(),
        title: String::new(),
        next_tick: Instant::now(),
        next_frame: None,
    };
    event_loop.run_app(&mut app).expect("event loop failed");
}

impl App {
    fn redraw(&self) {
        self.dirty.set(true);
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }

    #[cfg(feature = "gpu")]
    fn paint_gpu(&mut self) -> bool {
        let Some(window) = self.window.clone() else { return false };
        let Some(gpu) = self.gpu.as_mut() else { return false };
        let size = window.inner_size();
        if size.width == 0 || size.height == 0 {
            return true;
        }
        let scale = window.scale_factor() as f32;
        gpu.resize(size.width, size.height);
        let resized = (self.ui.width, self.ui.height) != (size.width as f32 / scale, size.height as f32 / scale);
        if gpu.prepare(&crate::gpu::gpu_nodes(&self.ui.root)) {
            self.dirty.set(true);
        }
        if self.dirty.get() || resized || self.animating.get() {
            self.dirty.set(false);
            self.ui.resize(size.width as f32 / scale, size.height as f32 / scale);
            gpu.update(&mut self.ui, &mut self.frame, (size.width, size.height), scale);
            self.animating.set(crate::node::animations_active());
            self.dirty.set(false);
        }
        gpu.frame();
        if self.animating.get() || gpu.animated() {
            window.request_redraw();
        }
        let title = self.ui.title();
        if title != self.title {
            window.set_title(&title);
            self.title = title;
        }
        true
    }

    fn paint(&mut self) {
        #[cfg(reader)]
        if let Some(r) = self.reader.as_mut() {
            r.painted();
        }
        #[cfg(feature = "gpu")]
        if self.paint_gpu() {
            return;
        }
        let (Some(window), Some(surface)) = (self.window.clone(), self.surface.as_mut()) else { return };
        let start = Instant::now();
        let due = self.next_frame.take();
        let size = window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else { return };
        let scale = window.scale_factor() as f32;
        self.ui.resize(size.width as f32 / scale, size.height as f32 / scale);
        let changed = self.ui.render_changes(&mut self.frame, size.width, size.height, scale);
        let title = self.ui.title();
        if title != self.title {
            window.set_title(&title);
            self.title = title;
        }
        if surface.resize(w, h).is_err() {
            return;
        }
        let Ok(mut buf) = surface.buffer_mut() else { return };
        let Some(pm) = self.frame.pixmap() else { return };
        let stride = size.width as usize;
        // The buffer may still hold the previous frame; then only the changed areas are copied.
        let whole = Area { x0: 0, y0: 0, x1: size.width as i32, y1: size.height as i32 };
        let areas = if buf.age() == 1 { changed } else { vec![whole] };
        for a in areas {
            for y in a.y0 as usize..a.y1 as usize {
                let row = y * stride + a.x0 as usize..y * stride + a.x1 as usize;
                for (dst, px) in buf[row.clone()].iter_mut().zip(&pm.pixels()[row]) {
                    *dst = ((px.red() as u32) << 16) | ((px.green() as u32) << 8) | px.blue() as u32;
                }
            }
        }
        window.pre_present_notify();
        let _ = buf.present();
        // Keep frames coming while a transition is in flight, no faster than the screen shows them:
        // presenting from memory does not wait for the screen.
        if crate::node::animations_active() {
            let hz = window.current_monitor().and_then(|m| m.refresh_rate_millihertz()).filter(|hz| *hz > 0);
            self.next_frame = Some(frame_after(due, start, hz.unwrap_or(60_000)));
        }
    }
}

/// The time of the frame after the one drawn at `start`. `due` is when that one was to be drawn: counting
/// from it keeps the pace even when the loop wakes up late. `mhz` is the refresh rate in millihertz.
fn frame_after(due: Option<Instant>, start: Instant, mhz: u32) -> Instant {
    let period = Duration::from_secs_f64(1000.0 / mhz as f64);
    (due.unwrap_or(start).min(start) + period).max(start)
}

fn function_key(k: &WKey) -> Option<&'static str> {
    Some(match k {
        WKey::Named(NamedKey::F1) => "F1",
        WKey::Named(NamedKey::F2) => "F2",
        WKey::Named(NamedKey::F3) => "F3",
        WKey::Named(NamedKey::F4) => "F4",
        WKey::Named(NamedKey::F5) => "F5",
        WKey::Named(NamedKey::F6) => "F6",
        WKey::Named(NamedKey::F7) => "F7",
        WKey::Named(NamedKey::F8) => "F8",
        WKey::Named(NamedKey::F9) => "F9",
        WKey::Named(NamedKey::F10) => "F10",
        WKey::Named(NamedKey::F11) => "F11",
        WKey::Named(NamedKey::F12) => "F12",
        _ => return None,
    })
}

/// Letters and digits by their place on the keyboard, and the named keys that go with Ctrl.
fn key_name(c: KeyCode) -> Option<&'static str> {
    use KeyCode::*;
    const KEYS: [(KeyCode, &str); 38] = [
        (KeyA, "A"),
        (KeyB, "B"),
        (KeyC, "C"),
        (KeyD, "D"),
        (KeyE, "E"),
        (KeyF, "F"),
        (KeyG, "G"),
        (KeyH, "H"),
        (KeyI, "I"),
        (KeyJ, "J"),
        (KeyK, "K"),
        (KeyL, "L"),
        (KeyM, "M"),
        (KeyN, "N"),
        (KeyO, "O"),
        (KeyP, "P"),
        (KeyQ, "Q"),
        (KeyR, "R"),
        (KeyS, "S"),
        (KeyT, "T"),
        (KeyU, "U"),
        (KeyV, "V"),
        (KeyW, "W"),
        (KeyX, "X"),
        (KeyY, "Y"),
        (KeyZ, "Z"),
        (Digit0, "0"),
        (Digit1, "1"),
        (Digit2, "2"),
        (Digit3, "3"),
        (Digit4, "4"),
        (Digit5, "5"),
        (Digit6, "6"),
        (Digit7, "7"),
        (Digit8, "8"),
        (Digit9, "9"),
        (Space, "Space"),
        (Enter, "Enter"),
    ];
    KEYS.iter().find(|k| k.0 == c).map(|k| k.1)
}

fn chord(ctrl: bool, shift: bool, alt: bool, key: &str) -> String {
    format!(
        "{}{}{}{key}",
        if ctrl { "Ctrl+" } else { "" },
        if shift { "Shift+" } else { "" },
        if alt { "Alt+" } else { "" }
    )
}

impl ApplicationHandler<Call> for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let mut attrs = Window::default_attributes()
            .with_title(self.ui.title())
            // Screen readers have to know the window before it appears.
            .with_visible(cfg!(not(reader)))
            .with_inner_size(LogicalSize::new(self.ui.width as f64, self.ui.height as f64));
        let least = |name| self.ui.root.len(name).unwrap_or(0.0) as f64;
        let (w, h) = (least("minWidth"), least("minHeight"));
        if w > 0.0 || h > 0.0 {
            attrs = attrs.with_min_inner_size(LogicalSize::new(w, h));
        }
        let window = Arc::new(el.create_window(attrs).expect("cannot create a window"));
        #[cfg(reader)]
        if let Some(p) = PROXY.lock().unwrap_or_else(|e| e.into_inner()).0.clone() {
            self.reader = Some(crate::reader::Reader::new(el, &window, p));
        }
        #[cfg(feature = "gpu")]
        {
            self.gpu = crate::gpu::Gpu::new(window.clone());
            crate::paint::GPU_ACTIVE.with(|g| g.set(self.gpu.is_some()));
            if self.gpu.is_none() {
                eprintln!("[weft] no GPU adapter, drawing on the CPU");
            }
        }
        if !crate::paint::GPU_ACTIVE.with(|g| g.get()) {
            let ctx = softbuffer::Context::new(window.clone()).expect("softbuffer context");
            self.surface = Some(softbuffer::Surface::new(&ctx, window.clone()).expect("softbuffer surface"));
        }
        let w = Arc::downgrade(&window);
        let dirty = self.dirty.clone();
        crate::reactive::set_change_hook(Some(Rc::new(move || {
            dirty.set(true);
            if let Some(w) = w.upgrade() {
                w.request_redraw();
            }
        })));
        crate::clipboard::connect(&window);
        #[cfg(reader)]
        window.set_visible(true);
        self.window = Some(window);
        self.redraw();
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let scale = self.window.as_ref().map_or(1.0, |w| w.scale_factor() as f32);
        #[cfg(reader)]
        if let (Some(r), Some(w)) = (self.reader.as_mut(), &self.window) {
            r.window_event(w, &event);
        }
        match event {
            WindowEvent::CloseRequested => {
                self.ui.root.emit("closeRequested", &[]);
                if KEEP_OPEN.take() {
                    self.redraw();
                } else {
                    el.exit();
                }
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => self.redraw(),
            WindowEvent::RedrawRequested => self.paint(),
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = (position.x as f32 / scale, position.y as f32 / scale);
                self.ui.pointer_move(self.cursor.0, self.cursor.1);
                if self.ui.is_dragging() {
                    self.redraw();
                }
            }
            // What is held stays held outside of the window too.
            WindowEvent::CursorLeft { .. } if !self.ui.is_dragging() => self.ui.pointer_move(-1.0, -1.0),
            WindowEvent::MouseWheel { delta, .. } => {
                let dy = match delta {
                    winit::event::MouseScrollDelta::LineDelta(_, y) => -y * 48.0,
                    winit::event::MouseScrollDelta::PixelDelta(p) => -(p.y as f32) / scale,
                };
                self.ui.wheel(self.cursor.0, self.cursor.1, dy);
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                let (x, y) = self.cursor;
                match state {
                    ElementState::Pressed if self.mods.shift_key() => self.ui.pointer_down_with_shift(x, y),
                    ElementState::Pressed => self.ui.pointer_down(x, y),
                    ElementState::Released => self.ui.pointer_up(x, y),
                }
                self.redraw();
            }
            WindowEvent::ModifiersChanged(m) => {
                self.mods = m.state();
            }
            WindowEvent::Ime(e) => {
                match e {
                    Ime::Preedit(text, caret) => self.ui.compose(&text, caret.map(|c| c.1)),
                    Ime::Commit(text) => self.ui.text_input(&text),
                    Ime::Enabled | Ime::Disabled => self.ui.compose("", None),
                }
                self.redraw();
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                let shift = self.mods.shift_key();
                // Ctrl on Windows/Linux, Cmd (Super) on macOS, for clipboard and select-all.
                let cmd = self.mods.control_key() || self.mods.super_key();
                // By the place of the key, not by its letter: Ctrl+C works in the Russian layout too.
                let code = match event.physical_key {
                    PhysicalKey::Code(c) => Some(c),
                    _ => None,
                };
                if !cmd && let Some(name) = function_key(&event.logical_key) {
                    self.ui.shortcut(&chord(false, shift, self.mods.alt_key(), name));
                    self.redraw();
                    return;
                }
                let pick = |plain, shifted| Some(if shift { shifted } else { plain });
                let named = match &event.logical_key {
                    WKey::Named(NamedKey::Backspace) => Some(Key::Backspace),
                    WKey::Named(NamedKey::Delete) => Some(Key::Delete),
                    WKey::Named(NamedKey::ArrowLeft) if cmd => pick(Key::WordLeft, Key::SelectWordLeft),
                    WKey::Named(NamedKey::ArrowRight) if cmd => pick(Key::WordRight, Key::SelectWordRight),
                    WKey::Named(NamedKey::ArrowLeft) => pick(Key::Left, Key::SelectLeft),
                    WKey::Named(NamedKey::ArrowRight) => pick(Key::Right, Key::SelectRight),
                    WKey::Named(NamedKey::Home) if cmd => pick(Key::DocHome, Key::SelectDocHome),
                    WKey::Named(NamedKey::End) if cmd => pick(Key::DocEnd, Key::SelectDocEnd),
                    WKey::Named(NamedKey::Home) => pick(Key::Home, Key::SelectHome),
                    WKey::Named(NamedKey::End) => pick(Key::End, Key::SelectEnd),
                    WKey::Named(NamedKey::Enter) if !cmd => Some(Key::Enter),
                    WKey::Named(NamedKey::Tab) => pick(Key::Tab, Key::BackTab),
                    WKey::Named(NamedKey::Space) if !cmd => Some(Key::Space),
                    WKey::Named(NamedKey::Escape) => Some(Key::Escape),
                    WKey::Named(NamedKey::ArrowUp) => pick(Key::Up, Key::SelectUp),
                    WKey::Named(NamedKey::ArrowDown) => pick(Key::Down, Key::SelectDown),
                    WKey::Named(NamedKey::PageUp) => Some(Key::PageUp),
                    WKey::Named(NamedKey::PageDown) => Some(Key::PageDown),
                    _ if cmd => match code {
                        Some(KeyCode::KeyA) => Some(Key::SelectAll),
                        Some(KeyCode::KeyC) => Some(Key::Copy),
                        Some(KeyCode::KeyX) => Some(Key::Cut),
                        Some(KeyCode::KeyV) => Some(Key::Paste),
                        Some(KeyCode::KeyZ) => pick(Key::Undo, Key::Redo),
                        Some(KeyCode::KeyY) => Some(Key::Redo),
                        Some(KeyCode::Slash) => Some(Key::ToggleComment),
                        _ => None,
                    },
                    _ => None,
                };
                if named.is_none()
                    && cmd
                    && let Some(name) = function_key(&event.logical_key).or_else(|| code.and_then(key_name))
                {
                    self.ui.shortcut(&chord(true, shift, self.mods.alt_key(), name));
                }
                match named {
                    Some(k) => self.ui.key(k),
                    // A plain character types; with Ctrl/Cmd held it is a shortcut, not text.
                    None if !cmd => {
                        if let Some(t) = &event.text {
                            self.ui.text_input(t);
                        }
                    }
                    None => {}
                }
                self.redraw();
            }
            _ => {}
        }
    }

    fn user_event(&mut self, _: &ActiveEventLoop, call: Call) {
        match call {
            Call::Wake => {}
            #[cfg(reader)]
            Call::Reader(what) => {
                if let Some(r) = self.reader.as_mut() {
                    r.asked(what, &mut self.ui);
                    self.redraw();
                }
                return;
            }
        }
        // out of its place while it runs: it may set another one
        if let Some(mut f) = ON_WAKE.with(|w| w.borrow_mut().take()) {
            f(&mut self.ui);
            ON_WAKE.with(|w| {
                w.borrow_mut().get_or_insert(f);
            });
            crate::flush();
            self.redraw();
        }
    }

    fn exiting(&mut self, _el: &ActiveEventLoop) {
        crate::clipboard::disconnect();
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        // Start pending Http fetches and apply any that finished. Changing the Http node's
        // properties flows through the reactive tree and asks for a redraw on its own.
        let fetching = crate::net::pump(&self.ui.root);
        let ws_live = crate::ws::pump(&self.ui.root);
        let mut wake: Option<Instant> = (fetching || ws_live).then(|| Instant::now() + Duration::from_millis(30));
        if let Some(w) = &self.window {
            crate::dialogs::pump_over(&self.ui.root, w);
            let over_text = self.ui.over_text();
            if over_text != self.over_text {
                w.set_cursor(if over_text { CursorIcon::Text } else { CursorIcon::Default });
                self.over_text = over_text;
            }
            // Input methods only where there is text to type, and their list at the caret.
            let caret = self.ui.caret();
            if caret != self.caret {
                if caret.is_some() != self.caret.is_some() {
                    self.ui.compose("", None);
                    w.set_ime_allowed(caret.is_some());
                }
                if let Some(c) = caret {
                    let size = LogicalSize::new(c.w, c.h);
                    w.set_ime_cursor_area(winit::dpi::LogicalPosition::new(c.x, c.y), size);
                }
                self.caret = caret;
            }
        }
        #[cfg(reader)]
        if let (Some(r), Some(w)) = (self.reader.as_mut(), &self.window)
            && let Some(t) = r.tell(&self.ui, w.scale_factor() as f32)
        {
            wake = Some(wake.map_or(t, |w| w.min(t)));
        }
        for t in [self.ui.pump_tooltip(), self.ui.pump_drag()].into_iter().flatten() {
            wake = Some(wake.map_or(t, |w| w.min(t)));
        }
        // Timers schedule their own next deadline; fold it into the wake time.
        if let Some(t) = crate::timer::pump(&self.ui.root) {
            wake = Some(wake.map_or(t, |w| w.min(t)));
        }
        if let (Some(t), Some(w)) = (self.next_frame, &self.window) {
            if Instant::now() >= t {
                w.request_redraw();
            } else {
                wake = Some(wake.map_or(t, |w| w.min(t)));
            }
        }
        if let Some(tick) = self.tick.as_mut() {
            let now = Instant::now();
            if now >= self.next_tick {
                if tick(&mut self.ui) {
                    #[cfg(feature = "gpu")]
                    if let Some(g) = self.gpu.as_mut() {
                        g.forget_nodes();
                    }
                    self.redraw();
                }
                self.next_tick = now + Duration::from_millis(200);
            }
            wake = Some(wake.map_or(self.next_tick, |w| w.min(self.next_tick)));
        }
        // A deadline left from before is in the past and would keep the loop spinning.
        el.set_control_flow(wake.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_follow_the_screen() {
        let t = Instant::now();
        let ms = Duration::from_millis;
        assert_eq!(frame_after(None, t, 50_000), t + ms(20));
        // Drawn 5 ms late: the next one is still on time.
        assert_eq!(frame_after(Some(t), t + ms(5), 50_000), t + ms(20));
        // Drawn early, because the pointer moved: a whole period from now.
        assert_eq!(frame_after(Some(t + ms(10)), t, 50_000), t + ms(20));
        // Slower than the screen: at once, without catching up on what was missed.
        assert_eq!(frame_after(Some(t), t + ms(70), 50_000), t + ms(70));
    }
}
