//! Shadows of boxes: around the box, or on its inner side.
//!
//! The blurred box is a 9-patch: only its corners differ from one place to another, so a small one is
//! blurred once, kept, and stretched. `blur` means what it does in CSS: a bell curve of half its width.

use crate::damage::Area;
use crate::node::{NodeRc, Rect};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use tiny_skia::{Color, FillRule, Mask, Paint, Pixmap, Transform};

/// Color, blur and offset of the two shadows.
pub(crate) const PROPS: [[&str; 4]; 2] = [
    ["shadow.color", "shadow.blur", "shadow.x", "shadow.y"],
    ["shadow2.color", "shadow2.blur", "shadow2.x", "shadow2.y"],
];
/// More would only cost time: the shadow is hardly there.
pub(crate) const MAX_BLUR: f32 = 200.0;
/// From this width on, three box blurs look the same and take the same time at any width.
const WIDE: f32 = 8.0;
/// Kept corners: 2 MB at most.
const KEEP: usize = 2 << 20;
/// Pixels of a corner: round ones of many screens would take gigabytes, and have no shadow.
const MOST: i64 = 1 << 24;

#[derive(Clone, Copy)]
pub(crate) struct Look {
    pub color: u32,
    pub blur: f32,
    pub x: f32,
    pub y: f32,
    pub inset: bool,
}

/// A box in pixels of the pixmap: x, y, width, height.
pub(crate) struct Shape {
    pub at: [f32; 4],
    /// Top left, top right, bottom right, bottom left.
    pub radii: [f32; 4],
    pub look: Look,
}

/// How far from the box a shadow is still seen.
pub(crate) fn reach(blur: f32) -> f32 {
    1.5 * blur.clamp(0.0, MAX_BLUR)
}

/// The shadows of a Rectangle, the lower one first.
pub(crate) fn of(n: &NodeRc) -> Vec<Look> {
    let look = |[color, blur, x, y]: [&'static str; 4]| {
        if !n.touched(color) {
            return None;
        }
        let real = |name| n.anim_value(name).as_px();
        let color = n.anim_value(color).as_color();
        let inset = n.get("shadow.inset").as_bool();
        (color & 0xff != 0).then(|| Look { color, blur: real(blur), x: real(x), y: real(y), inset })
    };
    PROPS.into_iter().rev().filter_map(look).collect()
}

/// Coverage of a blurred box and of the space around it that the blur reaches.
struct Tile {
    w: i32,
    h: i32,
    alpha: Vec<u8>,
}

/// Width and height of the box, its radii, and the blur.
type Key = (i32, i32, [u32; 4], u32);

#[derive(Default)]
struct Tiles {
    map: HashMap<Key, Rc<Tile>>,
    bytes: usize,
}

thread_local! {
    static TILES: RefCell<Tiles> = RefCell::default();
}

/// Draw the shadow within `limit` and `mask`.
pub(crate) fn draw(pm: &mut Pixmap, shape: &Shape, opacity: f32, limit: Area, mask: Option<&Mask>) {
    let Shape { at: [x, y, w, h], radii, look } = *shape;
    let alpha = ((look.color & 0xff) as f32 * opacity).round().clamp(0.0, 255.0) as u32;
    let (bw, bh) = (w.round().max(1.0) as i32, h.round().max(1.0) as i32);
    let sigma = look.blur / 2.0;
    let far = (3.0 * sigma).ceil() as i32;
    let radius = radii.into_iter().fold(0.0, f32::max);
    // The blurred box with all that the blur reaches; from `edge` on, a row or a column is like the next.
    let (left, top) = ((x + look.x).round() as i32 - far, (y + look.y).round() as i32 - far);
    let (all_w, all_h, edge) = (bw + 2 * far, bh + 2 * far, 2 * far + radius.ceil() as i32 + 1);
    let less = |all: i32| all.min(2 * edge + 1) - 2 * far;
    let Some(tile) = tile(less(all_w), less(all_h), radii, sigma, far) else { return };
    let map = |v: i32, all: i32, tile: i32| {
        if all == tile || v < edge {
            v
        } else if v >= all - edge {
            tile - (all - v)
        } else {
            edge
        }
    };

    let around = if look.inset {
        Area { x0: x.floor() as i32, y0: y.floor() as i32, x1: (x + w).ceil() as i32, y1: (y + h).ceil() as i32 }
    } else {
        Area { x0: left, y0: top, x1: left + all_w, y1: top + all_h }
    };
    let whole = Area { x0: 0, y0: 0, x1: pm.width() as i32, y1: pm.height() as i32 };
    let vis = around.intersect(limit).intersect(whole);
    if vis.is_empty() || alpha == 0 {
        return;
    }
    // Between these columns the shadow and the box are the same all along a row.
    let same0 = (left + edge).max((x + radius).ceil() as i32 + 1);
    let same1 = (left + all_w - edge).min((x + w - radius).floor() as i32 - 1);
    let stride = pm.width() as usize;
    let pixels = pm.pixels_mut();
    for py in vis.y0..vis.y1 {
        let v = py - top;
        let row = (0..all_h).contains(&v).then(|| {
            let from = (map(v, all_h, tile.h) * tile.w) as usize;
            &tile.alpha[from..from + tile.w as usize]
        });
        let shade = |px: i32| -> u32 {
            let u = px - left;
            let dark = match row {
                Some(row) if (0..all_w).contains(&u) => row[map(u, all_w, tile.w) as usize] as u32,
                _ => 0,
            };
            let inside = cover(px as f32 + 0.5, py as f32 + 0.5, shape);
            let part = if look.inset {
                ((255 - dark) as f32 * inside + 0.5) as u32
            } else if inside < 0.999 {
                dark
            } else {
                0
            };
            (part * alpha + 127) / 255
        };
        let line = py as usize * stride;
        let mut px = vis.x0;
        while px < vis.x1 {
            let end = if px >= same0 && px < same1 { same1.min(vis.x1) } else { px + 1 };
            let a = shade(px);
            if a != 0 {
                let run = line + px as usize..line + end as usize;
                for (i, pixel) in pixels[run.clone()].iter_mut().enumerate() {
                    let a = mask.map_or(a, |m| (a * m.data()[run.start + i] as u32 + 127) / 255);
                    if a != 0 {
                        crate::paint::blend(pixel, look.color, a);
                    }
                }
            }
            px = end;
        }
    }
}

