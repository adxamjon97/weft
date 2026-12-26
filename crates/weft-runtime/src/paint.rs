//! Painting the element tree into a CPU pixmap (tiny-skia).

use std::cell::RefCell;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use tiny_skia::{
    FillRule, GradientStop, LinearGradient, Mask, Paint, PathBuilder, Pixmap, PixmapPaint, Point, SpreadMode, Stroke,
    Transform,
};

use crate::damage::{Area, Op};
use crate::layout::{
    BUTTON_PAD, OPTION_H, TAB_HEADER, font_size, laid_children, popup_rect, scrolls, shown_children, tab_rects,
    text_key,
};
use crate::node::{NodeRc, Rect};
use crate::raster;
use crate::shadow;
use crate::text;

/// Schema defaults that mean "use the theme's color".
const DEFAULT_BACKGROUND: u32 = 0xf4f5f7ff;
const DEFAULT_TEXT: u32 = 0x1f2328ff;

/// Canvas drawing commands recorded by `line()`, `rect()`... inside `onDraw`.
#[derive(Clone, Debug)]
pub enum DrawCmd {
    Fill(u32),
    Stroke(u32, f32),
    Line(f32, f32, f32, f32),
    /// Values from the left edge to the right one; the lowest and the highest that fit. NaN is a gap.
    Polyline(Vec<f32>, f32, f32),
    Rect(f32, f32, f32, f32),
    Circle(f32, f32, f32),
}

thread_local! {
    /// True while a GPU window is active: GPU elements are drawn by the GPU, not here.
    pub static GPU_ACTIVE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Shader compile errors by shader source text; drawn inside the element instead of the shader.
    pub static SHADER_ERRORS: std::cell::RefCell<std::collections::HashMap<String, String>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
    /// Counts elements painted while sliding or scaling, to tell every such call apart.
    static MOVING: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    static CANVAS: RefCell<Option<Vec<DrawCmd>>> = const { RefCell::new(None) };
}

/// Record a canvas command (ignored outside `onDraw`).
pub fn canvas_cmd(c: DrawCmd) {
    CANVAS.with(|cv| {
        if let Some(v) = cv.borrow_mut().as_mut() {
            v.push(c);
        }
    });
}

fn color_of(color: u32, opacity: f32) -> tiny_skia::Color {
    let a = ((color & 0xff) as f32 * opacity).round().clamp(0.0, 255.0) as u8;
    tiny_skia::Color::from_rgba8((color >> 24) as u8, (color >> 16) as u8, (color >> 8) as u8, a)
}

fn paint_of(color: u32, opacity: f32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(color_of(color, opacity));
    p.anti_alias = true;
    p
}

pub(crate) fn rounded(r: Rect, radius: f32) -> Option<tiny_skia::Path> {
    rounded4(r, [radius; 4])
}

/// Rounded-rect path with per-corner radii, in order [top-left, top-right, bottom-right, bottom-left].
pub(crate) fn rounded4(r: Rect, radii: [f32; 4]) -> Option<tiny_skia::Path> {
    // A border wider than its box leaves nothing inside.
    let lim = (r.w / 2.0).min(r.h / 2.0).max(0.0);
    let c = |v: f32| v.clamp(0.0, lim);
    let [tl, tr, br, bl] = [c(radii[0]), c(radii[1]), c(radii[2]), c(radii[3])];
    if tl <= 0.0 && tr <= 0.0 && br <= 0.0 && bl <= 0.0 {
        return tiny_skia::Rect::from_xywh(r.x, r.y, r.w.max(0.01), r.h.max(0.01)).map(PathBuilder::from_rect);
    }
    let (x, y, w, h) = (r.x, r.y, r.w, r.h);
    let kf = 0.552_284_8;
    let mut pb = PathBuilder::new();
    pb.move_to(x + tl, y);
    pb.line_to(x + w - tr, y);
    pb.cubic_to(x + w - tr + kf * tr, y, x + w, y + tr - kf * tr, x + w, y + tr);
    pb.line_to(x + w, y + h - br);
    pb.cubic_to(x + w, y + h - br + kf * br, x + w - br + kf * br, y + h, x + w - br, y + h);
    pb.line_to(x + bl, y + h);
    pb.cubic_to(x + bl - kf * bl, y + h, x, y + h - bl + kf * bl, x, y + h - bl);
    pb.line_to(x, y + tl);
    pb.cubic_to(x, y + tl - kf * tl, x + tl - kf * tl, y, x + tl, y);
    pb.close();
    pb.finish()
}

/// What `push_rounded_clip` replaced: the clip, its mask, `rect_mask` and `clip_key`.
type OldClip = (Option<Rect>, Option<Mask>, bool, u64);

fn bits(r: Rect) -> [u32; 4] {
    [r.x, r.y, r.w, r.h].map(f32::to_bits)
}

/// A quick hash for telling drawing calls apart. Each step is one-to-one, so calls that differ in
/// one value never look the same. Not for keys that somebody could choose to collide.
#[derive(Default)]
struct Mix(u64);

impl Hasher for Mix {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for part in bytes.chunks(8) {
            let mut b = [0; 8];
            b[..part.len()].copy_from_slice(part);
            self.write_u64(u64::from_le_bytes(b));
        }
    }
    fn write_u8(&mut self, v: u8) {
        self.write_u64(v as u64);
    }
    fn write_u32(&mut self, v: u32) {
        self.write_u64(v as u64);
    }
    fn write_u64(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(23) ^ v).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
    fn write_usize(&mut self, v: usize) {
        self.write_u64(v as u64);
    }
}

fn key(what: impl Hash) -> u64 {
    let mut h = Mix::default();
    what.hash(&mut h);
    h.finish()
}

pub struct Painter<'a> {
    pub pm: &'a mut Pixmap,
    /// Device position of the top-left pixel of `pm` in the window.
    origin: (i32, i32),
    pub scale: f32,
    /// Only this part of the window (logical pixels) is wanted: skip what lies outside.
    pub(crate) view: Option<Rect>,
    /// Write the calls down instead of drawing.
    ops: Option<&'a mut Vec<Op>>,
    /// Draw on the GPU: every call goes here.
    #[cfg(feature = "gpu")]
    pub(crate) scene: Option<&'a mut crate::gpu_ui::Scene>,
    /// Identifies the clip in effect, for `ops` and `scene`.
    pub(crate) clip_key: u64,
    /// Drawing is limited to this rectangle (logical pixels), e.g. inside a ScrollView.
    pub(crate) clip: Option<Rect>,
    /// Of the clip, for tiny-skia. A rectangular one is made when first needed: `mask_due`.
    mask: Option<Mask>,
    mask_due: bool,
    /// `mask` is exactly the rectangle `clip` (no rounded corners), so a shape inside it needs none.
    rect_mask: bool,
    /// An extra device-space transform applied to a subtree (enter/exit slide and scale).
    extra: Transform,
}

fn logical(a: Area, scale: f32) -> Rect {
    let at = |v: i32| v as f32 / scale;
    Rect { x: at(a.x0), y: at(a.y0), w: at(a.x1 - a.x0), h: at(a.y1 - a.y0) }
}

impl<'a> Painter<'a> {
    fn new(pm: &'a mut Pixmap, area: Area, scale: f32) -> Painter<'a> {
        Painter {
            pm,
            origin: (area.x0, area.y0),
            scale,
            view: None,
            ops: None,
            #[cfg(feature = "gpu")]
            scene: None,
            clip: None,
            clip_key: 0,
            mask: None,
            mask_due: false,
            rect_mask: false,
            extra: Transform::identity(),
        }
    }
}

impl Painter<'_> {
    /// Is a subtree with this `ink` entirely outside the clip (rows scrolled out of a list) or the
    /// part of the window being painted? `ink` covers overflowing children and shadows; the margin
    /// leaves room for the focus ring and for a descendant that is sliding in or out.
    fn misses(&self, r: Rect) -> bool {
        const M: f32 = 32.0;
        [self.clip, self.view].into_iter().flatten().any(|clip| {
            r.x + r.w + M < clip.x || r.x - M > clip.x + clip.w || r.y + r.h + M < clip.y || r.y - M > clip.y + clip.h
        })
    }

    /// When recording, note a call that draws `what` within `r` (logical pixels) grown by `grow`,
    /// and return true: there is nothing to draw.
    fn record(&mut self, r: Rect, grow: f32, what: impl Hash) -> bool {
        let Some(ops) = self.ops.as_mut() else { return false };
        let s = self.scale;
        let whole = |v: f32| v.clamp(-1e9, 1e9) as i32;
        // One pixel more on each side for antialiasing.
        let area = |r: Rect, grow: f32| Area {
            x0: whole(((r.x - grow) * s).floor()) - 1,
            y0: whole(((r.y - grow) * s).floor()) - 1,
            x1: whole(((r.x + r.w + grow) * s).ceil()) + 1,
            y1: whole(((r.y + r.h + grow) * s).ceil()) + 1,
        };
        let mut a = area(r, grow);
        if let Some(c) = self.clip {
            a = a.intersect(area(c, 0.0));
        }
        if !a.is_empty() {
            let mut h = Mix::default();
            (self.clip_key, what).hash(&mut h);
            ops.push(Op { hash: h.finish(), area: a });
        }
        true
    }

