//! While a selection is dragged past the edge of a text field, an editor or a list, it scrolls by
//! itself: the further the mouse, the faster.

use std::time::Duration;

use crate::layout::{scrolls, text_key};
use crate::node::{NodeRc, Rect};
use crate::value::Value;
use crate::{code, paint, text};

/// The time between two steps.
pub(crate) const STEP: Duration = Duration::from_millis(12);
/// After a delay there is no jump.
const LONGEST: Duration = Duration::from_millis(100);
/// At the edge of the window the last points count as past it: the mouse may have nowhere to go.
const EDGE: f32 = 8.0;

/// What can scroll: the box that shows the content, how far it has scrolled and how far it can.
pub(crate) struct Content {
    pub view: Rect,
    pub at: (f32, f32),
    pub max: (f32, f32),
}

fn content(n: &NodeRc) -> Option<Content> {
    let r = n.geom.get();
    Some(match n.kind() {
        "TextInput" => {
            let w = (r.w - 20.0).max(0.0);
            let mut st = n.state.borrow_mut();
            let wide = text::measure(text::layout(&mut st.text_cache, text_key(n, None))).0;
            Content { view: Rect { x: r.x + 10.0, w, ..r }, at: (st.text_left, 0.0), max: ((wide - w).max(0.0), 0.0) }
        }
        "TextArea" => {
            let max = paint::area_room(n);
            Content { view: r, at: (0.0, n.state.borrow().text_top.min(max)), max: (0.0, max) }
        }
        "CodeEditor" => code::content(n),
        _ if scrolls(n) => Content { view: r, at: (0.0, n.px("scrollY")), max: (0.0, n.state.borrow().scroll_max) },
        _ => return None,
    })
}

/// The mouse is past the edge of `scroller`, which has more to show there.
pub(crate) struct Pull {
    scroller: NodeRc,
    by: (f32, f32),
}

/// How far `p` is outside of lo..hi, both within a window of this size.
fn past(p: f32, lo: f32, hi: f32, size: f32) -> f32 {
    let lo = lo.max(EDGE);
    let hi = (hi.min(size - EDGE) - 1.0).max(lo);
    p - p.clamp(lo, hi)
}

/// What the mouse at (x, y) pulls while text of `n` is being selected: its own content first, then
/// what is around it, as long as a part of `n` is hidden there.
pub(crate) fn pull(n: &NodeRc, (w, h): (f32, f32), (x, y): (f32, f32)) -> Option<Pull> {
    let own = n.geom.get();
    let mut next = Some(n.clone());
    while let Some(s) = next {
        if let Some(Content { view, at, max }) = content(&s) {
            let more = |by: f32, at: f32, max: f32| if by < 0.0 && at > 0.0 || by > 0.0 && at < max { by } else { 0.0 };
            let across = more(past(x, view.x, view.x + view.w, w), at.0, max.0);
            let mut down = more(past(y, view.y, view.y + view.h, h), at.1, max.1);
            let hidden = if down < 0.0 { view.y - own.y } else { own.y + own.h - view.y - view.h };
            if !std::rc::Rc::ptr_eq(&s, n) && hidden < 0.5 {
                down = 0.0;
            }
            if (across, down) != (0.0, 0.0) {
                return Some(Pull { scroller: s, by: (across, down) });
            }
        }
        next = s.parent();
    }
    None
}

impl Pull {
    /// The nearest point where the text can be seen: the selection goes up to it.
    pub fn reach(&self, (x, y): (f32, f32)) -> (f32, f32) {
        (x - self.by.0, y - self.by.1)
    }

    /// Scroll as far as it goes in this time. False if that is less than a point.
    pub fn scroll(&self, time: Duration) -> bool {
        let time = time.min(LONGEST).as_secs_f32();
        let step = |by: f32| if by == 0.0 { 0.0 } else { (by.signum() * (60.0 + 8.0 * by.abs()) * time).trunc() };
        let (dx, dy) = (step(self.by.0), step(self.by.1));
        let Some(Content { at, max, .. }) = content(&self.scroller).filter(|_| (dx, dy) != (0.0, 0.0)) else {
            return false;
        };
        let n = &self.scroller;
        // The place across may be out of reach already: the lines of an editor differ in length.
        let x = if dx == 0.0 { at.0 } else { (at.0 + dx).clamp(0.0, max.0) };
        let y = (at.1 + dy).clamp(0.0, max.1.max(at.1));
        match n.kind() {
            "TextInput" => n.state.borrow_mut().text_left = x,
            "TextArea" => n.state.borrow_mut().text_top = y,
            "CodeEditor" => code::scroll_to(n, x, y),
            _ => n.set_internal("scrollY", Value::Real(y as f64)),
        }
        true
    }
}
