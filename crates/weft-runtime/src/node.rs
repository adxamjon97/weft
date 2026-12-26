use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use weft_schema::{ElementDef, Init};

use crate::reactive::{Owner, Prop};
use crate::value::Value;

/// An element, shared: `ui.root()`, `find("id")`. A clone is the same element.
pub type NodeRc = Rc<Node>;
/// What `on` connects: gets the arguments of the signal.
pub type Handler = Rc<dyn Fn(&[Value])>;

/// A list of nodes produced by `if`/`for`; equal when it holds the same node objects.
#[derive(Clone, Default)]
pub struct NodeList(pub Rc<Vec<NodeRc>>);

impl PartialEq for NodeList {
    fn eq(&self, other: &Self) -> bool {
        self.0.len() == other.0.len() && self.0.iter().zip(other.0.iter()).all(|(a, b)| Rc::ptr_eq(a, b))
    }
}

/// A place among the children.
pub enum Slot {
    Node(NodeRc),
    /// Children computed by a binding (`if` / `for`).
    Dynamic(Prop<NodeList>),
}

/// A rectangle in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    /// Is the point inside?
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}

/// Per-element mutable state that is not a property (text editing caret, cached text layout...).
#[derive(Default)]
pub struct State {
    /// CodeEditor: the document, its history and the place on the screen.
    pub code: Option<Box<crate::code::Code>>,
    pub caret: usize,
    /// Text selection anchor (the fixed end; the moving end is `caret`). None = no selection.
    pub sel_anchor: Option<usize>,
    /// TextInput, TextArea: undo and redo, from the first change by the user.
    pub history: Option<Box<crate::history::Field>>,
    /// TextInput: how much of a text wider than the field is hidden on the left.
    pub text_left: f32,
    /// TextArea: how much of a text higher than the field is hidden above.
    pub text_top: f32,
    /// TextArea: the caret that was brought into sight; the wheel may then take it away.
    pub caret_seen: Option<usize>,
    /// Text shaped in logical pixels (layout, hit testing).
    pub text_cache: Option<crate::text::TextCache>,
    /// Text shaped in device pixels (drawing on HiDPI screens).
    pub draw_cache: Option<crate::text::TextCache>,
    /// Decoded image: (source path, pixels).
    pub image: Option<(String, Option<Rc<tiny_skia::Pixmap>>)>,
    /// Svg / Icon / Image(.svg): (source and color, parsed picture).
    pub svg: Option<(String, Option<std::rc::Rc<crate::svg::Svg>>)>,
    /// ScrollView / ListView: how far the content can scroll.
    pub scroll_max: f32,
    /// Virtualized ListView (`rowHeight > 0`): index of the first row in the rendered window, and
    /// the total number of rows. Set during layout so build and store agree on the same window.
    pub virt_first: usize,
    pub virt_total: usize,
    /// ComboBox: option under the pointer while the list is open.
    pub popup_hover: Option<usize>,
    /// Live transitions for `animate`d properties: property name -> its running tween.
    pub tweens: HashMap<String, Tween>,
    /// Http: the last URL a fetch was started for, so the same URL is not re-fetched every frame.
    pub http_sent: Option<String>,
    /// WebSocket: the URL the live connection is for (so the same URL is not reconnected each frame).
    pub ws_url: Option<String>,
    /// WebSocket: the last `send` value dispatched, so an unchanged value is not re-sent each frame.
    pub ws_sent: Option<String>,
    /// WebSocket: this node's connection id in the ws registry.
    pub ws_id: Option<u64>,
    /// FileDialog: `open` was true when last looked at, so the dialog is open already.
    pub dialog_open: bool,
    /// Timer: when this timer last fired, so the next tick is scheduled from there.
    pub timer_at: Option<crate::clock::Instant>,
    /// `enter:` transition — when this element first appeared (set on first paint).
    pub enter_start: Option<crate::clock::Instant>,
    /// `exit:` transition — when this element began animating out (set by reconcile when it is
    /// removed from a dynamic `if`/`for` slot). While set, the element is retained and fading.
    pub exit_start: Option<crate::clock::Instant>,
    /// The root: the tooltip under the pointer.
    pub tip: Option<crate::tooltip::Tip>,
}

/// A running transition of one property, from `from` to `to` over `dur` seconds.
#[derive(Clone)]
pub struct Tween {
    pub from: Value,
    pub to: Value,
    pub start: crate::clock::Instant,
    pub dur: f32,
}

/// The visual form of an `enter`/`exit` transition.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TransKind {
    /// Opacity only.
    Fade,
    /// Opacity plus a short vertical slide (up on enter, down on exit).
    Slide,
    /// Opacity plus a scale from slightly smaller to full size.
    Scale,
}

