//! Undo and redo of `CodeEditor`, `TextInput` and `TextArea`.

use std::rc::Rc;

/// One step. `P` is a place in the text.
pub(crate) struct Edit<P> {
    pub at: P,
    pub removed: String,
    pub inserted: String,
    /// Where the caret and the selection were.
    pub before: (P, Option<P>),
}

#[derive(Default)]
pub(crate) struct History<P> {
    pub undo: Vec<Edit<P>>,
    pub redo: Vec<Edit<P>>,
    /// The next typed letter joins the last step.
    pub join: bool,
}

impl<P: PartialEq + Copy> History<P> {
    /// `end`: where a text put at a place ends.
    pub fn push(&mut self, e: Edit<P>, end: fn(P, &str) -> P) {
        self.redo.clear();
        if self.join
            && e.removed.is_empty()
            && let Some(last) = self.undo.last_mut()
            && end(last.at, &last.inserted) == e.at
        {
            last.inserted.push_str(&e.inserted);
        } else {
            self.undo.push(e);
        }
    }
}

/// How many bytes the steps of one text field may take; the last step stays in any case.
const ROOM: usize = 256 * 1024;

/// The history of a TextInput or TextArea; places are bytes.
#[derive(Default)]
pub struct Field {
    /// The text after the last step. If the program has put another one, the steps do not fit it.
    text: Rc<str>,
    pub(crate) steps: History<usize>,
}

impl Field {
    /// Forgets the steps made in another text.
    fn check(&mut self, text: &str) {
        if *self.text != *text {
            self.steps = History::default();
        }
    }

    /// Makes a step in `text` and returns the new text.
    pub(crate) fn edit(&mut self, text: &str, e: Edit<usize>) -> Rc<str> {
        self.check(text);
        self.text = [&text[..e.at], &e.inserted, &text[e.at + e.removed.len()..]].concat().into();
        self.steps.push(e, |at, s| at + s.len());
        let mut size = 0;
        let fit = self.steps.undo.iter().rev().take_while(|e| {
            size += size_of::<Edit<usize>>() + e.removed.len() + e.inserted.len();
            size <= ROOM
        });
        let old = self.steps.undo.len() - fit.count().max(1);
        self.steps.undo.drain(..old);
        self.text.clone()
    }

    /// Takes the last step back, or makes it again: the new text, the caret and the selection.
    pub(crate) fn step(&mut self, text: &str, back: bool) -> Option<(Rc<str>, usize, Option<usize>)> {
        self.check(text);
        let History { undo, redo, .. } = &mut self.steps;
        let (from, to) = if back { (undo, redo) } else { (redo, undo) };
        let e = from.pop()?;
        let (old, new) = if back { (&e.inserted, &e.removed) } else { (&e.removed, &e.inserted) };
        self.text = [&text[..e.at], new, &text[e.at + old.len()..]].concat().into();
        let (caret, anchor) = if back { e.before } else { (e.at + new.len(), None) };
        to.push(e);
        Some((self.text.clone(), caret, anchor))
    }
}
