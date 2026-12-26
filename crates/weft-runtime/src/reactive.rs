//! Fine-grained reactive properties (signals with automatic dependency tracking).
//!
//! A `Prop<T>` holds a value or a binding (a closure). Reading a prop inside a binding records a
//! dependency; changing a prop marks its dependents dirty, and they recompute lazily on next read.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashSet;
use std::rc::{Rc, Weak};

trait Notify {
    fn mark_dirty(&self);
}

thread_local! {
    static TRACKER: RefCell<Option<Weak<dyn Notify>>> = const { RefCell::new(None) };
    static PENDING: RefCell<Vec<Rc<dyn Fn()>>> = const { RefCell::new(Vec::new()) };
    static ON_CHANGE: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
}

/// Called whenever any property changes (the window uses it to schedule a redraw).
pub fn set_change_hook(f: Option<Rc<dyn Fn()>>) {
    ON_CHANGE.with(|h| *h.borrow_mut() = f);
}

/// Something outside the properties changed the picture.
pub(crate) fn changed() {
    if let Some(f) = ON_CHANGE.with(|h| h.borrow().clone()) {
        f();
    }
}

/// Run change listeners (`on...Changed` handlers) that were triggered since the last flush.
pub fn flush() {
    for _ in 0..64 {
        let batch: Vec<Rc<dyn Fn()>> = PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()));
        if batch.is_empty() {
            return;
        }
        // Once each: two handlers that change the same property would double the batch every time.
        let mut done = HashSet::new();
        for f in batch.iter().filter(|f| batch.len() == 1 || done.insert(Rc::as_ptr(f).cast::<()>())) {
            f();
        }
    }
}

/// Evaluate `f` without recording dependencies (used by event handlers).
pub fn untracked<R>(f: impl FnOnce() -> R) -> R {
    let prev = TRACKER.with(|t| t.borrow_mut().take());
    let r = f();
    TRACKER.with(|t| *t.borrow_mut() = prev);
    r
}

struct Binding<T> {
    eval: Box<dyn Fn() -> T>,
    /// What the binding gave when the user put a value over it that is to be kept (`set_by_user`).
    covered: RefCell<Option<T>>,
}
type Forward<T> = Rc<dyn Fn(T)>;

/// Told when a cell that belongs to it may have changed, with the number given to `Prop::owned_by`.
pub(crate) trait Owner {
    fn cell_changed(&self, what: u8);
}

struct Inner<T> {
    owner: OnceCell<(Weak<dyn Owner>, u8)>,
    value: RefCell<T>,
    binding: RefCell<Option<Rc<Binding<T>>>>,
    dirty: Cell<bool>,
    evaluating: Cell<bool>,
    dependents: RefCell<Vec<Weak<dyn Notify>>>,
    listeners: RefCell<Vec<Rc<dyn Fn()>>>,
    forward: RefCell<Option<Forward<T>>>,
}

impl<T: 'static> Notify for Inner<T> {
    fn mark_dirty(&self) {
        if self.dirty.get() && self.listeners.borrow().is_empty() {
            return;
        }
        self.dirty.set(true);
        self.notify_dependents();
    }
}

impl<T: 'static> Inner<T> {
    fn notify_dependents(&self) {
        if let Some((owner, what)) = self.owner.get()
            && let Some(owner) = owner.upgrade()
        {
            owner.cell_changed(*what);
        }
        let deps: Vec<Weak<dyn Notify>> = std::mem::take(&mut *self.dependents.borrow_mut());
        for d in deps {
            if let Some(d) = d.upgrade() {
                d.mark_dirty();
            }
        }
        let ls = self.listeners.borrow();
        if !ls.is_empty() {
            PENDING.with(|p| p.borrow_mut().extend(ls.iter().cloned()));
        }
        if let Some(h) = ON_CHANGE.with(|h| h.borrow().clone()) {
            h();
        }
    }
}

/// True inside a binding: what is read now must be a cell that can report changes.
pub(crate) fn tracking() -> bool {
    TRACKER.with(|t| t.borrow().is_some())
}

/// A reactive property.
pub struct Prop<T>(Rc<Inner<T>>);

impl<T> Clone for Prop<T> {
    fn clone(&self) -> Self {
        Prop(self.0.clone())
    }
}