impl TransKind {
    pub fn parse(name: &str) -> TransKind {
        match name {
            "slide" => TransKind::Slide,
            "scale" => TransKind::Scale,
            _ => TransKind::Fade,
        }
    }
}

/// An `enter:`/`exit:` transition declaration.
#[derive(Clone, Copy)]
pub struct Lifecycle {
    pub ms: u32,
    pub easing: Easing,
    pub kind: TransKind,
}

/// The per-frame visual effect of an active `enter`/`exit` transition: an opacity multiplier and
/// a logical-space offset and scale to apply to the element's subtree.
#[derive(Clone, Copy)]
pub struct Fx {
    pub opacity: f32,
    pub dx: f32,
    pub dy: f32,
    pub scale: f32,
}

impl Fx {
    pub const NONE: Fx = Fx { opacity: 1.0, dx: 0.0, dy: 0.0, scale: 1.0 };
    pub fn is_transform(&self) -> bool {
        self.dx != 0.0 || self.dy != 0.0 || self.scale != 1.0
    }
}

/// The timing curve an `animate` declaration follows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Easing {
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
}

impl Easing {
    pub fn parse(name: &str) -> Easing {
        match name {
            "easeIn" => Easing::EaseIn,
            "easeOut" => Easing::EaseOut,
            "easeInOut" => Easing::EaseInOut,
            _ => Easing::Linear,
        }
    }

    /// The CSS `animation-timing-function` name for this curve.
    pub fn css_name(self) -> &'static str {
        match self {
            Easing::Linear => "linear",
            Easing::EaseIn => "ease-in",
            Easing::EaseOut => "ease-out",
            Easing::EaseInOut => "ease-in-out",
        }
    }

    /// Reshape linear progress `t` (0..1) along this curve.
    pub fn apply(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Easing::Linear => t,
            Easing::EaseIn => t * t,
            Easing::EaseOut => 1.0 - (1.0 - t) * (1.0 - t),
            Easing::EaseInOut => {
                if t < 0.5 {
                    2.0 * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
                }
            }
        }
    }
}

/// Handlers that emit each other's signals without end would overflow the stack.
const MAX_CALLS: u32 = 64;
const MOST_CALLS: u32 = 1_000_000;

/// Kinds that something looks for in the whole tree on every frame.
const SOUGHT: [&str; 8] = ["Dialog", "FileDialog", "ComboBox", "Timer", "Http", "WebSocket", "Shader", "Viewport3D"];

fn count(def: &ElementDef, by: i32) {
    // The thread may be ending.
    let _ = ALL.try_with(|n| n.set(n.get() + by));
    if let Some(i) = SOUGHT.iter().position(|k| *k == def.name) {
        let _ = LIVE.try_with(|l| {
            let mut n = l.get();
            n[i] += by;
            l.set(n);
        });
    }
}

/// More elements than any window shows, and all the memory of a small computer. Every turn of a `for`
/// counts as one too.
const MOST: i32 = 100_000;

/// Whether there are so many elements that a `for` has to stop adding more; says so.
#[doc(hidden)]
pub fn crowded() -> bool {
    let full = ALL.get() >= MOST;
    if full && !TOLD.replace(true) {
        eprintln!("weft: a `for` stops at {MOST} elements; a `ListView` with `rowHeight` shows a list of any length");
    }
    full
}

impl Drop for Node {
    fn drop(&mut self) {
        count(self.def, -1);
    }
}

thread_local! {
    /// How many elements exist, and whether it was said that there are too many.
    static ALL: Cell<i32> = const { Cell::new(0) };
    static TOLD: Cell<bool> = const { Cell::new(false) };
    /// How many handlers run inside each other, and how many ran since the first of them began.
    static CALLS: Cell<(u32, u32)> = const { Cell::new((0, 0)) };
    /// How many elements of each of `SOUGHT` exist.
    static LIVE: Cell<[i32; SOUGHT.len()]> = const { Cell::new([0; SOUGHT.len()]) };
    /// Some element has an `exit` transition; without one there is nothing to reconcile.
    static ANY_EXIT: Cell<bool> = const { Cell::new(false) };
    /// `animations: false` of the window: every change shows at once.
    static STILL: Cell<bool> = const { Cell::new(false) };
    static ANIM_ACTIVE: Cell<bool> = const { Cell::new(false) };
    static CLOCK_BASE: crate::clock::Instant = crate::clock::Instant::now();
    /// The default of most text properties, shared.
    static EMPTY: Rc<str> = Rc::from("");
    static FRAME_CLOCK: Cell<Option<crate::clock::Instant>> = const { Cell::new(None) };
    static CLOCK_FROZEN: Cell<Option<u64>> = const { Cell::new(None) };
    /// Whether the current keyboard focus should show a focus ring. True when focus moved by
    /// keyboard (Tab), false when it was set by a pointer click (like CSS `:focus-visible`).
    static FOCUS_VISIBLE: Cell<bool> = const { Cell::new(false) };
}