    /// Device coordinates of the window -> pixels of `pm`.
    fn shift(&self) -> Transform {
        Transform::from_translate(-self.origin.0 as f32, -self.origin.1 as f32)
    }

    fn tf(&self) -> Transform {
        // Logical -> device (scale), then the subtree's enter/exit transform in device space.
        self.shift().pre_concat(self.extra).pre_concat(Transform::from_scale(self.scale, self.scale))
    }

    /// Whether a filled shape with these bounds needs the clip mask: not when it is fully inside a
    /// rectangular clip. Masked fills are several times slower, and most shapes in a list are inside.
    fn needs_mask(&self, r: Rect) -> bool {
        if self.rect_mask
            && self.extra.is_identity()
            && let Some(c) = self.clip
        {
            let s = self.scale;
            // Whole device pixels: the shape's outer edge against the clip's fully covered pixels.
            let inside = (r.x * s).floor() >= (c.x * s).ceil()
                && (r.y * s).floor() >= (c.y * s).ceil()
                && ((r.x + r.w) * s).ceil() <= ((c.x + c.w) * s).floor()
                && ((r.y + r.h) * s).ceil() <= ((c.y + c.h) * s).floor();
            if inside {
                return false;
            }
        }
        true
    }

    /// Limit drawing to `clip` (None: no limit). Returns the previous clip.
    pub(crate) fn set_clip(&mut self, clip: Option<Rect>) -> Option<Rect> {
        let old = self.clip;
        self.clip = clip;
        self.rect_mask = true;
        #[cfg(feature = "gpu")]
        if self.scene.is_some() {
            self.gpu_clip(clip, [0.0; 4], false);
            return old;
        }
        self.clip_key = key(clip.map(bits));
        if self.ops.is_some() {
            return old;
        }
        self.mask = None;
        self.mask_due = clip.is_some();
        old
    }

    fn make_mask(&mut self) {
        if !std::mem::take(&mut self.mask_due) {
            return;
        }
        self.mask = self.clip.and_then(|c| {
            let mut m = Mask::new(self.pm.width(), self.pm.height())?;
            let rect = tiny_skia::Rect::from_xywh(c.x, c.y, c.w.max(0.01), c.h.max(0.01))?;
            m.fill_path(&PathBuilder::from_rect(rect), FillRule::Winding, true, self.tf());
            Some(m)
        });
    }

    /// `r` in pixels of `pm`, if its edges are on whole ones.
    fn whole(&self, r: Rect) -> Option<Area> {
        let s = self.scale;
        let e = [r.x * s, r.y * s, (r.x + r.w) * s, (r.y + r.h) * s];
        let fits = e.iter().all(|v| v.fract() == 0.0 && v.abs() < 1e6);
        let [x0, y0, x1, y1] = e.map(|v| v as i32);
        let (x, y) = self.origin;
        fits.then_some(Area { x0: x0 - x, y0: y0 - y, x1: x1 - x, y1: y1 - y })
    }

    /// Draw a box, or with `border` its border, without tiny-skia if possible.
    fn stamp(&mut self, r: Rect, radius: f32, border: f32, color: u32, opacity: f32) -> bool {
        if !self.extra.is_identity() {
            return false;
        }
        let Some(at) = self.whole(r) else { return false };
        let limit = if !self.needs_mask(r) || self.mask.is_none() && !self.mask_due {
            at
        } else {
            match self.clip.and_then(|c| self.whole(c)) {
                Some(c) if self.rect_mask => c,
                _ => return false,
            }
        };
        let s = self.scale;
        let shape = raster::Shape { at, radius: radius.max(0.0) * s, border: border * s };
        raster::shape(self.pm, shape, color_of(color, opacity), limit)
    }

    /// Limit drawing to `r`, within the clip in effect. Returns what to pass to `widen_clip`.
    fn narrow_clip(&mut self, r: Rect) -> (OldClip, bool) {
        let old = (self.clip, self.mask.take(), self.rect_mask, self.clip_key);
        let due = self.mask_due;
        self.set_clip(Some(self.clip.map_or(r, |c| intersect(c, r))));
        (old, due)
    }

    fn widen_clip(&mut self, (old, due): (OldClip, bool)) {
        self.restore_clip(old);
        self.mask_due = due;
    }

    /// Clip to a rounded-rect for the children that follow (`clip: true`). The bounding rect becomes
    /// the text clip; shapes and images are masked to the rounded path (intersected with any clip
    /// already in effect). Returns the previous (clip, mask) to pass back to `restore_clip`.
    fn push_rounded_clip(&mut self, r: Rect, corners: [f32; 4]) -> OldClip {
        self.make_mask();
        let old = (self.clip, self.mask.clone(), self.rect_mask, self.clip_key);
        self.rect_mask = false;
        let rect = match self.clip {
            Some(c) => intersect(c, r),
            None => r,
        };
        self.clip = Some(rect);
        #[cfg(feature = "gpu")]
        if self.scene.is_some() {
            self.gpu_clip(Some(r), corners, true);
            return old;
        }
        self.clip_key = key((self.clip_key, bits(r), corners.map(f32::to_bits)));
        if self.ops.is_some() {
            return old;
        }
        self.mask = rounded4(r, corners).and_then(|path| {
            let (w, h) = (self.pm.width(), self.pm.height());
            match &old.1 {
                Some(m) => {
                    let mut m = m.clone();
                    m.intersect_path(&path, FillRule::Winding, true, self.tf());
                    Some(m)
                }
                None => {
                    let mut m = Mask::new(w, h)?;
                    m.fill_path(&path, FillRule::Winding, true, self.tf());
                    Some(m)
                }
            }
        });
        old
    }

    fn restore_clip(&mut self, old: OldClip) {
        self.clip = old.0;
        self.mask = old.1;
        self.mask_due = false;
        self.rect_mask = old.2;
        self.clip_key = old.3;
    }

    pub fn fill_rect(&mut self, r: Rect, radius: f32, color: u32, opacity: f32) {
        if color & 0xff == 0 || r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        #[cfg(feature = "gpu")]
        if self.scene.is_some() {
            return self.gpu_box(r, [radius; 4], 0.0, color, opacity);
        }
        if self.record(r, 0.0, (1, bits(r), radius.to_bits(), color, opacity.to_bits())) {
            return;
        }
        if self.stamp(r, radius, 0.0, color, opacity) {
            return;
        }
        if let Some(path) = rounded(r, radius) {
            let tf = self.tf();
            let masked = self.needs_mask(r);
            if masked {
                self.make_mask();
            }
            let mask = if masked { self.mask.as_ref() } else { None };
            self.pm.fill_path(&path, &paint_of(color, opacity), FillRule::Winding, tf, mask);
        }
    }

    /// Fill a rect with per-corner radii, order [top-left, top-right, bottom-right, bottom-left].
    pub fn fill_rect_corners(&mut self, r: Rect, radii: [f32; 4], color: u32, opacity: f32) {
        if color & 0xff == 0 || r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        #[cfg(feature = "gpu")]
        if self.scene.is_some() {
            return self.gpu_box(r, radii, 0.0, color, opacity);
        }
        if self.record(r, 0.0, (2, bits(r), radii.map(f32::to_bits), color, opacity.to_bits())) {
            return;
        }
        if let Some(path) = rounded4(r, radii) {
            let tf = self.tf();
            let masked = self.needs_mask(r);
            if masked {
                self.make_mask();
            }
            let mask = if masked { self.mask.as_ref() } else { None };
            self.pm.fill_path(&path, &paint_of(color, opacity), FillRule::Winding, tf, mask);
        }
    }

    /// Stroke a rect with per-corner radii, order [top-left, top-right, bottom-right, bottom-left].
    pub fn stroke_rect_corners(&mut self, r: Rect, radii: [f32; 4], color: u32, width: f32, opacity: f32) {
        if color & 0xff == 0 || width <= 0.0 || r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        #[cfg(feature = "gpu")]
        if self.scene.is_some() {
            // The line is half outside; square corners stay square.
            let half = width / 2.0;
            let out = Rect { x: r.x - half, y: r.y - half, w: r.w + width, h: r.h + width };
            return self.gpu_box(out, radii.map(|v| if v > 0.0 { v + half } else { 0.0 }), width, color, opacity);
        }
        if self.record(r, width, (3, bits(r), radii.map(f32::to_bits), color, width.to_bits(), opacity.to_bits())) {
            return;
        }
        if let Some(path) = rounded4(r, radii) {
            self.make_mask();
            let st = tiny_skia::Stroke { width, ..Default::default() };
            self.pm.stroke_path(&path, &paint_of(color, opacity), &st, self.tf(), self.mask.as_ref());
        }
    }

