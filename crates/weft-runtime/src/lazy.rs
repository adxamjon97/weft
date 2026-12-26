//! Rows of a virtualized `ListView` (`rowHeight > 0`), created when they first come into view.
//!
//! A row is kept once created, so what the user typed or toggled in it survives scrolling away and
//! back; the cost grows with the rows visited, not with the length of the model.

use crate::node::{NodeList, NodeRc};
use crate::ops;
use crate::reactive::{Prop, untracked};
use crate::value::Value;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::{Rc, Weak};

/// Shared by a ListView and the `for` that fills it.
pub struct LazyRows {
    /// The rows wanted, `[first, last)`. Set by layout; the `for` depends on it.
    window: Prop<(usize, usize)>,
    /// Length of the model.
    total: Cell<usize>,
}

impl LazyRows {
    pub fn total(&self) -> usize {
        self.total.get()
    }
    pub fn set_window(&self, first: usize, last: usize) {
        self.window.set((first, last));
    }
}

/// One row: its item, its index, and the holder of its nodes.
type Row = (Prop<Value>, Prop<Value>, NodeRc);

/// Fill `slot`, the only child of the ListView `list`, with a row for every item of `model`. `make`
/// builds one row from its item and index. Which loops may use this: `Program::lazy_rows`.
pub fn bind_rows(
    list: &NodeRc,
    slot: &Prop<NodeList>,
    model: impl Fn() -> Value + 'static,
    make: impl Fn(Prop<Value>, Prop<Value>) -> NodeRc + 'static,
) {
    let lazy = Rc::new(LazyRows { window: Prop::new((0, 0)), total: Cell::new(0) });
    *list.lazy.borrow_mut() = Some(lazy.clone());
    // Kept apart from the slot, so scrolling does not evaluate the model again.
    let items: Prop<Items> = Prop::new(Items::default());
    items.bind(move || Items(Rc::new(ops::items(&model()))));
    let rows: RefCell<BTreeMap<usize, Row>> = RefCell::default();
    let updated_for: RefCell<Items> = RefCell::default();
    let list: Weak<_> = Rc::downgrade(list);
    slot.bind(move || {
        let items = items.get();
        let total = items.0.len();
        lazy.total.set(total);
        // `rowHeight: 0` turns virtualization off: every row is wanted.
        let virt = list.upgrade().is_some_and(|l| l.get("rowHeight").as_real() > 0.0);
        let (first, last) = if virt { lazy.window.get() } else { (0, total) };
        let (first, last) = (first.min(total), last.min(total));
        untracked(|| {
            if *updated_for.borrow() != items {
                let mut rows = rows.borrow_mut();
                rows.split_off(&total);
                for (i, (item, _, _)) in rows.iter() {
                    item.set(items.0[*i].clone());
                }
                *updated_for.borrow_mut() = items.clone();
            }
            for i in first..last {
                if !rows.borrow().contains_key(&i) {
                    if crate::node::crowded() {
                        break;
                    }
                    let (item, index) = (Prop::new(items.0[i].clone()), Prop::new(Value::Int(i as i64)));
                    let body = make(item.clone(), index.clone());
                    rows.borrow_mut().insert(i, (item, index, body));
                }
            }
        });
        let rows = rows.borrow();
        NodeList(Rc::new(rows.range(first..last).flat_map(|(_, (_, _, body))| body.body(&list)).collect()))
    });
}

/// The model's items, compared by identity: a new evaluation is a change.
#[derive(Clone, Default)]
struct Items(Rc<Vec<Value>>);

impl PartialEq for Items {
    fn eq(&self, other: &Items) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