/// Mark whether the focused control should draw a keyboard focus ring.
pub fn set_focus_visible(v: bool) {
    FOCUS_VISIBLE.with(|c| c.set(v));
}

/// Whether the focused control should draw a keyboard focus ring (see `set_focus_visible`).
pub fn focus_visible() -> bool {
    FOCUS_VISIBLE.with(|c| c.get())
}

/// Run `f` with the animation clock standing still.
pub fn with_frame_clock<R>(f: impl FnOnce() -> R) -> R {
    let prev = FRAME_CLOCK.replace(Some(now()));
    let r = f();
    FRAME_CLOCK.set(prev);
    r
}

/// The animation clock. Returns the real time, unless a frozen time has been set (used by
/// one-shot `weft render` and by tests to sample animations at a chosen moment).
pub fn now() -> crate::clock::Instant {
    if let Some(t) = FRAME_CLOCK.get() {
        return t;
    }
    CLOCK_FROZEN.with(|f| match f.get() {
        Some(ms) => CLOCK_BASE.with(|b| *b + std::time::Duration::from_millis(ms)),
        None => crate::clock::Instant::now(),
    })
}

/// Freeze the animation clock at `ms` after the (fixed) base instant. Advancing `ms` between
/// frames drives animations deterministically.
pub fn freeze_clock(ms: u64) {
    CLOCK_FROZEN.with(|f| f.set(Some(ms)));
}

/// Resume the real-time animation clock.
pub fn unfreeze_clock() {
    CLOCK_FROZEN.with(|f| f.set(None));
}

/// Whether `animate`, `enter` and `exit` take time (the `animations` of the window).
pub(crate) fn set_animations(on: bool) {
    STILL.set(!on);
}

/// True if a transition advanced since the last check, and clears the flag. The window loop calls
/// this after painting to decide whether to ask for another frame.
pub fn animations_active() -> bool {
    ANIM_ACTIVE.with(|a| a.replace(false))
}

/// Has any element declared an `exit` transition so far?
pub(crate) fn any_exit() -> bool {
    ANY_EXIT.get()
}

/// Reconcile `enter`/`exit` transitions across the whole tree once per frame (called at the top
/// of layout, so retained exiting elements are laid out and painted). Returns true while any
/// element is still animating out, so the window keeps requesting frames.
pub fn tick_lifecycles(root: &NodeRc) -> bool {
    if !ANY_EXIT.get() {
        return false;
    }
    let mut active = root.reconcile_exits();
    for c in root.children() {
        if tick_lifecycles(&c) {
            active = true;
        }
    }
    active
}

/// A `theme.x` constant as what it stands for now.
fn drawn(v: Value) -> Value {
    match v {
        Value::Color(c) => Value::Color(crate::theme::resolve_color(c)),
        Value::Real(r) => Value::Real(crate::theme::resolve_real(r)),
        v => v,
    }
}

fn lerp_value(from: &Value, to: &Value, t: f32) -> Value {
    match (from, to) {
        (Value::Color(a), Value::Color(b)) => {
            let ch = |sh: u32| {
                let fa = ((a >> sh) & 0xff) as f32;
                let fb = ((b >> sh) & 0xff) as f32;
                ((fa + (fb - fa) * t).round() as u32).min(255) << sh
            };
            Value::Color(ch(24) | ch(16) | ch(8) | ch(0))
        }
        (fv, tv) if matches!(fv, Value::Int(_) | Value::Real(_)) && matches!(tv, Value::Int(_) | Value::Real(_)) => {
            Value::Real(fv.as_real() + (tv.as_real() - fv.as_real()) * t as f64)
        }
        // Non-numeric values snap at the end of the transition.
        _ => {
            if t >= 1.0 {
                to.clone()
            } else {
                from.clone()
            }
        }
    }
}

