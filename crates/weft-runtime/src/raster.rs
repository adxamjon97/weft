//! The shapes and glyphs that fill most of a window, drawn straight into its pixels.
//!
//! A (rounded) box or its border on whole device pixels has the same antialiased corners wherever
//! it stands. They are drawn once with tiny-skia, kept, and stamped from then on; the rest are
//! straight runs. The arithmetic is tiny-skia's own, so the pixels are too, but for the corners of
//! borders: tiny-skia rounds those a little differently from place to place, and paints a thin
//! see-through border twice where its sides meet. A stamp is the same everywhere.

use crate::damage::Area;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use tiny_skia::{Color, FillRule, Paint, Pixmap, PremultipliedColorU8, Stroke, Transform};

/// Larger corners than this are left to tiny-skia.
const MAX_EDGE: i32 = 64;
/// Kept corners: 256 KB at most.
const KEEP: usize = 256 * 1024;

/// Coverage of a shape as small as its corners allow; the middle row and column stand for all the
/// rows and columns between the corners.
struct Tile {
    w: i32,
    h: i32,
    alpha: Vec<u8>,
}

#[derive(PartialEq, Eq, Hash)]
struct Key {
    w: i32,
    h: i32,
    radius: u32,
    border: u32,
}

#[derive(Default)]
struct Tiles {
    map: HashMap<Key, Rc<Tile>>,
    bytes: usize,
}

thread_local! {
    static TILES: RefCell<Tiles> = RefCell::default();
}

/// A box in device pixels. `border`: only its border, this wide (inside the box); 0 fills it.
#[derive(Clone, Copy)]
pub(crate) struct Shape {
    pub at: Area,
    pub radius: f32,
    pub border: f32,
}

/// Draw `shape` in `color` within `limit`. False if this shape is not for here.
pub(crate) fn shape(pm: &mut Pixmap, shape: Shape, color: Color, limit: Area) -> bool {
    let Shape { at, radius, border } = shape;
    let (w, h) = (at.x1 - at.x0, at.y1 - at.y0);
    let radius = radius.min(w as f32 / 2.0).min(h as f32 / 2.0).max(0.0);
    let edge = radius.ceil() as i32 + border.ceil() as i32 + 1;
    // Seen through, a large area is faster with tiny-skia's vector code.
    if edge > MAX_EDGE || color.alpha() < 1.0 && w as i64 * h as i64 > 4096 {
        return false;
    }
    if border > 0.0 && (w.min(h) as f32) < 2.0 * border + 1.0 {
        return false;
    }
    let whole = Area { x0: 0, y0: 0, x1: pm.width() as i32, y1: pm.height() as i32 };
    let vis = at.intersect(limit).intersect(whole);
    if vis.is_empty() {
        return true;
    }
    let c = color.premultiply();
    let px = [c.red(), c.green(), c.blue(), c.alpha()].map(|v| (v * 255.0 + 0.5) as u8);
    let stride = pm.width() as usize * 4;
    let row_of = |y: i32| y as usize * stride + vis.x0 as usize * 4..y as usize * stride + vis.x1 as usize * 4;
    let data = pm.data_mut();
    if radius == 0.0 && border == 0.0 {
        for y in vis.y0..vis.y1 {
            run(&mut data[row_of(y)], px, 255);
        }
        return true;
    }
    let Some(tile) = tile(w.min(2 * edge + 1), h.min(2 * edge + 1), radius, border) else { return false };
    // Where a coordinate of the shape is in the tile.
    let map = |v: i32, len: i32, tile: i32| {
        if len == tile || v < edge {
            v
        } else if v >= len - edge {
            tile - (len - v)
        } else {
            edge
        }
    };
    for y in vis.y0..vis.y1 {
        let from = (map(y - at.y0, h, tile.h) * tile.w) as usize;
        let alpha = &tile.alpha[from..from + tile.w as usize];
        let row = &mut data[row_of(y)];
        let mut x = vis.x0;
        while x < vis.x1 {
            let in_shape = x - at.x0;
            // The straight part is one run, the corners go pixel by pixel.
            let straight = w != tile.w && in_shape >= edge && in_shape < w - edge;
            let end = if straight { (at.x1 - edge).min(vis.x1) } else { x + 1 };
            let part = (x - vis.x0) as usize * 4..(end - vis.x0) as usize * 4;
            run(&mut row[part], px, alpha[map(in_shape, w, tile.w) as usize]);
            x = end;
        }
    }
    true
}