/// How much of the pixel around (x, y) is inside the box; the shader of the GPU does the same.
fn cover(x: f32, y: f32, shape: &Shape) -> f32 {
    let Shape { at: [bx, by, w, h], radii: [tl, tr, br, bl], .. } = *shape;
    let part = |p: f32, from: f32, len: f32| ((p + 0.5).min(from + len) - (p - 0.5).max(from)).clamp(0.0, 1.0);
    let flat = part(x, bx, w) * part(y, by, h);
    let (dx, dy) = (x - bx - w / 2.0, y - by - h / 2.0);
    let radius = match (dx > 0.0, dy > 0.0) {
        (false, false) => tl,
        (true, false) => tr,
        (true, true) => br,
        (false, true) => bl,
    };
    let (qx, qy) = (dx.abs() - w / 2.0 + radius, dy.abs() - h / 2.0 + radius);
    if qx > 0.0 && qy > 0.0 { flat.min((radius + 0.5 - qx.hypot(qy)).clamp(0.0, 1.0)) } else { flat }
}

/// A box of `w` by `h` with `far` empty pixels around it, blurred.
fn tile(w: i32, h: i32, radii: [f32; 4], sigma: f32, far: i32) -> Option<Rc<Tile>> {
    let key = (w, h, radii.map(f32::to_bits), sigma.to_bits());
    if let Some(t) = TILES.with_borrow(|t| t.map.get(&key).cloned()) {
        return Some(t);
    }
    let (tw, th) = (w + 2 * far, h + 2 * far);
    if tw as i64 * th as i64 > MOST {
        return None;
    }
    let mut pm = Pixmap::new(tw as u32, th as u32)?;
    let mut paint = Paint { anti_alias: true, ..Paint::default() };
    paint.set_color(Color::WHITE);
    let path = crate::paint::rounded4(Rect { x: far as f32, y: far as f32, w: w as f32, h: h as f32 }, radii)?;
    pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    let mut alpha: Vec<f32> = pm.pixels().iter().map(|p| p.alpha() as f32).collect();
    if far > 0 {
        let blurred = |src: &[f32], len: i32| {
            let len = len as usize;
            // Turned around, so that the second time goes along the other side and turns it back.
            let (mut out, rows) = (vec![0.0; src.len()], src.len() / len);
            let mut line = vec![0.0; len];
            for (y, row) in src.chunks_exact(len).enumerate() {
                line.copy_from_slice(row);
                blur(&mut line, sigma);
                for (x, v) in line.iter().enumerate() {
                    out[x * rows + y] = *v;
                }
            }
            out
        };
        alpha = blurred(&blurred(&alpha, tw), th);
    }
    let alpha: Vec<u8> = alpha.into_iter().map(|v| (v + 0.5) as u8).collect();
    let t = Rc::new(Tile { w: tw, h: th, alpha });
    TILES.with_borrow_mut(|tiles| {
        if tiles.bytes + t.alpha.len() > KEEP {
            *tiles = Tiles::default();
        }
        tiles.bytes += t.alpha.len();
        tiles.map.insert(key, t.clone());
    });
    Some(t)
}

/// Blur a line of values; there is nothing beyond its ends.
fn blur(line: &mut [f32], sigma: f32) {
    let src = line.to_vec();
    if sigma < WIDE {
        let far = (3.0 * sigma).ceil() as i32;
        let bell: Vec<f32> = (-far..=far).map(|i| (-(i * i) as f32 / (2.0 * sigma * sigma)).exp()).collect();
        let sum: f32 = bell.iter().sum();
        for (i, v) in line.iter_mut().enumerate() {
            let first = i as i32 - far;
            let near = bell
                .iter()
                .enumerate()
                .filter_map(|(k, b)| Some(b * src.get(usize::try_from(first + k as i32).ok()?)?));
            *v = near.sum::<f32>() / sum;
        }
        return;
    }
    // Three times the mean of 2 * half + 1 neighbours has the width `sigma`.
    let half = (((4.0 * sigma * sigma + 1.0).sqrt() - 1.0) / 2.0).round() as usize;
    let mut src = src;
    for _ in 0..3 {
        // In f64, so that what goes in comes out again.
        let mut sum: f64 = src.iter().take(half).map(|v| *v as f64).sum();
        for i in 0..src.len() {
            sum += src.get(i + half).map_or(0.0, |v| *v as f64);
            line[i] = (sum / (2 * half + 1) as f64) as f32;
            if i >= half {
                sum -= src[i - half] as f64;
            }
        }
        src.copy_from_slice(line);
    }
}