/// One element on the screen: its properties by name, its signals and its children.
pub struct Node {
    /// Its built-in type.
    pub def: &'static ElementDef,
    /// Name used in the source (component name or element type).
    pub name: String,
    /// The `id: name` from the source.
    pub id_name: Option<String>,
    /// The properties that something has bound, set or watched, and the user's own. Any other one
    /// still has the default from `def`; most elements use a few of their thirty or so.
    props: RefCell<Vec<(Cow<'static, str>, Prop<Value>)>>,
    children: RefCell<Vec<Slot>>,
    handlers: RefCell<HashMap<String, Vec<Handler>>>,
    parent: RefCell<Weak<Node>>,
    /// Absolute geometry from the last layout, in logical pixels.
    pub geom: Cell<Rect>,
    /// Everything this element and its descendants cover (children may overflow `geom`), with
    /// shadows. Set by layout; painting skips the subtree when this is outside the clip.
    #[doc(hidden)]
    pub ink: Cell<Rect>,
    #[doc(hidden)]
    pub state: RefCell<State>,
    /// `animate <prop>: <ms> <easing>` declarations: property name -> (duration ms, easing curve).
    animations: RefCell<Vec<(String, u32, Easing)>>,
    /// `enter:`/`exit:` transitions.
    enter: Cell<Option<Lifecycle>>,
    exit: Cell<Option<Lifecycle>>,
    /// Children that were removed from a dynamic slot but have an `exit` transition, kept alive
    /// (still laid out and painted, fading) until their exit animation finishes.
    exiting: RefCell<Vec<NodeRc>>,
    /// The dynamic children seen at the last reconcile, to detect which ones left this frame.
    last_dyn: RefCell<Vec<NodeRc>>,
    persist: RefCell<Vec<String>>,
    /// A ListView whose rows are created on demand.
    #[doc(hidden)]
    pub lazy: RefCell<Option<Rc<crate::lazy::LazyRows>>>,
    /// Itself, to be the owner of its cells.
    me: Weak<Node>,
    pub(crate) laid: crate::layout::Laid,
}

impl Owner for Node {
    fn cell_changed(&self, what: u8) {
        crate::layout::changed(self, what);
    }
}

pub fn init_value(i: Init) -> Value {
    match i {
        Init::Auto => Value::Void,
        Init::Int(v) => Value::Int(v),
        Init::Real(v) => Value::Real(v as f64),
        Init::Bool(v) => Value::Bool(v),
        Init::Str("") => Value::Str(EMPTY.with(Rc::clone)),
        Init::Str(v) => Value::str(v),
        Init::Color(v) => Value::Color(v),
        Init::Enum(v) => Value::Enum(v),
    }
}

impl Node {
    /// A free element of a built-in type, with the defaults of its properties.
    pub fn new(def: &'static ElementDef, name: impl Into<String>) -> NodeRc {
        Node::with_id(def, name, None)
    }

    /// The same with an `id`.
    pub fn with_id(def: &'static ElementDef, name: impl Into<String>, id: Option<String>) -> NodeRc {
        count(def, 1);
        Rc::new_cyclic(|me| Node {
            def,
            name: name.into(),
            id_name: id,
            props: RefCell::new(Vec::new()),
            children: RefCell::new(Vec::new()),
            handlers: RefCell::new(HashMap::new()),
            parent: RefCell::new(Weak::new()),
            geom: Cell::new(Rect::default()),
            ink: Cell::new(Rect::default()),
            state: RefCell::new(State::default()),
            animations: RefCell::new(Vec::new()),
            enter: Cell::new(None),
            exit: Cell::new(None),
            exiting: RefCell::new(Vec::new()),
            last_dyn: RefCell::new(Vec::new()),
            persist: RefCell::new(Vec::new()),
            lazy: RefCell::new(None),
            me: me.clone(),
            laid: Default::default(),
        })
    }

    /// Hold `other`, which is not in the tree (a `store`), as long as this element lives.
    pub fn keep(&self, other: NodeRc) {
        // Rare, so without a field of its own: a handler that is never called.
        self.on("", move |_| {
            let _ = &other;
        });
    }

    /// The built-in type: `Button`, `Text`; for a component, what it is made of.
    pub fn kind(&self) -> &'static str {
        self.def.name
    }

    /// Declare a user property (`property int count`).
    pub fn add_prop(&self, name: &str, initial: Value) {
        if self.def.prop(name).is_none() && self.cell(name).is_none() {
            self.props.borrow_mut().push((Cow::Owned(name.to_string()), Prop::new(initial)));
        }
    }

    fn cell(&self, name: &str) -> Option<Prop<Value>> {
        self.props.borrow().iter().find(|(n, _)| n == name).map(|(_, p)| p.clone())
    }

    /// The property as a cell to bind, watch or link; made on the first request. To only read the
    /// value, `get` and `peek` are cheaper.
    pub fn prop(&self, name: &str) -> Option<Prop<Value>> {
        self.cell(name).or_else(|| {
            let d = self.def.prop(name)?;
            let p = Prop::new(init_value(d.default));
            let what = crate::layout::effect(self.def, d.name);
            if what != 0 {
                p.owned_by(self.me.clone(), what);
            }
            self.props.borrow_mut().push((Cow::Borrowed(d.name), p.clone()));
            Some(p)
        })
    }