/// Put the premultiplied color `px` over the pixels of `dst`, all covered by `cover`.
fn run(dst: &mut [u8], px: [u8; 4], cover: u8) {
    let div = |v: u32| (v + 255) >> 8; // as tiny-skia does
    match (cover, px[3]) {
        (0, _) => {}
        (255, 255) => solid(dst, px),
        (c, 255) => {
            let c = c as u32;
            for d in dst.as_chunks_mut::<4>().0 {
                for (d, s) in d.iter_mut().zip(px) {
                    *d = div(*d as u32 * (255 - c) + s as u32 * c) as u8;
                }
            }
        }
        (c, _) => {
            let s = px.map(|s| if c == 255 { s as u32 } else { div(s as u32 * c as u32) });
            for d in dst.as_chunks_mut::<4>().0 {
                for (d, v) in d.iter_mut().zip(s) {
                    *d = (v + div(*d as u32 * (255 - s[3]))).min(255) as u8;
                }
            }
        }
    }
}

/// Fill with one pixel value. Copies ever longer pieces of itself: fast without vector code here.
pub(crate) fn solid(dst: &mut [u8], px: [u8; 4]) {
    let mut done = dst.len().min(32);
    for d in dst[..done].as_chunks_mut::<4>().0 {
        *d = px;
    }
    while done < dst.len() {
        let n = done.min(dst.len() - done);
        dst.copy_within(..n, done);
        done += n;
    }
}