    /// Draw a shadow of the box `r`: around it, or on its inner side. Never both, so a box that is
    /// seen through does not show the shadow behind it, as in a browser.
    pub(crate) fn shadow(&mut self, r: Rect, radii: [f32; 4], look: shadow::Look, opacity: f32) {
        if look.color & 0xff == 0 || r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let look = shadow::Look { blur: look.blur.clamp(0.0, shadow::MAX_BLUR), ..look };
        #[cfg(feature = "gpu")]
        if self.scene.is_some() {
            return self.gpu_shadow(r, radii, look, opacity);
        }
        let grow = if look.inset { 0.0 } else { shadow::reach(look.blur) + look.x.abs().max(look.y.abs()) };
        let numbers = [look.blur, look.x, look.y, opacity].map(f32::to_bits);
        if self.record(r, grow, (8, bits(r), radii.map(f32::to_bits), look.color, look.inset, numbers)) {
            return;
        }
        let around = Rect { x: r.x - grow, y: r.y - grow, w: r.w + 2.0 * grow, h: r.h + 2.0 * grow };
        let mut limit = Area { x0: 0, y0: 0, x1: self.pm.width() as i32, y1: self.pm.height() as i32 };
        let mut masked = self.needs_mask(around);
        if masked
            && self.rect_mask
            && self.extra.is_identity()
            && let Some(c) = self.clip.and_then(|c| self.whole(c))
        {
            limit = limit.intersect(c);
            masked = false;
        }
        if masked {
            self.make_mask();
        }
        // Only scaled and moved, never turned.
        let (tf, most) = (self.tf(), r.w.min(r.h) / 2.0);
        let k = tf.sx;
        let shape = shadow::Shape {
            at: [r.x * k + tf.tx, r.y * k + tf.ty, r.w * k, r.h * k],
            radii: radii.map(|v| v.clamp(0.0, most) * k),
            look: shadow::Look { blur: look.blur * k, x: look.x * k, y: look.y * k, ..look },
        };
        shadow::draw(self.pm, &shape, opacity, limit, self.mask.as_ref().filter(|_| masked));
    }

    /// Fill a (rounded) rect with a 2-color linear gradient. `angle` is in degrees: 0 = left→right.
    pub fn fill_gradient(&mut self, r: Rect, radius: f32, from: u32, to: u32, angle: f32, opacity: f32) {
        self.fill_gradient_stops(r, radius, &[from, to], angle, opacity);
    }

    /// Fill a (rounded) rect with an N-color linear gradient, the colors spaced evenly.
    pub fn fill_gradient_stops(&mut self, r: Rect, radius: f32, colors: &[u32], angle: f32, opacity: f32) {
        if r.w <= 0.0 || r.h <= 0.0 || colors.is_empty() {
            return;
        }
        if colors.len() == 1 {
            return self.fill_rect(r, radius, colors[0], opacity);
        }
        #[cfg(feature = "gpu")]
        if self.scene.is_some() {
            return self.gpu_gradient(r, radius, colors, angle, opacity);
        }
        if self.record(r, 0.0, (4, bits(r), radius.to_bits(), colors, angle.to_bits(), opacity.to_bits())) {
            return;
        }
        self.make_mask();
        let rad = angle.to_radians();
        let (dx, dy) = (rad.cos(), rad.sin());
        let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        let ext = (r.w.abs() * dx.abs() + r.h.abs() * dy.abs()) / 2.0;
        let start = Point::from_xy(cx - dx * ext, cy - dy * ext);
        let end = Point::from_xy(cx + dx * ext, cy + dy * ext);
        let col = |c: u32| {
            let a = ((c & 0xff) as f32 * opacity).round().clamp(0.0, 255.0) as u8;
            tiny_skia::Color::from_rgba8((c >> 24) as u8, (c >> 16) as u8, (c >> 8) as u8, a)
        };
        let last = (colors.len() - 1) as f32;
        let stops: Vec<GradientStop> =
            colors.iter().enumerate().map(|(i, &c)| GradientStop::new(i as f32 / last, col(c))).collect();
        let shader = LinearGradient::new(start, end, stops, SpreadMode::Pad, Transform::identity());
        let Some(shader) = shader else {
            return self.fill_rect(r, radius, colors[0], opacity);
        };
        let mut paint = Paint { anti_alias: true, ..Default::default() };
        paint.shader = shader;
        if let Some(path) = rounded(r, radius) {
            self.pm.fill_path(&path, &paint, FillRule::Winding, self.tf(), self.mask.as_ref());
        }
    }

    pub fn stroke_rect(&mut self, r: Rect, radius: f32, color: u32, width: f32, opacity: f32) {
        if width <= 0.0 || color & 0xff == 0 {
            return;
        }
        #[cfg(feature = "gpu")]
        if self.scene.is_some() {
            return self.gpu_box(r, [radius; 4], width, color, opacity);
        }
        if self.record(r, 0.0, (5, bits(r), radius.to_bits(), color, width.to_bits(), opacity.to_bits())) {
            return;
        }
        if self.stamp(r, radius, width, color, opacity) {
            return;
        }
        self.make_mask();
        let inset = Rect { x: r.x + width / 2.0, y: r.y + width / 2.0, w: r.w - width, h: r.h - width };
        if let Some(path) = rounded(inset, (radius - width / 2.0).max(0.0)) {
            let st = Stroke { width, ..Stroke::default() };
            self.pm.stroke_path(&path, &paint_of(color, opacity), &st, self.tf(), self.mask.as_ref());
        }
    }