    /// The value without recording a dependency; `None` for an unknown name.
    pub fn peek(&self, name: &str) -> Option<Value> {
        match self.cell(name) {
            Some(p) => Some(p.get_untracked()),
            None => self.def.prop(name).map(|d| init_value(d.default)),
        }
    }

    /// Whether anything but the default can be in `name`.
    pub(crate) fn touched(&self, name: &str) -> bool {
        self.props.borrow().iter().any(|(n, _)| n == name)
    }

    /// Bring every cell up to date, so that each reports its next change.
    pub(crate) fn refresh_cells(&self) {
        let cells: Vec<_> = self.props.borrow().iter().map(|(_, p)| p.clone()).collect();
        for p in cells.iter().filter(|p| p.is_owned()) {
            p.get_untracked();
        }
    }

    /// Names of all properties, built-in and user ones.
    pub fn prop_names(&self) -> Vec<String> {
        let props = self.props.borrow();
        let own = props.iter().map(|(n, _)| n.as_ref()).filter(|n| self.def.prop(n).is_none());
        self.def.all_props().map(|p| p.name).chain(own).map(String::from).collect()
    }

    /// Tracked read (records a dependency inside bindings). Unknown names read as `Void`.
    pub fn get(&self, name: &str) -> Value {
        if crate::reactive::tracking() {
            self.prop(name).map(|p| p.get()).unwrap_or_default()
        } else {
            self.peek(name).unwrap_or_default()
        }
    }

    /// Change a property. An unknown name does nothing.
    pub fn set(&self, name: &str, v: impl Into<Value>) {
        let v = v.into();
        if let Some(p) = self.to_change(name, &v) {
            p.set(v);
        }
    }

    /// The cell that has to take the value `v`; none if `name` is untouched and `v` is its default.
    fn to_change(&self, name: &str, v: &Value) -> Option<Prop<Value>> {
        self.cell(name).or_else(|| {
            let d = self.def.prop(name)?;
            (init_value(d.default) != *v).then(|| self.prop(name)).flatten()
        })
    }

    /// Declare that `prop` eases to its new value over `ms` milliseconds (`animate prop: ms`),
    /// along the named easing curve (`linear`, `easeIn`, `easeOut`, `easeInOut`).
    pub fn add_animation(&self, prop: &str, ms: u32, easing: &str) {
        self.animations.borrow_mut().push((prop.to_string(), ms, Easing::parse(easing)));
    }

    #[doc(hidden)]
    pub fn has_animations(&self) -> bool {
        !self.animations.borrow().is_empty()
    }

    /// Declare the `enter:`/`exit:` transition (`enter: <kind> <ms> <easing>`).
    pub fn set_enter(&self, ms: u32, easing: &str, kind: &str) {
        self.enter.set(Some(Lifecycle { ms, easing: Easing::parse(easing), kind: TransKind::parse(kind) }));
    }
    #[doc(hidden)]
    pub fn set_exit(&self, ms: u32, easing: &str, kind: &str) {
        ANY_EXIT.set(true);
        self.exit.set(Some(Lifecycle { ms, easing: Easing::parse(easing), kind: TransKind::parse(kind) }));
    }

    /// True if this element has an `enter` or `exit` transition.
    pub fn has_lifecycle(&self) -> bool {
        self.enter.get().is_some() || self.exit.get().is_some()
    }
    /// True if this element animates out when removed.
    pub fn has_exit(&self) -> bool {
        self.exit.get().is_some()
    }
    /// The `enter` transition spec, if declared. Used by the web backend.
    pub fn enter_spec(&self) -> Option<Lifecycle> {
        self.enter.get()
    }

    /// Distance (logical px) an element slides over for a `slide` transition.
    const SLIDE_DIST: f32 = 16.0;
    /// Smallest scale a `scale` transition starts from.
    const SCALE_MIN: f32 = 0.85;