fn tile(w: i32, h: i32, radius: f32, border: f32) -> Option<Rc<Tile>> {
    let key = Key { w, h, radius: radius.to_bits(), border: border.to_bits() };
    if let Some(t) = TILES.with_borrow(|t| t.map.get(&key).cloned()) {
        return Some(t);
    }
    let mut pm = Pixmap::new(w as u32, h as u32)?;
    let mut paint = Paint::default();
    paint.set_color(Color::WHITE);
    paint.anti_alias = true;
    let half = border / 2.0;
    let r = crate::node::Rect { x: half, y: half, w: w as f32 - border, h: h as f32 - border };
    let path = crate::paint::rounded(r, (radius - half).max(0.0))?;
    if border > 0.0 {
        let st = Stroke { width: border, ..Stroke::default() };
        pm.stroke_path(&path, &paint, &st, Transform::identity(), None);
    } else {
        pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
    let t = Rc::new(Tile { w, h, alpha: pm.data().iter().skip(3).step_by(4).copied().collect() });
    TILES.with_borrow_mut(|tiles| {
        if tiles.bytes + t.alpha.len() > KEEP {
            *tiles = Tiles::default();
        }
        tiles.bytes += t.alpha.len();
        tiles.map.insert(key, t.clone());
    });
    Some(t)
}

/// Draw the coverage `mask`, whose place in `pm` is `at`, in `color` (RGBA, its alpha is not used)
/// within `limit`.
pub(crate) fn glyph(pm: &mut Pixmap, mask: &[u8], at: Area, color: u32, opacity: f32, limit: Area) {
    put(pm, mask, at, limit, |d, c: &[u8; 1]| {
        let a = if opacity == 1.0 { c[0] as u32 } else { (c[0] as f32 * opacity) as u32 };
        if a != 0 {
            crate::paint::blend(d, color, a);
        }
    });
}

/// The same for a glyph with colors of its own: RGBA.
pub(crate) fn picture(pm: &mut Pixmap, rgba: &[u8], at: Area, opacity: f32, limit: Area) {
    put(pm, rgba, at, limit, |d, c: &[u8; 4]| {
        crate::paint::blend(d, u32::from_be_bytes(*c), (c[3] as f32 * opacity) as u32);
    });
}

/// Give `f` every pixel of `at` within `limit`, with its `N` bytes of `data`.
fn put<const N: usize>(
    pm: &mut Pixmap,
    data: &[u8],
    at: Area,
    limit: Area,
    f: impl Fn(&mut PremultipliedColorU8, &[u8; N]),
) {
    let whole = Area { x0: 0, y0: 0, x1: pm.width() as i32, y1: pm.height() as i32 };
    let vis = at.intersect(limit).intersect(whole);
    if vis.is_empty() {
        return;
    }
    let (data, _) = data.as_chunks::<N>();
    let (w, stride) = ((at.x1 - at.x0) as usize, pm.width() as usize);
    let (left, len) = ((vis.x0 - at.x0) as usize, (vis.x1 - vis.x0) as usize);
    let px = pm.pixels_mut();
    for y in vis.y0..vis.y1 {
        let from = (y - at.y0) as usize * w + left;
        let to = y as usize * stride + vis.x0 as usize;
        for (d, c) in px[to..to + len].iter_mut().zip(&data[from..from + len]) {
            f(d, c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::Rect;

    #[test]
    fn a_picture_keeps_its_colors_and_stays_inside() {
        let mut pm = Pixmap::new(4, 4).unwrap();
        pm.fill(Color::WHITE);
        // Red, half-transparent green; blue, nothing.
        let rgba = [255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 255, 9, 9, 9, 0];
        let at = Area { x0: 2, y0: 2, x1: 4, y1: 4 };
        picture(&mut pm, &rgba, at, 1.0, Area { x0: 0, y0: 0, x1: 4, y1: 3 });
        let px = |x, y| {
            let c = pm.pixel(x, y).unwrap();
            (c.red(), c.green(), c.blue())
        };
        assert_eq!((px(2, 2), px(3, 2)), ((255, 0, 0), (127, 255, 127)));
        assert_eq!((px(1, 2), px(2, 3)), ((255, 255, 255), (255, 255, 255)), "outside the glyph and the limit");
    }

    /// The same shape drawn by tiny-skia alone.
    fn reference(shape: Shape, color: Color) -> Pixmap {
        let mut pm = Pixmap::new(120, 90).unwrap();
        pm.fill(Color::from_rgba8(30, 60, 90, 255));
        let mut paint = Paint { anti_alias: true, ..Paint::default() };
        paint.set_color(color);
        let (a, half) = (shape.at, shape.border / 2.0);
        let r = Rect {
            x: a.x0 as f32 + half,
            y: a.y0 as f32 + half,
            w: (a.x1 - a.x0) as f32 - shape.border,
            h: (a.y1 - a.y0) as f32 - shape.border,
        };
        let path = crate::paint::rounded(r, (shape.radius - half).max(0.0)).unwrap();
        if shape.border > 0.0 {
            let st = Stroke { width: shape.border, ..Stroke::default() };
            pm.stroke_path(&path, &paint, &st, Transform::identity(), None);
        } else {
            pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
        }
        pm
    }

    #[test]
    fn stamps_look_like_tiny_skia() {
        let everywhere = Area { x0: 0, y0: 0, x1: 120, y1: 90 };
        let mut drawn = 0;
        for (w, h) in [(100, 60), (28, 28), (7, 40), (41, 9), (3, 3), (1, 1)] {
            for radius in [0.0, 1.0, 4.5, 6.0, 14.0, 30.0] {
                for border in [0.0, 1.0, 1.5, 3.0] {
                    for color in [Color::from_rgba8(200, 40, 10, 255), Color::from_rgba8(200, 40, 10, 90)] {
                        let shape_ = Shape { at: Area { x0: 11, y0: 17, x1: 11 + w, y1: 17 + h }, radius, border };
                        let mut pm = Pixmap::new(120, 90).unwrap();
                        pm.fill(Color::from_rgba8(30, 60, 90, 255));
                        if !shape(&mut pm, shape_, color, everywhere) {
                            continue;
                        }
                        drawn += 1;
                        let full = reference(shape_, color);
                        let edge = radius.min(w.min(h) as f32 / 2.0).ceil() as i32 + border.ceil() as i32;
                        for (i, (a, b)) in full.pixels().iter().zip(pm.pixels()).enumerate() {
                            let (x, y) = (i as i32 % 120 - 11, i as i32 / 120 - 17);
                            let corner = (x < edge || x >= w - edge) && (y < edge || y >= h - edge);
                            let allowed = if corner && border > 0.0 { 32 } else { 3 };
                            let far = [(a.red(), b.red()), (a.green(), b.green()), (a.blue(), b.blue())]
                                .map(|(a, b)| a.abs_diff(b));
                            assert!(
                                far.iter().all(|f| *f <= allowed),
                                "{w}x{h} radius {radius} border {border} {color:?}: off by {far:?} at {x},{y}"
                            );
                        }

                        // A limit cuts and changes nothing else.
                        let limit = Area { x0: 14, y0: 20, x1: 30, y1: 40 };
                        let mut cut = Pixmap::new(120, 90).unwrap();
                        shape(&mut cut, shape_, color, limit);
                        for (i, px) in cut.pixels().iter().enumerate() {
                            let (x, y) = (i as i32 % 120, i as i32 / 120);
                            let inside = x >= limit.x0 && x < limit.x1 && y >= limit.y0 && y < limit.y1;
                            assert!(inside || px.alpha() == 0);
                        }
                    }
                }
            }
        }
        assert!(drawn > 150, "{drawn}");
    }

    #[test]
    fn solid_fills_every_pixel() {
        for n in [0, 1, 7, 8, 9, 100, 1001] {
            let mut v = vec![0; n * 4];
            solid(&mut v, [1, 2, 3, 4]);
            assert!(v.chunks(4).all(|p| p == [1, 2, 3, 4]));
        }
    }
}