    fn circle(&mut self, cx: f32, cy: f32, r: f32, fill: Option<u32>, stroke: Option<(u32, f32)>, opacity: f32) {
        let around = Rect { x: cx - r, y: cy - r, w: 2.0 * r, h: 2.0 * r };
        #[cfg(feature = "gpu")]
        if self.scene.is_some() {
            if let Some(c) = fill {
                self.gpu_box(around, [r; 4], 0.0, c, opacity);
            }
            if let Some((c, w)) = stroke {
                self.stroke_rect_corners(around, [r; 4], c, w, opacity);
            }
            return;
        }
        let line = stroke.map(|(c, w)| (c, w.to_bits()));
        if self.record(around, stroke.map_or(0.0, |s| s.1), (6, bits(around), fill, line, opacity.to_bits())) {
            return;
        }
        self.make_mask();
        let Some(path) = PathBuilder::from_circle(cx, cy, r.max(0.01)) else { return };
        if let Some(c) = fill {
            self.pm.fill_path(&path, &paint_of(c, opacity), FillRule::Winding, self.tf(), self.mask.as_ref());
        }
        if let Some((c, w)) = stroke {
            let st = Stroke { width: w, ..Stroke::default() };
            self.pm.stroke_path(&path, &paint_of(c, opacity), &st, self.tf(), self.mask.as_ref());
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, color: u32, width: f32, opacity: f32) {
        #[cfg(feature = "gpu")]
        if self.scene.is_some() {
            return self.gpu_line((x0, y0), (x1, y1), color, width, opacity);
        }
        let around = Rect { x: x0.min(x1), y: y0.min(y1), w: (x1 - x0).abs(), h: (y1 - y0).abs() };
        let ends = [x0, y0, x1, y1, width, opacity].map(f32::to_bits);
        if self.record(around, width, (7, ends, color)) {
            return;
        }
        self.make_mask();
        let mut pb = PathBuilder::new();
        pb.move_to(x0, y0);
        pb.line_to(x1, y1);
        if let Some(path) = pb.finish() {
            let st = Stroke { width, line_cap: tiny_skia::LineCap::Round, ..Stroke::default() };
            self.pm.stroke_path(&path, &paint_of(color, opacity), &st, self.tf(), self.mask.as_ref());
        }
    }

    /// Draw a node's text at logical position (x, y).
    fn text(&mut self, n: &NodeRc, x: f32, y: f32, width: Option<f32>, color: u32, opacity: f32) {
        let mut key = text_key(n, width);
        key.size *= self.scale;
        key.width = key.width.map(|w| w * self.scale);
        key.letter_spacing *= self.scale;
        key.line_height *= self.scale;
        let mut st = n.state.borrow_mut();
        let c = text::layout(&mut st.draw_cache, key);
        self.buffer(&mut c.buffer, x, y, color, opacity);
    }

    fn record_text(&mut self, buffer: &cosmic_text::Buffer, x: f32, y: f32, color: u32, opacity: f32) -> bool {
        if self.ops.is_none() {
            return false;
        }
        let at = ((x * self.scale).round() as i32, (y * self.scale).round() as i32);
        let mut h = Mix::default();
        let (mut w, mut bottom, mut size) = (0.0f32, 0.0f32, 0.0f32);
        for run in buffer.layout_runs() {
            for g in run.glyphs {
                // What the rasterizer is asked for: the glyph, its size and its place.
                let p = g.physical((0.0, run.line_y), 1.0);
                (p.cache_key, p.x, p.y, g.color_opt.map(|c| c.0)).hash(&mut h);
                w = w.max(g.x + g.w);
                size = size.max(g.font_size);
            }
            bottom = bottom.max(run.line_top + run.line_height);
        }
        if w == 0.0 {
            return true;
        }
        let s = self.scale;
        let r = Rect { x: at.0 as f32 / s, y: at.1 as f32 / s, w: w / s, h: bottom / s };
        // Glyphs may reach past their advance and their line.
        self.record(r, size / s, (8, at, h.finish(), color, opacity.to_bits()))
    }

    /// Draw shaped text (in device pixels) at logical position (x, y).
    pub(crate) fn buffer(&mut self, buffer: &mut cosmic_text::Buffer, x: f32, y: f32, color: u32, opacity: f32) {
        #[cfg(feature = "gpu")]
        if self.scene.is_some() {
            return self.gpu_text(buffer, x, y, color, opacity);
        }
        if self.record_text(buffer, x, y, color, opacity) {
            return;
        }
        let (ox, oy) = ((x * self.scale).round() as i32, (y * self.scale).round() as i32);
        let (left, top) = self.origin;
        let clip = self.clip.map(|c| {
            let s = self.scale;
            ((c.x * s) as i32, (c.y * s) as i32, ((c.x + c.w) * s).ceil() as i32, ((c.y + c.h) * s).ceil() as i32)
        });
        let pm = &mut *self.pm;
        let whole = Area { x0: 0, y0: 0, x1: pm.width() as i32, y1: pm.height() as i32 };
        let limit =
            clip.map_or(whole, |(x0, y0, x1, y1)| Area { x0: x0 - left, y0: y0 - top, x1: x1 - left, y1: y1 - top });
        text::draw(buffer, color, |ink, at| {
            let (x, y) = (ox - left, oy - top);
            let at = Area { x0: at.x0 + x, y0: at.y0 + y, x1: at.x1 + x, y1: at.y1 + y };
            match ink {
                text::Ink::Mask(mask, rgb) => raster::glyph(pm, mask, at, rgb, opacity, limit),
                text::Ink::Picture(rgba) => raster::picture(pm, rgba, at, opacity, limit),
            }
        });
    }
}

pub(crate) fn blend(dst: &mut tiny_skia::PremultipliedColorU8, rgba: u32, a: u32) {
    let (r, g, b) = ((rgba >> 24) & 0xff, (rgba >> 16) & 0xff, (rgba >> 8) & 0xff);
    let inv = 255 - a;
    // Division by 255 without dividing; exact for all that fits here.
    let div = |v: u32| (v + 1 + (v >> 8)) >> 8;
    let mix = |s: u32, d: u8| div(s * a + d as u32 * inv + 127) as u8;
    let out_a = (a + div(dst.alpha() as u32 * inv + 127)).min(255) as u8;
    let (nr, ng, nb) = (mix(r, dst.red()), mix(g, dst.green()), mix(b, dst.blue()));
    if let Some(c) = tiny_skia::PremultipliedColorU8::from_rgba(nr.min(out_a), ng.min(out_a), nb.min(out_a), out_a) {
        *dst = c;
    }
}

/// Clear `pm`, which is to show the part `area` of the window: white, unless `root` is about to fill
/// all of it anyway.
pub(crate) fn clear(root: &NodeRc, pm: &mut Pixmap, area: Area, scale: f32) {
    let r = root.geom.get();
    let filled = root.kind() == "Window"
        && !root.has_lifecycle()
        && !root.has_animations()
        && root.get("visible").as_bool()
        && root.get("enabled").as_bool()
        && root.get("opacity").as_real() >= 1.0
        && !root.touched("gradient.from")
        && !root.touched("gradient.stops")
        && root.get("background").as_color() & 0xff == 0xff
        && r.x * scale <= area.x0 as f32
        && r.y * scale <= area.y0 as f32
        && (r.x + r.w) * scale >= area.x1 as f32
        && (r.y + r.h) * scale >= area.y1 as f32;
    if !filled {
        raster::solid(pm.data_mut(), [255; 4]);
    }
}

/// Paint `root` and its subtree. The pixmap is in device pixels; geometry is logical * `scale`.
pub fn paint(root: &NodeRc, pm: &mut Pixmap, scale: f32) {
    let all = Area { x0: 0, y0: 0, x1: pm.width() as i32, y1: pm.height() as i32 };
    paint_part(root, Some(pm), all, scale, None);
}

/// Paint the part `area` of the window into `pm`, which is that big; or, with `ops`, only list the
/// drawing calls of the whole window.
pub(crate) fn paint_part(root: &NodeRc, pm: Option<&mut Pixmap>, area: Area, scale: f32, ops: Option<&mut Vec<Op>>) {
    let mut unused = Pixmap::new(1, 1).expect("one pixel");
    let view = ops.is_none().then_some(logical(area, scale));
    let mut p = Painter { ops, view, ..Painter::new(pm.unwrap_or(&mut unused), area, scale) };
    paint_all(&mut p, root);
}

/// Give the drawing calls of the window to `scene`, which draws them on the GPU.
#[cfg(feature = "gpu")]
pub(crate) fn paint_scene(root: &NodeRc, scene: &mut crate::gpu_ui::Scene, area: Area, scale: f32) {
    let mut unused = Pixmap::new(1, 1).expect("one pixel");
    let view = Some(logical(area, scale));
    let mut p = Painter { scene: Some(scene), view, ..Painter::new(&mut unused, area, scale) };
    paint_all(&mut p, root);
}

fn paint_all(p: &mut Painter, root: &NodeRc) {
    if root.kind() == "Window" {
        crate::theme::set_current(&root.text("theme"));
    }
    paint_node(p, root, 1.0);
    // Open ComboBox lists are drawn last, on top of everything.
    let mut open = Vec::new();
    root.walk_kinds(&["ComboBox"], &mut |n| {
        if n.get("open").as_bool() {
            open.push(n.clone());
        }
    });
    for n in open {
        paint_popup(p, &n);
    }
    // Open modal dialogs: a scrim over the window, then the centered content, above everything.
    let mut dialogs = Vec::new();
    root.walk_kinds(&["Dialog"], &mut |n| {
        if n.get("open").as_bool() {
            dialogs.push(n.clone());
        }
    });
    for d in dialogs {
        let r = d.geom.get();
        p.fill_rect(r, 0.0, d.color("scrim"), 1.0);
        for c in shown_children(&d) {
            paint_node(p, &c, 1.0);
        }
    }
    crate::tooltip::paint(p, root);
}

fn paint_popup(p: &mut Painter, n: &NodeRc) {
    let t = crate::theme::current();
    let r = popup_rect(n);
    let radius = t.radius.min(8.0);
    p.fill_rect(Rect { x: r.x + 1.0, y: r.y + 3.0, ..r }, radius, 0x00000022, 1.0);
    p.fill_rect(r, radius, t.surface, 1.0);
    p.stroke_rect(r, radius, t.border, 1.0, 1.0);
    let hover = n.state.borrow().popup_hover;
    let current = usize::try_from(n.get("currentIndex").as_int()).ok();
    let lh = text::line_height(font_size(n));
    for (i, o) in n.get("options").as_list().iter().enumerate() {
        let row = Rect { x: r.x + 4.0, y: r.y + 4.0 + i as f32 * OPTION_H, w: r.w - 8.0, h: OPTION_H };
        if hover == Some(i) {
            p.fill_rect(row, radius.min(6.0), t.surface_hover, 1.0);
        }
        let color = if current == Some(i) { t.primary } else { t.text };
        draw_plain(p, n, o.as_str(), row.x + 8.0, row.y + ((OPTION_H - lh) / 2.0).round(), color, 1.0);
    }
}

/// Parse a node's `gradient.stops` (a list of color strings) into colors.
fn gradient_stops(n: &NodeRc) -> Vec<u32> {
    let stops = n.peek("gradient.stops").unwrap_or_default();
    stops.as_list().iter().map(|v| crate::value::parse_color(v.as_str())).collect()
}

fn paint_node(p: &mut Painter, n: &NodeRc, parent_opacity: f32) {
    if !n.get("visible").as_bool() {
        return;
    }
    let fx = n.lifecycle_fx();
    if fx.opacity <= 0.0005 {
        return; // fully faded out (about to be dropped)
    }
    if fx.is_transform() {
        // A `slide`/`scale` transition: render the subtree into a temp layer and composite it with
        // a device-space transform, so text (blitted directly) moves with the shapes.
        paint_transformed(p, n, parent_opacity, fx);
    } else {
        if p.misses(n.ink.get()) {
            return;
        }
        paint_node_inner(p, n, parent_opacity, fx.opacity);
    }
}

/// Composite `n`'s subtree through an enter/exit slide/scale transform.
fn paint_transformed(p: &mut Painter, n: &NodeRc, parent_opacity: f32, fx: crate::node::Fx) {
    let s = p.scale;
    let r = n.geom.get();
    let (cx, cy) = ((r.x + r.w / 2.0) * s, (r.y + r.h / 2.0) * s);
    #[cfg(feature = "gpu")]
    if p.scene.is_some() {
        let k = fx.scale;
        return p.gpu_moved(k, fx.dx * s + cx - k * cx, fx.dy * s + cy - k * cy, |p| {
            paint_node_inner(p, n, parent_opacity, fx.opacity)
        });
    }
    // Scale about the element's centre, then translate — all in device pixels.
    let t = Transform::from_translate(fx.dx * s, fx.dy * s)
        .pre_concat(Transform::from_translate(cx, cy))
        .pre_concat(Transform::from_scale(fx.scale, fx.scale))
        .pre_concat(Transform::from_translate(-cx, -cy));
    if p.ops.is_some() {
        // In motion: always repainted. The matrix is not enough, the content may change too.
        MOVING.set(MOVING.get() + 1);
        p.record(n.ink.get(), 32.0, (9, MOVING.get()));
        return;
    }
    // The same transform for a pixmap that starts at `origin`.
    let back = Transform::from_translate(p.origin.0 as f32, p.origin.1 as f32);
    let t = p.shift().pre_concat(t).pre_concat(back);
    let Some(mut temp) = Pixmap::new(p.pm.width(), p.pm.height()) else { return };
    {
        let start = Area { x0: p.origin.0, y0: p.origin.1, x1: 0, y1: 0 };
        let mut tp = Painter { clip: p.clip, ..Painter::new(&mut temp, start, s) };
        paint_node_inner(&mut tp, n, parent_opacity, fx.opacity);
    }
    p.make_mask();
    p.pm.draw_pixmap(0, 0, temp.as_ref(), &PixmapPaint::default(), t, p.mask.as_ref());
}

fn paint_node_inner(p: &mut Painter, n: &NodeRc, parent_opacity: f32, life_opacity: f32) {
    let opacity = parent_opacity
        * (n.anim_value("opacity").as_real() as f32).clamp(0.0, 1.0)
        * life_opacity
        * if n.get("enabled").as_bool() { 1.0 } else { 0.5 };
    let r = n.geom.get();
    let hovered = n.get("hovered").as_bool();
    let t = crate::theme::current();
    let themed = |c: u32, default: u32, token: u32| if c == default { token } else { c };
    match n.kind() {
        "Window" => {
            let stops = gradient_stops(n);
            let grad_from = n.anim_value("gradient.from").as_color();
            if stops.len() >= 2 {
                p.fill_gradient_stops(r, 0.0, &stops, n.anim_value("gradient.angle").as_px(), opacity);
            } else if grad_from & 0xff != 0 {
                p.fill_gradient(
                    r,
                    0.0,
                    grad_from,
                    n.anim_value("gradient.to").as_color(),
                    n.anim_value("gradient.angle").as_px(),
                    opacity,
                );
            } else {
                p.fill_rect(
                    r,
                    0.0,
                    themed(n.anim_value("background").as_color(), DEFAULT_BACKGROUND, t.background),
                    opacity,
                );
            }
        }
        "Rectangle" => {
            let radius = n.anim_value("radius").as_px();
            // Per-corner radii; a corner left at its -1 sentinel inherits the uniform `radius`.
            let corner = |name: &str| {
                let v = n.get(name).as_px();
                if v < 0.0 { radius } else { v }
            };
            let corners = [
                corner("radius.topLeft"),
                corner("radius.topRight"),
                corner("radius.bottomRight"),
                corner("radius.bottomLeft"),
            ];
            let per_corner = corners.iter().any(|&c| c != radius);
            let shadows = shadow::of(n);
            for look in shadows.iter().filter(|l| !l.inset) {
                p.shadow(r, corners, *look, opacity);
            }
            let stops = gradient_stops(n);
            let grad_from = n.anim_value("gradient.from").as_color();
            if stops.len() >= 2 {
                p.fill_gradient_stops(r, radius, &stops, n.anim_value("gradient.angle").as_px(), opacity);
            } else if grad_from & 0xff != 0 {
                p.fill_gradient(
                    r,
                    radius,
                    grad_from,
                    n.anim_value("gradient.to").as_color(),
                    n.anim_value("gradient.angle").as_px(),
                    opacity,
                );
            } else if per_corner {
                p.fill_rect_corners(r, corners, n.anim_value("color").as_color(), opacity);
            } else {
                p.fill_rect(r, radius, n.anim_value("color").as_color(), opacity);
            }
            let border_color = n.anim_value("border.color").as_color();
            let border_width = n.anim_value("border.width").as_px();
            for look in shadows.iter().filter(|l| l.inset) {
                // Inside the border.
                let b = border_width.max(0.0);
                let inner = Rect { x: r.x + b, y: r.y + b, w: r.w - 2.0 * b, h: r.h - 2.0 * b };
                p.shadow(inner, corners.map(|c| (c - b).max(0.0)), *look, opacity);
            }
            // Per-side border widths (default -1 = inherit `border.width`). When any side differs
            // the border is drawn as individual edges (square; ignores radius).
            let side = |name: &str| {
                let v = n.get(name).as_px();
                if v < 0.0 { border_width } else { v }
            };
            let sides = [side("border.top"), side("border.right"), side("border.bottom"), side("border.left")];
            if sides.iter().any(|&s| s != border_width) {
                let (top, right, bottom, left) = (sides[0], sides[1], sides[2], sides[3]);
                if top > 0.0 {
                    p.fill_rect(Rect { x: r.x, y: r.y, w: r.w, h: top }, 0.0, border_color, opacity);
                }
                if bottom > 0.0 {
                    p.fill_rect(Rect { x: r.x, y: r.y + r.h - bottom, w: r.w, h: bottom }, 0.0, border_color, opacity);
                }
                if left > 0.0 {
                    p.fill_rect(Rect { x: r.x, y: r.y, w: left, h: r.h }, 0.0, border_color, opacity);
                }
                if right > 0.0 {
                    p.fill_rect(Rect { x: r.x + r.w - right, y: r.y, w: right, h: r.h }, 0.0, border_color, opacity);
                }
            } else if per_corner {
                p.stroke_rect_corners(r, corners, border_color, border_width, opacity);
            } else {
                p.stroke_rect(r, radius, border_color, border_width, opacity);
            }
        }
        "Divider" => p.fill_rect(r, 0.0, themed(n.color("color"), 0x00000000, t.border), opacity),
        "Text" => {
            let (x, y, width) = label_place(n);
            paint_selection(p, n, (x, y), width, opacity);
            p.text(n, x, y, Some(width), themed(n.anim_value("color").as_color(), DEFAULT_TEXT, t.text), opacity);
        }
        "Button" => {
            let primary = n.get("primary").as_bool();
            let pressed = n.get("pressed").as_bool();
            let (bg, fg) = match (primary, pressed, hovered) {
                (true, true, _) => (t.primary_pressed, t.on_primary),
                (true, _, true) => (t.primary_hover, t.on_primary),
                (true, _, _) => (t.primary, t.on_primary),
                (false, true, _) => (t.surface_pressed, if t.outlined { t.text } else { t.primary }),
                (false, _, true) => (t.surface_hover, if t.outlined { t.text } else { t.primary }),
                _ => (t.surface, if t.outlined { t.text } else { t.primary }),
            };
            let radius = t.radius.min(r.h / 2.0);
            let flat = n.get("flat").as_bool();
            if !flat {
                p.fill_rect(r, radius, bg, opacity);
            }
            if !primary && t.outlined && !flat {
                p.stroke_rect(r, radius, t.border, 1.0, opacity);
            }
            let (tw, th) = {
                let mut st = n.state.borrow_mut();
                text::measure(text::layout(&mut st.text_cache, text_key(n, None)))
            };
            let _ = BUTTON_PAD;
            p.text(n, r.x + ((r.w - tw) / 2.0).round(), r.y + ((r.h - th) / 2.0).round(), None, fg, opacity);
        }
        "TextInput" => {
            let focused = n.get("focused").as_bool();
            let radius = t.radius.min(8.0).min(r.h / 2.0);
            let edge = if t.outlined { t.border } else { crate::theme::mix(t.border, t.background, 0.5) };
            let flat = n.get("flat").as_bool();
            // The focus outline goes along the box behind, which is as round as the theme says.
            let radius = if flat { t.radius.min(r.h / 2.0) } else { radius };
            if !flat {
                p.fill_rect(r, radius, t.surface, opacity);
            }
            if focused || !flat {
                let (edge, width) = if focused { (t.primary, 2.0) } else { (edge, 1.0) };
                p.stroke_rect(r, radius, edge, width, opacity);
            }
            let old = p.narrow_clip(Rect { x: r.x + 8.0, y: r.y, w: r.w - 16.0, h: r.h });
            let caret_at = focused.then(|| caret_rect(n));
            if !focused {
                n.state.borrow_mut().text_left = 0.0;
            }
            let (tx, ty, _) = text_place(n);
            let text = n.text("text");
            if focused {
                paint_selection(p, n, (tx, ty), 0.0, opacity);
            }
            if text.is_empty() && !focused {
                // Draw the placeholder through a temporary key.
                let placeholder = n.text("placeholder");
                draw_plain(p, n, &placeholder, tx, ty, t.muted, opacity);
            } else {
                p.text(n, tx, ty, None, t.text, opacity);
            }
            if let Some(caret) = caret_at {
                paint_composed(p, n, t.text, opacity);
                p.fill_rect(caret, 0.0, t.primary, opacity);
            }
            p.widen_clip(old);
        }
        "Checkbox" => {
            let checked = n.get("checked").as_bool();
            let b = Rect { x: r.x, y: r.y + (r.h - 18.0) / 2.0, w: 18.0, h: 18.0 };
            if checked {
                p.fill_rect(b, t.check_radius, if hovered { t.primary_hover } else { t.primary }, opacity);
                p.line(b.x + 4.5, b.y + 9.5, b.x + 7.5, b.y + 12.5, t.on_primary, 2.0, opacity);
                p.line(b.x + 7.5, b.y + 12.5, b.x + 13.5, b.y + 5.5, t.on_primary, 2.0, opacity);
            } else {
                p.fill_rect(b, t.check_radius, t.surface, opacity);
                p.stroke_rect(b, t.check_radius, if hovered { t.primary } else { t.border }, 1.5, opacity);
            }
            let lh = text::line_height(font_size(n));
            p.text(n, r.x + 26.0, r.y + ((r.h - lh) / 2.0).round(), None, t.text, opacity);
        }
        "Slider" => {
            let (min, max) = (n.real("min"), n.real("max"));
            let k = if max > min { ((n.real("value") - min) / (max - min)).clamp(0.0, 1.0) } else { 0.0 };
            let cy = r.y + r.h / 2.0;
            let track = Rect { x: r.x + 8.0, y: cy - 2.0, w: r.w - 16.0, h: 4.0 };
            p.fill_rect(
                track,
                2.0,
                if t.outlined { t.border } else { crate::theme::mix(t.primary, t.background, 0.75) },
                opacity,
            );
            p.fill_rect(Rect { w: track.w * k, ..track }, 2.0, t.primary, opacity);
            let kx = track.x + track.w * k;
            if t.outlined {
                p.circle(
                    kx,
                    cy,
                    8.0,
                    Some(t.surface),
                    Some((if hovered { t.primary } else { t.border }, 1.5)),
                    opacity,
                );
            } else {
                p.circle(
                    kx,
                    cy,
                    9.0,
                    Some(if t.family == "cupertino" { 0xffffffff } else { t.primary }),
                    Some((t.border, 0.5)),
                    opacity,
                );
            }
        }
        "Image" if n.text("source").to_lowercase().ends_with(".svg") => paint_svg(p, n, r, opacity),
        "Image" => paint_image(p, n, r, opacity),
        "Svg" | "Icon" => paint_svg(p, n, r, opacity),
        "CodeEditor" => crate::code::paint(p, n, r, opacity),
        "TextArea" => {
            let focused = n.get("focused").as_bool();
            let radius = t.radius.min(8.0);
            let edge = if t.outlined { t.border } else { crate::theme::mix(t.border, t.background, 0.5) };
            p.fill_rect(r, radius, t.surface, opacity);
            p.stroke_rect(r, radius, if focused { t.primary } else { edge }, if focused { 2.0 } else { 1.0 }, opacity);
            let old = p.narrow_clip(Rect { x: r.x + 2.0, y: r.y + 2.0, w: r.w - 4.0, h: r.h - 4.0 });
            let text = n.text("text");
            let caret_at = focused.then(|| caret_rect(n));
            if !focused {
                n.state.borrow_mut().caret_seen = None;
            }
            let (tx, ty, _) = text_place(n);
            if focused {
                paint_selection(p, n, (tx, ty), r.w - 20.0, opacity);
            }
            if text.is_empty() && !focused {
                draw_plain(p, n, &n.text("placeholder"), r.x + 10.0, r.y + 8.0, t.muted, opacity);
            } else {
                p.text(n, tx, ty, Some(r.w - 20.0), t.text, opacity);
            }
            if let Some(caret) = caret_at {
                paint_composed(p, n, t.text, opacity);
                p.fill_rect(caret, 0.0, t.primary, opacity);
            }
            p.widen_clip(old);
            let hidden = n.state.borrow().text_top;
            scroll_mark(p, r, hidden, area_room(n), opacity);
        }
        "ComboBox" => {
            let open = n.get("open").as_bool();
            let radius = t.radius.min(8.0).min(r.h / 2.0);
            let edge = if t.outlined { t.border } else { crate::theme::mix(t.border, t.background, 0.5) };
            p.fill_rect(r, radius, if hovered && !open { t.surface_hover } else { t.surface }, opacity);
            p.stroke_rect(r, radius, if open { t.primary } else { edge }, if open { 2.0 } else { 1.0 }, opacity);
            let lh = text::line_height(font_size(n));
            let ty = r.y + ((r.h - lh) / 2.0).round();
            let current = n.text("currentText");
            if current.is_empty() {
                draw_plain(p, n, &n.text("placeholder"), r.x + 10.0, ty, t.muted, opacity);
            } else {
                draw_plain(p, n, &current, r.x + 10.0, ty, t.text, opacity);
            }
            let (cx, cy) = (r.x + r.w - 18.0, r.y + r.h / 2.0);
            let d = if open { -1.0 } else { 1.0 };
            p.line(cx - 4.5, cy - 2.0 * d, cx, cy + 2.5 * d, t.muted, 1.6, opacity);
            p.line(cx, cy + 2.5 * d, cx + 4.5, cy - 2.0 * d, t.muted, 1.6, opacity);
        }
        "RadioButton" => {
            let checked = n.get("checked").as_bool();
            let (cx, cy) = (r.x + 9.0, r.y + r.h / 2.0);
            if checked {
                p.circle(
                    cx,
                    cy,
                    8.25,
                    Some(t.surface),
                    Some((if hovered { t.primary_hover } else { t.primary }, 1.5)),
                    opacity,
                );
                p.circle(cx, cy, 4.5, Some(t.primary), None, opacity);
            } else {
                p.circle(
                    cx,
                    cy,
                    8.25,
                    Some(t.surface),
                    Some((if hovered { t.primary } else { t.border }, 1.5)),
                    opacity,
                );
            }
            let lh = text::line_height(font_size(n));
            p.text(n, r.x + 26.0, r.y + ((r.h - lh) / 2.0).round(), None, t.text, opacity);
        }
        "Switch" => {
            let on = n.get("checked").as_bool();
            let track = Rect { x: r.x, y: r.y + (r.h - 20.0) / 2.0, w: 36.0, h: 20.0 };
            let off = if t.outlined { t.border } else { crate::theme::mix(t.border, t.background, 0.3) };
            p.fill_rect(track, 10.0, if on { if hovered { t.primary_hover } else { t.primary } } else { off }, opacity);
            let kx = if on { track.x + 26.0 } else { track.x + 10.0 };
            p.circle(kx, track.y + 10.0, 8.0, Some(0xffffffff), Some((0x00000022, 0.5)), opacity);
            let lh = text::line_height(font_size(n));
            p.text(n, r.x + 46.0, r.y + ((r.h - lh) / 2.0).round(), None, t.text, opacity);
        }
        "ProgressBar" => {
            let (min, max) = (n.real("min"), n.real("max"));
            let k = if max > min { ((n.real("value") - min) / (max - min)).clamp(0.0, 1.0) } else { 0.0 };
            let h = r.h.min(8.0);
            let track = Rect { x: r.x, y: r.y + (r.h - h) / 2.0, w: r.w, h };
            let bg = if t.outlined { t.border } else { crate::theme::mix(t.primary, t.background, 0.75) };
            p.fill_rect(track, h / 2.0, bg, opacity);
            if k > 0.0 {
                p.fill_rect(Rect { w: (track.w * k).max(h), ..track }, h / 2.0, t.primary, opacity);
            }
        }
        "TabView" => {
            let cur = n.get("currentIndex").as_int();
            p.fill_rect(Rect { x: r.x, y: r.y + TAB_HEADER - 1.0, w: r.w, h: 1.0 }, 0.0, t.border, opacity);
            let titles: Vec<String> =
                n.children().iter().filter(|c| c.kind() == "Tab").map(|c| c.text("title")).collect();
            let lh = text::line_height(font_size(n));
            for (i, (tab, title)) in tab_rects(n).into_iter().zip(titles).enumerate() {
                let selected = i as i64 == cur;
                let color = if selected { t.primary } else { t.muted };
                draw_plain(p, n, &title, tab.x + 16.0, tab.y + ((TAB_HEADER - lh) / 2.0).round(), color, opacity);
                if selected {
                    let line = Rect { x: tab.x + 8.0, y: tab.y + TAB_HEADER - 3.0, w: tab.w - 16.0, h: 3.0 };
                    p.fill_rect(line, 1.5, t.primary, opacity);
                }
            }
        }
        "Canvas" => {
            p.fill_rect(r, 0.0, n.color("color"), opacity);
            CANVAS.with(|c| *c.borrow_mut() = Some(Vec::new()));
            n.emit("draw", &[]);
            let cmds = CANVAS.with(|c| c.borrow_mut().take()).unwrap_or_default();
            let (mut fill, mut stroke) = (t.text, (t.text, 1.0));
            for cmd in cmds {
                match cmd {
                    DrawCmd::Fill(c) => fill = crate::theme::resolve_color(c),
                    DrawCmd::Stroke(c, w) => stroke = (crate::theme::resolve_color(c), w),
                    DrawCmd::Line(a, b, c, d) => {
                        p.line(r.x + a, r.y + b, r.x + c, r.y + d, stroke.0, stroke.1, opacity)
                    }
                    DrawCmd::Polyline(values, low, high) => {
                        let step = r.w / values.len().saturating_sub(1).max(1) as f32;
                        let span = if high > low { high - low } else { 1.0 };
                        let at = |i: usize| (r.x + step * i as f32, r.y + r.h * (1.0 - (values[i] - low) / span));
                        for i in 1..values.len() {
                            let ((x0, y0), (x1, y1)) = (at(i - 1), at(i));
                            if y0.is_finite() && y1.is_finite() {
                                p.line(x0, y0, x1, y1, stroke.0, stroke.1, opacity);
                            }
                        }
                    }
                    DrawCmd::Rect(x, y, w, h) => p.fill_rect(Rect { x: r.x + x, y: r.y + y, w, h }, 0.0, fill, opacity),
                    DrawCmd::Circle(x, y, rad) => p.circle(r.x + x, r.y + y, rad, Some(fill), None, opacity),
                }
            }
        }
        "Shader" if GPU_ACTIVE.with(|g| g.get()) => {
            let err = SHADER_ERRORS.with(|e| e.borrow().get(&n.text("source")).cloned());
            if let Some(err) = err {
                p.fill_rect(r, 6.0, 0x2b1111ff, opacity);
                let msg = format!("Shader error\n{err}");
                let mut y = r.y + 12.0;
                for line in msg.lines() {
                    draw_plain(p, n, line, r.x + 12.0, y, 0xffb4b4ff, opacity);
                    y += 20.0;
                }
                return;
            }
            #[cfg(feature = "gpu")]
            p.gpu_element(n, r, opacity);
        }
        "Viewport3D" if GPU_ACTIVE.with(|g| g.get()) => {
            #[cfg(feature = "gpu")]
            p.gpu_element(n, r, opacity);
        }
        "Viewport3D" | "Shader" => {
            p.fill_rect(r, 6.0, 0x111827ff, opacity);
            let msg = format!("{}: build with the `gpu` feature", n.kind());
            draw_plain(p, n, &msg, r.x + 12.0, r.y + 12.0, 0x9ca3afff, opacity);
        }
        _ => {}
    }
    // Keyboard focus ring for controls that don't already show focus inline (TextInput/TextArea
    // draw their own primary-colored border when focused).
    if n.get("focused").as_bool()
        && crate::node::focus_visible()
        && matches!(n.kind(), "Button" | "Checkbox" | "Switch" | "RadioButton" | "ComboBox")
    {
        let ring = Rect { x: r.x - 3.0, y: r.y - 3.0, w: r.w + 6.0, h: r.h + 6.0 };
        let radius = (t.radius + 3.0).min(ring.h / 2.0);
        p.stroke_rect(ring, radius, t.primary, 2.0, opacity * 0.9);
    }
    if n.def.layout != weft_schema::Layout::Leaf {
        let old = scrolls(n).then(|| {
            let clip = match p.clip {
                Some(c) => intersect(c, r),
                None => r,
            };
            p.set_clip(Some(clip))
        });
        // `clip: true` masks children to this element's (optionally rounded) bounds.
        let clip_old = n.get("clip").as_bool().then(|| {
            let radius = n.get("radius").as_px();
            let corner = |name: &str| {
                let v = n.get(name).as_px();
                if v < 0.0 { radius } else { v }
            };
            let corners = [
                corner("radius.topLeft"),
                corner("radius.topRight"),
                corner("radius.bottomRight"),
                corner("radius.bottomLeft"),
            ];
            p.push_rounded_clip(r, corners)
        });
        let kids = laid_children(n);
        let separators = n.kind() == "ListView" && n.get("separators").as_bool();
        let gap = if separators { n.px("spacing") } else { 0.0 };
        for (i, c) in kids.iter().enumerate() {
            // Checked here too: most rows of a long list are out of view.
            let ink = c.ink.get();
            if !c.has_lifecycle() && p.misses(Rect { h: ink.h + gap, ..ink }) {
                continue;
            }
            // Dialogs are drawn last, in the overlay pass, so they sit on top of everything.
            if c.kind() == "Dialog" {
                continue;
            }
            paint_node(p, c, opacity);
            if separators && i + 1 < kids.len() {
                let g = c.geom.get();
                p.fill_rect(Rect { x: g.x, y: g.y + g.h + gap / 2.0, w: g.w, h: 1.0 }, 0.0, t.border, opacity * 0.6);
            }
        }
        if let Some(old) = clip_old {
            p.restore_clip(old);
        }
        if let Some(old) = old {
            p.set_clip(old);
            let max = n.state.borrow().scroll_max;
            scroll_mark(p, r, n.px("scrollY"), max, opacity);
        }
    }
}

/// Thin scroll indicator on the right edge.
fn scroll_mark(p: &mut Painter, r: Rect, at: f32, max: f32, opacity: f32) {
    if max > 0.0 {
        let k = r.h / (r.h + max);
        let h = (r.h * k).max(24.0);
        let y = r.y + (r.h - h) * (at / max).clamp(0.0, 1.0);
        let muted = crate::theme::current().muted;
        p.fill_rect(Rect { x: r.x + r.w - 6.0, y, w: 4.0, h }, 2.0, muted, opacity * 0.5);
    }
}

pub(crate) fn intersect(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    Rect { x, y, w: ((a.x + a.w).min(b.x + b.w) - x).max(0.0), h: ((a.y + a.h).min(b.y + b.h) - y).max(0.0) }
}

/// Where the text of a `Text` starts, and the width it wraps to.
pub(crate) fn label_place(n: &NodeRc) -> (f32, f32, f32) {
    let r = n.geom.get();
    // Inset by the element's padding so text does not hug the top-left corner when the
    // author adds padding (taffy grows the box by the padding; the glyphs must follow).
    let pad = n.get("padding").as_px();
    let inner_w = (r.w - 2.0 * pad).max(0.0);
    let (tw, th) = {
        let mut st = n.state.borrow_mut();
        text::measure(text::layout(&mut st.text_cache, text_key(n, Some(inner_w))))
    };
    let x = match n.get("textAlign").as_str() {
        "center" => r.x + pad + (inner_w - tw) / 2.0,
        "end" => r.x + r.w - pad - tw,
        _ => r.x + pad,
    };
    // Center vertically in whatever height the box was given (padding or an explicit height).
    (x, r.y + ((r.h - th) / 2.0).max(pad), inner_w)
}

/// The highlight of what is selected in `n`, to be painted under its text.
fn paint_selection(p: &mut Painter, n: &NodeRc, (x, y): (f32, f32), width: f32, opacity: f32) {
    if n.state.borrow().sel_anchor.is_none() {
        return;
    }
    let Some((lo, hi)) = crate::ui::selection_range(n, &n.text("text")) else { return };
    let rects = {
        let mut st = n.state.borrow_mut();
        text::selection_rects(text::layout(&mut st.text_cache, text_key(n, Some(width))), lo, hi)
    };
    // The accent color at ~28% alpha.
    let color = (crate::theme::current().primary & 0xffffff00) | 0x48;
    for r in rects {
        p.fill_rect(Rect { x: x + r.x, y: y + r.y, ..r }, 2.0, color, opacity);
    }
}

/// How much of the text of a TextArea does not fit in it.
pub(crate) fn area_room(n: &NodeRc) -> f32 {
    let r = n.geom.get();
    let mut st = n.state.borrow_mut();
    let high = text::measure(text::layout(&mut st.text_cache, text_key(n, Some(r.w - 20.0)))).1;
    (high + 16.0 - r.h).max(0.0)
}

/// Where the text of a TextInput or TextArea starts, and the height of its lines.
pub(crate) fn text_place(n: &NodeRc) -> (f32, f32, f32) {
    let (r, lh) = (n.geom.get(), text::line_height(font_size(n)));
    if n.kind() == "TextArea" {
        let room = area_room(n);
        let mut st = n.state.borrow_mut();
        // The text may have become shorter.
        st.text_top = st.text_top.min(room);
        return (r.x + 10.0, r.y + 8.0 - st.text_top, lh);
    }
    (r.x + 10.0 - n.state.borrow().text_left, r.y + ((r.h - lh) / 2.0).round(), lh)
}

/// The caret of a TextInput or TextArea, in the window.
pub(crate) fn caret_rect(n: &NodeRc) -> Rect {
    let key = text_key(n, Some(n.geom.get().w - 20.0));
    let composed = crate::ime::of(n).map(|c| c.at.min(key.text.len()) + c.caret);
    let mut st = n.state.borrow_mut();
    let caret = composed.unwrap_or(st.caret).min(key.text.len());
    let c = text::layout(&mut st.text_cache, key);
    let ((cx, cy), wide) = (text::caret_pos(c, caret), text::measure(c).0);
    if n.kind() == "TextInput" {
        // The caret is always in sight.
        let w = (n.geom.get().w - 20.0).max(0.0);
        st.text_left = st.text_left.min((wide - w).max(0.0)).max(cx - w).min(cx);
    } else if st.caret_seen.replace(caret) != Some(caret) {
        let lh = text::line_height(font_size(n));
        st.text_top = st.text_top.max(cy + lh + 16.0 - n.geom.get().h).min(cy);
    }
    drop(st);
    let (x, y, lh) = text_place(n);
    Rect { x: x + cx, y: y + cy + 2.0, w: 1.5, h: lh - 4.0 }
}

/// The line under what an input method is composing.
fn paint_composed(p: &mut Painter, n: &NodeRc, color: u32, opacity: f32) {
    let Some(c) = crate::ime::of(n) else { return };
    let rects = {
        let mut st = n.state.borrow_mut();
        let cache = text::layout(&mut st.text_cache, text_key(n, Some(n.geom.get().w - 20.0)));
        text::selection_rects(cache, c.at, c.at + c.text.len())
    };
    let (x, y, lh) = text_place(n);
    for r in rects {
        p.fill_rect(Rect { x: x + r.x, y: y + r.y + lh - 2.0, w: r.w, h: 1.0 }, 0.0, color, opacity);
    }
}

pub(crate) fn draw_plain(p: &mut Painter, n: &NodeRc, s: &str, x: f32, y: f32, color: u32, opacity: f32) {
    // Shape a one-off string with the node's font settings.
    let mut key = text_key(n, None);
    key.text = s.to_string();
    key.size *= p.scale;
    let mut cache = None;
    let c = text::layout(&mut cache, key);
    p.buffer(&mut c.buffer, x, y, color, opacity);
}

fn paint_image(p: &mut Painter, n: &NodeRc, r: Rect, opacity: f32) {
    let src = n.text("source");
    let mut st = n.state.borrow_mut();
    if st.image.as_ref().is_none_or(|(s, _)| *s != src) {
        st.image = Some((src.clone(), crate::svg::load_raster(&src).map(Rc::new)));
    }
    let Some((_, Some(img))) = &st.image else {
        drop(st);
        p.fill_rect(r, 4.0, 0xe5e7ebff, opacity);
        return;
    };
    let (iw, ih) = (img.width() as f32, img.height() as f32);
    let (sx, sy) = (r.w / iw, r.h / ih);
    let (sx, sy) = match n.get("fit").as_str() {
        "fill" => (sx, sy),
        "cover" => (sx.max(sy), sx.max(sy)),
        "none" => (1.0, 1.0),
        _ => (sx.min(sy), sx.min(sy)),
    };
    let (dw, dh) = (iw * sx, ih * sy);
    let (dx, dy) = (r.x + (r.w - dw) / 2.0, r.y + (r.h - dh) / 2.0);
    let paint = PixmapPaint { opacity, quality: tiny_skia::FilterQuality::Bilinear, ..PixmapPaint::default() };
    let tf = Transform::from_row(sx * p.scale, 0.0, 0.0, sy * p.scale, dx * p.scale, dy * p.scale);
    let tf = p.shift().pre_concat(tf);
    // `radius` rounds the thumbnail by clipping to a rounded-rect mask over the element box.
    let radius = n.get("radius").as_px();
    let corner = |name: &str| {
        let v = n.get(name).as_px();
        if v < 0.0 { radius } else { v }
    };
    let corners = [
        corner("radius.topLeft"),
        corner("radius.topRight"),
        corner("radius.bottomRight"),
        corner("radius.bottomLeft"),
    ];
    let box_ = Rect { x: dx, y: dy, w: dw, h: dh };
    #[cfg(feature = "gpu")]
    if p.scene.is_some() {
        let old = corners.iter().any(|&c| c > 0.0).then(|| p.push_rounded_clip(r, corners));
        let at = [dx, dy, dw, dh].map(|v| v * p.scale);
        p.gpu_picture(img, key((10, Rc::as_ptr(img))), at, opacity, |add| add(img));
        if let Some(old) = old {
            p.restore_clip(old);
        }
        return;
    }
    if p.record(box_, 1.0, (10, &src, bits(box_), bits(r), corners.map(f32::to_bits), opacity.to_bits())) {
        return;
    }
    p.make_mask();
    let rounded_mask = if corners.iter().any(|&c| c > 0.0) {
        rounded4(r, corners).and_then(|path| {
            let (w, h) = (p.pm.width(), p.pm.height());
            match &p.mask {
                Some(m) => {
                    let mut m = m.clone();
                    m.intersect_path(&path, FillRule::Winding, true, p.tf());
                    Some(m)
                }
                None => {
                    let mut m = Mask::new(w, h)?;
                    m.fill_path(&path, FillRule::Winding, true, p.tf());
                    Some(m)
                }
            }
        })
    } else {
        None
    };
    let mask = rounded_mask.as_ref().or(p.mask.as_ref());
    p.pm.draw_pixmap(0, 0, (**img).as_ref(), &paint, tf, mask);
}

/// The parsed picture of a Svg, Icon or Image(.svg) node (cached until source or color change).
pub fn svg_of(n: &NodeRc) -> Option<std::rc::Rc<crate::svg::Svg>> {
    let color = match n.peek("color").map(|v| crate::theme::resolve_color(v.as_color())) {
        Some(c) if c != DEFAULT_TEXT => c,
        _ => crate::theme::current().text,
    };
    let key = format!("{color:08x}{}{}", n.text("name"), n.text("source"));
    let mut st = n.state.borrow_mut();
    if st.svg.as_ref().is_none_or(|(k, _)| *k != key) {
        let (text, dir) = if n.kind() == "Icon" {
            (weft_schema::icon_svg(&n.text("name")).unwrap_or_default(), None)
        } else {
            let src = n.text("source");
            if src.trim_start().starts_with('<') {
                (src, None)
            } else {
                let dir = std::path::Path::new(&src).parent().map(|d| d.to_path_buf());
                (crate::svg::read(&src).and_then(|b| String::from_utf8(b).ok()).unwrap_or_default(), dir)
            }
        };
        let parsed = crate::svg::Svg::parse(&text, color, dir.as_deref()).ok().map(std::rc::Rc::new);
        st.svg = Some((key, parsed));
    }
    st.svg.as_ref().and_then(|(_, s)| s.clone())
}

fn paint_svg(p: &mut Painter, n: &NodeRc, r: Rect, opacity: f32) {
    let Some(svg) = svg_of(n) else {
        if n.kind() != "Icon" {
            p.fill_rect(r, 4.0, 0xe5e7eb80, opacity);
        }
        return;
    };
    let (iw, ih) = svg.size();
    if iw <= 0.0 || ih <= 0.0 || r.w <= 0.0 || r.h <= 0.0 {
        return;
    }
    let (sx, sy) = (r.w / iw, r.h / ih);
    let fit = if n.kind() == "Icon" { "contain".to_string() } else { n.get("fit").as_str().to_string() };
    let (sx, sy) = match fit.as_str() {
        "fill" => (sx, sy),
        "cover" => (sx.max(sy), sx.max(sy)),
        "none" => (1.0, 1.0),
        _ => (sx.min(sy), sx.min(sy)),
    };
    let s = p.scale;
    let (dw, dh) = (iw * sx, ih * sy);
    let (dx, dy) = (r.x + (r.w - dw) / 2.0, r.y + (r.h - dh) / 2.0);
    let box_ = Rect { x: dx, y: dy, w: dw, h: dh };
    if p.ops.is_some() {
        let name = n.state.borrow().svg.as_ref().map(|(k, _)| key(k));
        p.record(box_, 1.0, (11, name, bits(box_), opacity.to_bits()));
        return;
    }
    // Rasterize at device resolution (stays sharp at any scale), then composite.
    let (pw, ph) = ((dw * s).ceil().max(1.0) as u32, (dh * s).ceil().max(1.0) as u32);
    #[cfg(feature = "gpu")]
    if p.scene.is_some() {
        // Icons of one name and color look alike.
        let icon = (n.kind() == "Icon").then(|| n.state.borrow().svg.as_ref().map(|(k, _)| key(k)));
        let id = key((11, icon, icon.is_none().then_some(Rc::as_ptr(&svg)), pw, ph));
        let at = [(dx * s).round(), (dy * s).round(), pw as f32, ph as f32];
        return p.gpu_picture(&svg, id, at, opacity, |add| {
            // Enlarged to the box when shown.
            const MOST: u32 = 8192;
            let (w, h) = (pw.min(MOST), ph.min(MOST));
            if let Some(mut pm) = Pixmap::new(w, h) {
                let (kx, ky) = (w as f32 / pw as f32, h as f32 / ph as f32);
                svg.render(&mut pm, sx * s * kx, sy * s * ky, 0.0, 0.0);
                add(&pm);
            }
        });
    }
    let paint = PixmapPaint { opacity, ..PixmapPaint::default() };
    let mut tf = p.shift().pre_concat(Transform::from_translate((dx * s).round(), (dy * s).round()));
    let (mut w, mut h, mut at) = (pw, ph, (0.0, 0.0));
    if pw as u64 * ph as u64 > 1 << 24 {
        // Many screens large: only the part in view.
        (w, h) = (p.pm.width(), p.pm.height());
        at = (tf.tx, tf.ty);
        tf = Transform::identity();
    }
    let Some(mut tmp) = Pixmap::new(w, h) else { return };
    svg.render(&mut tmp, sx * s, sy * s, at.0, at.1);
    p.make_mask();
    p.pm.draw_pixmap(0, 0, tmp.as_ref(), &paint, tf, p.mask.as_ref());
}