    /// The per-frame visual effect of the `enter`/`exit` transition: opacity plus a logical-space
    /// offset and scale (identity when settled or when no transition applies). Lazily starts the
    /// `enter` animation on first paint, and marks animations active while one is in progress so
    /// the window keeps requesting frames. Call from paint.
    pub fn lifecycle_fx(&self) -> Fx {
        let now = now();
        // `a` is visibility: 0 = gone, 1 = fully present. Exit (if active) overrides enter.
        let (a, kind) = if let (Some(lc), Some(start)) = (self.exit.get(), self.state.borrow().exit_start) {
            let dur = (lc.ms as f32 / 1000.0).max(0.001);
            let t = (now.duration_since(start).as_secs_f32() / dur).clamp(0.0, 1.0);
            if t < 1.0 {
                ANIM_ACTIVE.with(|a| a.set(true));
            }
            (1.0 - lc.easing.apply(t), lc.kind)
        } else if let Some(lc) = self.enter.get().filter(|_| !STILL.get()) {
            let start = {
                let mut st = self.state.borrow_mut();
                *st.enter_start.get_or_insert(now)
            };
            let dur = (lc.ms as f32 / 1000.0).max(0.001);
            let t = (now.duration_since(start).as_secs_f32() / dur).clamp(0.0, 1.0);
            if t < 1.0 {
                ANIM_ACTIVE.with(|a| a.set(true));
            }
            (lc.easing.apply(t), lc.kind)
        } else {
            return Fx::NONE;
        };
        match kind {
            TransKind::Fade => Fx { opacity: a, dx: 0.0, dy: 0.0, scale: 1.0 },
            // Slides up into place as it appears (and down as it leaves).
            TransKind::Slide => Fx { opacity: a, dx: 0.0, dy: (1.0 - a) * Self::SLIDE_DIST, scale: 1.0 },
            TransKind::Scale => {
                Fx { opacity: a, dx: 0.0, dy: 0.0, scale: Self::SCALE_MIN + (1.0 - Self::SCALE_MIN) * a }
            }
        }
    }

    /// The opacity multiplier alone from the current `enter`/`exit` transition.
    pub fn lifecycle_opacity(&self) -> f32 {
        self.lifecycle_fx().opacity
    }

    /// Reconcile this node's `exit` transitions once per frame: detect children that left a
    /// dynamic (`if`/`for`) slot and have an `exit` transition, retain them (fading), and drop
    /// those whose exit animation has finished. Returns true while any child is still exiting.
    pub fn reconcile_exits(self: &Rc<Self>) -> bool {
        // Nothing to do unless some dynamic child could exit, or something is already exiting.
        let has_dynamic = self.children.borrow().iter().any(|s| matches!(s, Slot::Dynamic(_)));
        if !has_dynamic && self.exiting.borrow().is_empty() {
            return false;
        }
        let now = now();
        // Current nodes in dynamic slots.
        let mut current: Vec<NodeRc> = Vec::new();
        for s in self.children.borrow().iter() {
            if let Slot::Dynamic(p) = s {
                current.extend(p.get_untracked().0.iter().cloned());
            }
        }
        let before = self.exiting.borrow().len();
        let mut joined = false;
        let is_in = |v: &[NodeRc], n: &NodeRc| v.iter().any(|m| Rc::ptr_eq(m, n));
        // Nodes present last frame but gone now, with an exit transition, begin exiting.
        let last = self.last_dyn.borrow().clone();
        for n in &last {
            if !is_in(&current, n) && n.has_exit() && !is_in(&self.exiting.borrow(), n) {
                n.state.borrow_mut().exit_start = Some(now);
                self.exiting.borrow_mut().push(n.clone());
                joined = true;
            }
        }
        // Drop exiting nodes whose fade is done, or that came back into the live set.
        self.exiting.borrow_mut().retain(|n| {
            if is_in(&current, n) {
                n.state.borrow_mut().exit_start = None;
                return false;
            }
            match (n.exit.get(), n.state.borrow().exit_start) {
                (Some(lc), Some(start)) if !STILL.get() => {
                    let dur = (lc.ms as f32 / 1000.0).max(0.001);
                    now.duration_since(start).as_secs_f32() < dur
                }
                _ => false,
            }
        });
        if joined || self.exiting.borrow().len() != before {
            self.cell_changed(crate::layout::SELF);
        }
        *self.last_dyn.borrow_mut() = current;
        !self.exiting.borrow().is_empty()
    }

    /// Mark `name` as a persisted property (`@persist`): saved and restored across runs.
    pub fn add_persist(&self, name: &str) {
        self.persist.borrow_mut().push(name.to_string());
    }

    /// The names of this node's persisted properties.
    pub fn persisted(&self) -> Vec<String> {
        self.persist.borrow().clone()
    }

