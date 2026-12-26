//! `tooltip`: a short explanation beside the pointer, once it has rested on an element.

use crate::clock::Instant;
use std::rc::{Rc, Weak};
use std::time::Duration;

use crate::layout::{laid_children, scrolls};
use crate::node::{Node, NodeRc, Rect, now};
use crate::paint::{Painter, intersect};
use crate::text::{self, TextKey};

/// How long the pointer rests before the tooltip appears.
const REST: Duration = Duration::from_millis(500);
/// Longer text goes onto the next line.
const WIDEST: f32 = 320.0;
const PAD: (f32, f32) = (9.0, 6.0);
const FONT: f32 = 12.0;

/// The tooltip of a window: whose it is and where; kept by the root element, which paints it.
#[derive(Clone)]
pub struct Tip {
    owner: Weak<Node>,
    at: (f32, f32),
    since: Instant,
    shown: bool,
}

/// The innermost element with a `tooltip` at a point.
fn owner_at(n: &NodeRc, x: f32, y: f32, clip: Rect) -> Option<NodeRc> {
    if !clip.contains(x, y) || !n.ink.get().contains(x, y) || !n.get("visible").as_bool() {
        return None;
    }
    let r = n.geom.get();
    let clip = if scrolls(n) { intersect(clip, r) } else { clip };
    // What is drawn later lies on top.
    let inner = laid_children(n).iter().rev().find_map(|c| owner_at(c, x, y, clip));
    inner.or_else(|| (r.contains(x, y) && !n.text("tooltip").is_empty()).then(|| n.clone()))
}

/// The pointer is at a point of `top` (the root or the open dialog); None: nothing to explain there.
/// True if the picture changes.
pub(crate) fn point(root: &NodeRc, top: Option<&NodeRc>, x: f32, y: f32) -> bool {
    let all = Rect { x: f32::MIN / 4.0, y: f32::MIN / 4.0, w: f32::MAX / 2.0, h: f32::MAX / 2.0 };
    let owner = top.and_then(|t| owner_at(t, x, y, all));
    let old = root.state.borrow().tip.clone();
    let was = old.as_ref().is_some_and(|t| t.shown);
    let same = matches!((&owner, &old), (Some(n), Some(t)) if std::ptr::eq(t.owner.as_ptr(), Rc::as_ptr(n)));
    if same && was {
        return false; // stays where it appeared
    }
    // From one tooltip straight to another there is no wait.
    let shown = was && owner.is_some();
    root.state.borrow_mut().tip = owner.map(|n| Tip { owner: Rc::downgrade(&n), at: (x, y), since: now(), shown });
    was
}

/// Hide it: something was pressed, typed or scrolled. True if the picture changes.
pub(crate) fn hide(root: &NodeRc) -> bool {
    root.state.borrow_mut().tip.take().is_some_and(|t| t.shown)
}

/// Show the tooltip whose time has come (true if one appeared), and when to look again.
pub(crate) fn pump(root: &NodeRc) -> (bool, Option<Instant>) {
    let mut st = root.state.borrow_mut();
    match st.tip.as_mut() {
        Some(t) if !t.shown && now() >= t.since + REST => {
            t.shown = true;
            (true, None)
        }
        Some(t) if !t.shown => (false, Some(t.since + REST)),
        _ => (false, None),
    }
}

/// Draw it over everything else.
pub(crate) fn paint(p: &mut Painter, root: &NodeRc) {
    let Some(tip) = root.state.borrow().tip.clone().filter(|t| t.shown) else { return };
    let Some(words) = tip.owner.upgrade().map(|n| n.text("tooltip")).filter(|t| !t.is_empty()) else { return };
    let view = root.geom.get();
    let widest = WIDEST.min(view.w - 2.0 * PAD.0 - 8.0).max(40.0);
    let key = |scale: f32| TextKey {
        text: words.clone(),
        size: FONT * scale,
        width: Some(widest * scale),
        wrap: true,
        ..TextKey::default()
    };
    let (w, h) = text::measure(text::layout(&mut None, key(1.0)));
    let (w, h) = (w + 2.0 * PAD.0, h + 2.0 * PAD.1);
    // Under the pointer; above it when there is no room below.
    let (x, y) = (tip.at.0 + 10.0, tip.at.1 + 20.0);
    let y = if y + h > view.h - 4.0 { tip.at.1 - h - 8.0 } else { y };
    let r = Rect { x: x.min(view.w - w - 4.0).max(4.0).round(), y: y.max(4.0).round(), w, h };
    let t = crate::theme::current();
    let radius = t.radius.min(6.0);
    p.fill_rect(Rect { x: r.x + 1.0, y: r.y + 2.0, ..r }, radius, 0x00000022, 1.0);
    p.fill_rect(r, radius, t.surface, 1.0);
    p.stroke_rect(r, radius, t.border, 1.0, 1.0);
    let mut cache = None;
    let shaped = text::layout(&mut cache, key(p.scale));
    p.buffer(&mut shaped.buffer, r.x + PAD.0, r.y + PAD.1, t.text, 1.0);
}
