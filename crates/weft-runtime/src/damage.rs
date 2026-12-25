//! Repainting only what changed.
//!
//! A frame is painted twice: first every drawing call is only written down (a hash of what it draws
//! and the pixels it may touch), then the list is compared with the one of the previous frame and
//! the areas where they differ are painted for real. Nothing has to report that it changed: a caret,
//! a hover, a tween and a new model all show up as different calls.

use crate::node::{Node, NodeRc};
use crate::paint::{clear, paint_part};
use std::rc::{Rc, Weak};
use tiny_skia::Pixmap;

/// A rectangle of device pixels: `[x0, x1) × [y0, y1)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Area {
    pub fn is_empty(&self) -> bool {
        self.x0 >= self.x1 || self.y0 >= self.y1
    }
    pub fn intersect(self, o: Area) -> Area {
        Area { x0: self.x0.max(o.x0), y0: self.y0.max(o.y0), x1: self.x1.min(o.x1), y1: self.y1.min(o.y1) }
    }
    fn union(self, o: Area) -> Area {
        Area { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) }
    }
    fn size(&self) -> i64 {
        (self.x1 - self.x0) as i64 * (self.y1 - self.y0) as i64
    }
}

/// One drawing call.
#[derive(Clone, Copy, PartialEq)]
pub struct Op {
    pub hash: u64,
    pub area: Area,
}

/// The picture on screen and the calls that made it.
#[derive(Default)]
pub struct Frame {
    pm: Option<Pixmap>,
    scale: f32,
    ops: Vec<Op>,
    /// Another tree (hot reload) may draw other files under the same names, so it starts afresh.
    /// Held weakly, which also keeps the address from being reused.
    root: Weak<Node>,
}

/// More separate areas than this are painted as one.
const MAX_AREAS: usize = 4;

impl Frame {
    pub fn pixmap(&self) -> Option<&Pixmap> {
        self.pm.as_ref()
    }

    /// Bring the picture up to date with the laid-out tree; returns the areas that were repainted.
    pub fn update(&mut self, root: &NodeRc, width: u32, height: u32, scale: f32) -> Vec<Area> {
        let full = Area { x0: 0, y0: 0, x1: width as i32, y1: height as i32 };
        let same = self.pm.as_ref().is_some_and(|p| (p.width(), p.height()) == (width, height))
            && self.scale == scale
            && std::ptr::eq(self.root.as_ptr(), Rc::as_ptr(root));
        if !same {
            self.pm = Pixmap::new(width, height);
            self.scale = scale;
            self.root = Rc::downgrade(root);
        }
        let Some(pm) = self.pm.as_mut() else { return Vec::new() };
        // Both passes must see the same moment of every animation.
        crate::node::with_frame_clock(|| {
            let mut ops = Vec::with_capacity(self.ops.len());
            paint_part(root, None, full, scale, Some(&mut ops));
            let mut areas = if same { changes(&self.ops, &ops, full) } else { vec![full] };
            self.ops = ops;
            if areas.iter().map(Area::size).sum::<i64>() * 10 > full.size() * 7 {
                areas = vec![full];
            }
            for &a in &areas {
                if a == full {
                    clear(root, pm, full, scale);
                    paint_part(root, Some(pm), full, scale, None);
                    continue;
                }
                let Some(mut part) = Pixmap::new((a.x1 - a.x0) as u32, (a.y1 - a.y0) as u32) else { continue };
                clear(root, &mut part, a, scale);
                paint_part(root, Some(&mut part), a, scale, None);
                let (w, stride) = (part.width() as usize, width as usize);
                let dst = pm.pixels_mut();
                for (row, src) in part.pixels().chunks_exact(w).enumerate() {
                    let at = (a.y0 as usize + row) * stride + a.x0 as usize;
                    dst[at..at + w].copy_from_slice(src);
                }
            }
            areas
        })
    }
}

/// Where the two lists draw differently. A pixel outside these areas is covered by the same calls
/// in the same order in both.
fn changes(old: &[Op], new: &[Op], full: Area) -> Vec<Area> {
    let mut areas: Vec<Area> = Vec::new();
    let mut add = |a: Area| {
        let mut a = a.intersect(full);
        if a.is_empty() {
            return;
        }
        // Join areas that overlap or nearly touch: one bigger area is cheaper than two passes.
        while let Some(i) = areas.iter().position(|b| a.union(*b).size() <= (a.size() + b.size()) * 5 / 4) {
            a = a.union(areas.swap_remove(i));
        }
        areas.push(a);
        if areas.len() > MAX_AREAS {
            let all = areas.drain(..).reduce(Area::union);
            areas.extend(all);
        }
    };
    if old.len() == new.len() {
        for (o, n) in old.iter().zip(new).filter(|(o, n)| o != n) {
            add(o.area);
            add(n.area);
        }
    } else {
        // Calls were added or removed: everything between the common start and the common end.
        let start = old.iter().zip(new).take_while(|(o, n)| o == n).count();
        let end = old[start..].iter().rev().zip(new[start..].iter().rev()).take_while(|(o, n)| o == n).count();
        for op in old[start..old.len() - end].iter().chain(&new[start..new.len() - end]) {
            add(op.area);
        }
    }
    areas
}