    /// The display value of a property, easing toward its bound value when the property is
    /// `animate`d. Returns the plain value for a property with no transition. Call it from paint.
    pub fn anim_value(&self, name: &str) -> Value {
        let decl = self.animations.borrow().iter().find(|(p, _, _)| p == name).map(|(_, d, e)| (*d, *e));
        let Some((dur_ms, easing)) = decl else {
            return drawn(self.get(name));
        };
        let target = drawn(self.get(name));
        if STILL.get() {
            self.state.borrow_mut().tweens.remove(name);
            return target;
        }
        let now = now();
        let dur = (dur_ms as f32 / 1000.0).max(0.001);
        let mut st = self.state.borrow_mut();
        match st.tweens.get_mut(name) {
            None => {
                // First paint: start settled, so later changes animate from here.
                st.tweens.insert(name.to_string(), Tween { from: target.clone(), to: target.clone(), start: now, dur });
                target
            }
            Some(tw) => {
                if tw.to != target {
                    let cur = {
                        let raw = ((now - tw.start).as_secs_f32() / tw.dur).clamp(0.0, 1.0);
                        lerp_value(&tw.from, &tw.to, easing.apply(raw))
                    };
                    *tw = Tween { from: cur, to: target.clone(), start: now, dur };
                }
                let raw = ((now - tw.start).as_secs_f32() / tw.dur).clamp(0.0, 1.0);
                if raw < 1.0 {
                    ANIM_ACTIVE.with(|a| a.set(true));
                    lerp_value(&tw.from, &tw.to, easing.apply(raw))
                } else {
                    target
                }
            }
        }
    }

    /// See `Prop::set_by_user`. Text that is being typed outlives changes of other data in its row.
    /// A tick or a position does not: `false` for another row looks the same as `false` for this one.
    pub(crate) fn set_by_user(&self, name: &str, v: impl Into<Value>) {
        let v = v.into();
        if let Some(p) = self.to_change(name, &v) {
            let keep = matches!(v, Value::Str(_));
            p.set_by_user(v, keep);
        }
    }

    pub(crate) fn set_internal(&self, name: &str, v: Value) {
        if let Some(p) = self.to_change(name, &v) {
            p.set_internal(v);
        }
    }

    /// Call `f` when `signal` fires: `node.on("clicked", |_| ...)`.
    pub fn on(&self, signal: &str, f: impl Fn(&[Value]) + 'static) {
        self.handlers.borrow_mut().entry(signal.to_string()).or_default().push(Rc::new(f));
    }

    /// Does anything handle `signal`?
    pub fn has_handler(&self, signal: &str) -> bool {
        self.handlers.borrow().get(signal).is_some_and(|v| !v.is_empty())
    }

    /// Call the handlers of `signal`.
    pub fn emit(&self, signal: &str, args: &[Value]) {
        let hs: Vec<Handler> = self.handlers.borrow().get(signal).cloned().unwrap_or_default();
        let (deep, all) = CALLS.get();
        if hs.is_empty() || all >= MOST_CALLS {
            return;
        }
        if deep >= MAX_CALLS {
            eprintln!("weft: `{signal}` of `{}` is not called: the handlers call each other without end", self.name);
            // Nor what the handlers above still want to call: two calls in each would take forever.
            CALLS.set((deep, MOST_CALLS));
            return;
        }
        CALLS.set((deep + 1, all + 1));
        for h in hs {
            crate::reactive::untracked(|| h(args));
        }
        CALLS.set(if deep == 0 { (0, 0) } else { (deep, CALLS.get().1) });
    }

    /// Add an element to the end of the children.
    pub fn add_child(self: &Rc<Self>, child: NodeRc) {
        *child.parent.borrow_mut() = Rc::downgrade(self);
        self.children.borrow_mut().push(Slot::Node(child));
        self.cell_changed(crate::layout::SELF);
    }

    #[doc(hidden)]
    pub fn add_dynamic(self: &Rc<Self>, list: Prop<NodeList>) {
        list.owned_by(self.me.clone(), crate::layout::SELF);
        self.children.borrow_mut().push(Slot::Dynamic(list));
        self.cell_changed(crate::layout::SELF);
    }

    #[doc(hidden)]
    pub fn adopt(self: &Rc<Self>, child: &NodeRc) {
        *child.parent.borrow_mut() = Rc::downgrade(self);
    }

    /// The element around this one; none for the root.
    pub fn parent(&self) -> Option<NodeRc> {
        self.parent.borrow().upgrade()
    }

    /// Current children, with `if`/`for` expanded. Untracked.
    pub fn children(&self) -> Vec<NodeRc> {
        let mut out = Vec::new();
        for s in self.children.borrow().iter() {
            match s {
                Slot::Node(n) => out.push(n.clone()),
                Slot::Dynamic(p) => out.extend(p.get_untracked().0.iter().cloned()),
            }
        }
        // Children on their way out (removed from a dynamic slot but still fading) stay in the
        // tree, after the live children, until their `exit` animation finishes.
        out.extend(self.exiting.borrow().iter().cloned());
        out
    }