impl<T: Clone + PartialEq + 'static> Prop<T> {
    pub fn new(value: T) -> Self {
        Prop(Rc::new(Inner {
            owner: OnceCell::new(),
            value: RefCell::new(value),
            binding: RefCell::new(None),
            dirty: Cell::new(false),
            evaluating: Cell::new(false),
            dependents: RefCell::new(Vec::new()),
            listeners: RefCell::new(Vec::new()),
            forward: RefCell::new(None),
        }))
    }

    pub(crate) fn is_owned(&self) -> bool {
        self.0.owner.get().is_some()
    }

    /// Report every change to `owner`. A cell that is already out of date does not report again
    /// until it is read.
    pub(crate) fn owned_by(&self, owner: Weak<dyn Owner>, what: u8) {
        let _ = self.0.owner.set((owner, what));
    }

    pub fn ptr_eq(&self, other: &Prop<T>) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }

    fn track(&self) {
        TRACKER.with(|t| {
            if let Some(cur) = t.borrow().as_ref() {
                let mut deps = self.0.dependents.borrow_mut();
                if !deps.iter().any(|d| Weak::ptr_eq(d, cur)) {
                    deps.push(cur.clone());
                }
            }
        });
    }

    fn refresh(&self) {
        if !self.0.dirty.get() || self.0.evaluating.get() {
            return;
        }
        let Some(b) = self.0.binding.borrow().clone() else {
            self.0.dirty.set(false);
            return;
        };
        self.0.evaluating.set(true);
        let me: Rc<dyn Notify> = self.0.clone();
        let prev = TRACKER.with(|t| t.borrow_mut().replace(Rc::downgrade(&me)));
        let v = (b.eval)();
        TRACKER.with(|t| *t.borrow_mut() = prev);
        self.0.evaluating.set(false);
        self.0.dirty.set(false);
        let mut covered = b.covered.borrow_mut();
        if covered.as_ref() != Some(&v) {
            *covered = None;
            *self.0.value.borrow_mut() = v;
        }
    }

    /// Current value; inside a binding this records a dependency.
    pub fn get(&self) -> T {
        self.refresh();
        self.track();
        self.0.value.borrow().clone()
    }

    /// Current value without recording a dependency.
    pub fn get_untracked(&self) -> T {
        self.refresh();
        self.0.value.borrow().clone()
    }

    /// Replace the value. Like QML, this removes a binding (unless the prop is a `<=>` link).
    pub fn set(&self, v: T) {
        if let Some(f) = self.0.forward.borrow().clone() {
            f(v);
            return;
        }
        self.0.binding.borrow_mut().take();
        self.0.dirty.set(false);
        if *self.0.value.borrow() == v {
            return;
        }
        *self.0.value.borrow_mut() = v;
        self.0.notify_dependents();
    }

    /// Change the value in place: like `set`, without a copy.
    pub fn update(&self, f: impl FnOnce(&mut T)) {
        if let Some(forward) = self.0.forward.borrow().clone() {
            let mut v = self.get_untracked();
            f(&mut v);
            forward(v);
            return;
        }
        self.refresh();
        self.0.binding.borrow_mut().take();
        f(&mut self.0.value.borrow_mut());
        self.0.notify_dependents();
    }

    /// Set from inside the runtime without breaking a binding or a link (layout results, hover...).
    pub fn set_internal(&self, v: T) {
        if *self.0.value.borrow() == v {
            return;
        }
        *self.0.value.borrow_mut() = v;
        self.0.notify_dependents();
    }

    /// Set by the user through a control: ticked, typed, chosen. A binding stays, and wins again
    /// when what it depends on changes; with `keep`, only if it then gives something new.
    pub fn set_by_user(&self, v: T, keep: bool) {
        if let Some(f) = self.0.forward.borrow().clone() {
            f(v);
            return;
        }
        self.refresh();
        if keep && let Some(b) = &*self.0.binding.borrow() {
            b.covered.borrow_mut().get_or_insert_with(|| self.0.value.borrow().clone());
        }
        self.set_internal(v);
    }

    pub fn bind(&self, f: impl Fn() -> T + 'static) {
        *self.0.binding.borrow_mut() = Some(Rc::new(Binding { eval: Box::new(f), covered: RefCell::new(None) }));
        self.0.dirty.set(true);
        self.0.notify_dependents();
    }

    pub fn has_binding(&self) -> bool {
        self.0.binding.borrow().is_some()
    }

    /// Two-way link: this prop follows `target`, and writes to this prop go to `target`.
    pub fn link(&self, target: &Prop<T>) {
        let t = target.clone();
        self.bind(move || t.get());
        let t = target.clone();
        *self.0.forward.borrow_mut() = Some(Rc::new(move |v| t.set(v)));
    }

    /// Call `f` (after `flush`) whenever the value may have changed.
    pub fn on_change(&self, f: impl Fn() + 'static) {
        let last: Rc<RefCell<Option<T>>> = Rc::new(RefCell::new(Some(self.get_untracked())));
        let me = Rc::downgrade(&self.0);
        self.0.listeners.borrow_mut().push(Rc::new(move || {
            let Some(me) = me.upgrade().map(Prop) else { return };
            let now = me.get_untracked();
            let changed = last.borrow().as_ref() != Some(&now);
            if changed {
                *last.borrow_mut() = Some(now);
                untracked(&f);
            }
        }));
    }
}
