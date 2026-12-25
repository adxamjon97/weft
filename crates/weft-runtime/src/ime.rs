//! Text that an input method (Chinese, Japanese, Korean…) is still composing. It is shown at the
//! caret, underlined, and is not in the element's `text` until it is accepted.

use crate::node::{Node, NodeRc};
use std::cell::RefCell;
use std::rc::{Rc, Weak};

#[derive(Clone)]
pub(crate) struct Composing {
    node: Weak<Node>,
    pub text: String,
    /// Where in the element's text it goes, in bytes.
    pub at: usize,
    /// The caret within `text`, in bytes.
    pub caret: usize,
}

impl Composing {
    /// Put it into the text of the element.
    pub fn insert(&mut self, text: &mut String) {
        // The program may have changed the text meanwhile.
        if !text.is_char_boundary(self.at) {
            self.at = text.len();
        }
        text.insert_str(self.at, &self.text);
    }
}

thread_local! {
    /// There is one keyboard, so at most one.
    static NOW: RefCell<Option<Composing>> = const { RefCell::new(None) };
}

/// Show `text` at byte `at` of `n`; empty: nothing is composed any more.
pub(crate) fn set(n: &NodeRc, at: usize, text: &str, caret: Option<usize>) {
    let caret = caret.filter(|&c| text.is_char_boundary(c)).unwrap_or(text.len());
    let now = Composing { node: Rc::downgrade(n), text: text.to_string(), at, caret };
    NOW.set((!text.is_empty()).then_some(now));
}

pub(crate) fn clear() {
    NOW.set(None);
}

/// What is being composed in `n`.
pub(crate) fn of(n: &NodeRc) -> Option<Composing> {
    NOW.with_borrow(|now| now.clone().filter(|c| std::ptr::eq(c.node.as_ptr(), Rc::as_ptr(n))))
}