    /// For the holder of a body of `if`/`for`: what it shows now, handed over to `parent`.
    /// Recorded as a dependency, so an `if` or `for` right inside the body stays alive.
    pub fn body(&self, parent: &Weak<Node>) -> Vec<NodeRc> {
        let mut out = Vec::new();
        for s in self.children.borrow().iter() {
            match s {
                Slot::Node(n) => out.push(n.clone()),
                Slot::Dynamic(p) => out.extend(p.get().0.iter().cloned()),
            }
        }
        for c in &out {
            *c.parent.borrow_mut() = parent.clone();
        }
        out
    }

    /// Visit this node and all visible descendants (pre-order).
    pub fn walk(self: &Rc<Self>, f: &mut dyn FnMut(&NodeRc)) {
        f(self);
        for c in self.children() {
            if c.get("visible").as_bool() {
                c.walk(f);
            }
        }
    }

    /// `walk`, but only the elements of these kinds (from `SOUGHT`); costs nothing when none exist.
    pub(crate) fn walk_kinds(self: &Rc<Self>, kinds: &[&str], f: &mut dyn FnMut(&NodeRc)) {
        let live = LIVE.get();
        debug_assert!(kinds.iter().all(|k| SOUGHT.contains(k)));
        if SOUGHT.iter().zip(live).any(|(k, n)| n > 0 && kinds.contains(k)) {
            self.walk(&mut |n| {
                if kinds.contains(&n.kind()) {
                    f(n);
                }
            });
        }
    }

    /// Find a descendant by `id`.
    pub fn find(self: &Rc<Self>, id: &str) -> Option<NodeRc> {
        let mut found = None;
        self.walk(&mut |n| {
            if found.is_none() && n.id_name.as_deref() == Some(id) {
                found = Some(n.clone());
            }
        });
        found
    }

    // Typed helpers used by layout and painting.
    /// A property as a number, never NaN or infinite.
    pub fn real(&self, name: &str) -> f32 {
        let v = crate::theme::resolve_real(self.get(name).as_real()) as f32;
        // The difference of two of them is a number, too.
        if v.is_nan() { 0.0 } else { v.clamp(f32::MIN / 4.0, f32::MAX / 4.0) }
    }
    /// A property as a length: see `Value::as_px`.
    pub(crate) fn px(&self, name: &str) -> f32 {
        self.get(name).as_px()
    }
    /// A size; none if it is not set.
    pub fn len(&self, name: &str) -> Option<f32> {
        self.get(name).as_len()
    }
    /// A color as `0xRRGGBBAA`.
    pub fn color(&self, name: &str) -> u32 {
        crate::theme::resolve_color(self.get(name).as_color())
    }
    /// A property as text.
    pub fn text(&self, name: &str) -> String {
        self.get(name).to_string()
    }
}

#[cfg(test)]
mod cell_tests {
    use super::*;

    /// Only a property that is bound, changed or watched gets a cell, and a default read inside a
    /// binding is still followed.
    #[test]
    fn cells_appear_on_demand() {
        let n = Node::new(weft_schema::element("Rectangle").unwrap(), "Rectangle");
        let cells = |n: &NodeRc| n.props.borrow().len();
        assert_eq!(n.get("opacity"), Value::Real(1.0));
        assert_eq!(n.peek("visible"), Some(Value::Bool(true)));
        assert_eq!((n.get("nothing"), n.peek("nothing")), (Value::Void, None));
        n.set("opacity", 1.0);
        n.set_internal("hovered", Value::Bool(false));
        assert_eq!(cells(&n), 0, "reading and setting the default make nothing");

        let half = Prop::new(Value::Void);
        let src = n.clone();
        half.bind(move || Value::Real(src.get("opacity").as_real() / 2.0));
        assert_eq!(half.get(), Value::Real(0.5));
        assert_eq!(cells(&n), 1, "watched by the binding");
        n.set("opacity", 0.5);
        assert_eq!(half.get(), Value::Real(0.25));
        n.set("opacity", 1.0);
        assert_eq!(half.get(), Value::Real(0.5), "back to the default is a change too");

        n.add_prop("mine", Value::Int(3));
        n.add_prop("mine", Value::Int(4));
        n.add_prop("opacity", Value::Int(4));
        assert_eq!((n.get("mine"), n.get("opacity")), (Value::Int(3), Value::Real(1.0)));
        let names = n.prop_names();
        assert_eq!(names.iter().filter(|x| *x == "mine" || *x == "opacity").count(), 2);
    }
}
