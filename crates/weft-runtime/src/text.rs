//! Text shaping and drawing (cosmic-text) with an embedded font (Inter, Latin + Cyrillic). Letters
//! that it lacks come from the fonts of the system, which are looked for when first needed.

use crate::damage::Area;
use cosmic_text::{
    Attrs, Buffer, Fallback, Family, FontSystem, Metrics, PlatformFallback, Shaping, Style, SwashCache, SwashContent,
    Weight, Wrap, fontdb,
};
use std::cell::RefCell;
use std::sync::{Arc, LazyLock};
use unicode_script::Script;

static REGULAR: &[u8] = include_bytes!("../fonts/Inter-Regular.otf");
/// Latin, Cyrillic, arrows and box drawing of JetBrains Mono, for `CodeEditor` and `font.mono`.
static MONO: &[u8] = include_bytes!("../fonts/JetBrainsMono-Regular.ttf");
static BOLD: &[u8] = include_bytes!("../fonts/Inter-Bold.otf");

pub struct Fonts {
    pub system: FontSystem,
    pub swash: SwashCache,
    /// The fonts of the system are in `system` too.
    with_system: bool,
}

impl Fonts {
    /// Shape with `f`; if a letter is in none of the built-in fonts, find the system's and repeat.
    pub fn shape(&mut self, buffer: &mut Buffer, f: impl Fn(&mut Buffer)) {
        f(buffer);
        buffer.shape_until_scroll(&mut self.system, false);
        let missing = |b: &Buffer| b.layout_runs().any(|r| r.glyphs.iter().any(|g| g.glyph_id == 0));
        if !self.with_system && missing(buffer) {
            self.with_system = true;
            self.system.db_mut().load_system_fonts();
            f(buffer);
            buffer.shape_until_scroll(&mut self.system, false);
        }
    }
}

/// Where to look first for a letter that the built-in fonts lack.
struct SystemFonts;

impl Fallback for SystemFonts {
    fn common_fallback(&self) -> &'static [&'static str] {
        // Emoji in color; the usual lists have fonts with black ones before them.
        static NAMES: LazyLock<Vec<&str>> = LazyLock::new(|| {
            let color = ["Noto Color Emoji", "Apple Color Emoji", "Segoe UI Emoji"];
            color.iter().chain(PlatformFallback.common_fallback()).copied().collect()
        });
        &NAMES
    }
    fn forbidden_fallback(&self) -> &'static [&'static str] {
        PlatformFallback.forbidden_fallback()
    }
    fn script_fallback(&self, script: Script, locale: &str) -> &'static [&'static str] {
        PlatformFallback.script_fallback(script, locale)
    }
}

thread_local! {
    static FONTS: RefCell<Option<Fonts>> = const { RefCell::new(None) };
}

/// Run `f` with the shared font system (created on first use).
pub fn with_fonts<R>(f: impl FnOnce(&mut Fonts) -> R) -> R {
    FONTS.with(|cell| {
        let mut slot = cell.borrow_mut();
        let fonts = slot.get_or_insert_with(|| {
            let mut db = fontdb::Database::new();
            db.load_font_source(fontdb::Source::Binary(Arc::new(REGULAR)));
            db.load_font_source(fontdb::Source::Binary(Arc::new(BOLD)));
            db.load_font_source(fontdb::Source::Binary(Arc::new(MONO)));
            db.set_sans_serif_family("Inter");
            // The language of the system decides between Chinese, Japanese and Korean forms.
            let locale = sys_locale::get_locale().unwrap_or("en-US".into());
            let system = FontSystem::new_with_locale_and_db_and_fallback(locale, db, SystemFonts);
            Fonts { system, swash: SwashCache::new(), with_system: false }
        });
        f(fonts)
    })
}

#[derive(Clone, Default, PartialEq)]
pub struct TextKey {
    pub text: String,
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
    /// Letters of one width (JetBrains Mono); it has no bold.
    pub mono: bool,
    pub width: Option<f32>,
    pub wrap: bool,
    /// Extra space between letters, in logical pixels (0 = default).
    pub letter_spacing: f32,
    /// Line height in logical pixels (0 = size-derived default).
    pub line_height: f32,
    /// Clamp to at most this many visual lines, truncating with an ellipsis (0 = no limit).
    pub max_lines: u32,
}

pub struct TextCache {
    pub key: TextKey,
    pub buffer: Buffer,
}

pub fn line_height(size: f32) -> f32 {
    (size * 1.3).ceil()
}

fn attrs(key: &TextKey) -> Attrs<'static> {
    let TextKey { bold, italic, mono, letter_spacing, size, .. } = *key;
    let mut a = Attrs::new().family(Family::Name(if mono { "JetBrains Mono" } else { "Inter" }));
    if bold && !mono {
        a = a.weight(Weight::BOLD);
    }
    if italic {
        a = a.style(Style::Italic);
    }
    // cosmic-text's letter_spacing is added to each glyph's advance in em units (it is later
    // multiplied by the font size), so divide the pixel value by the size to get pixels on screen.
    if letter_spacing != 0.0 && size > 0.0 {
        a = a.letter_spacing(letter_spacing / size);
    }
    a
}

/// Shaped text for `key`, reusing `cache` when the key did not change.
pub fn layout(cache: &mut Option<TextCache>, key: TextKey) -> &mut TextCache {
    let fresh = cache.as_ref().is_none_or(|c| c.key != key);
    if fresh {
        with_fonts(|f| {
            let lh = if key.line_height > 0.0 { key.line_height } else { line_height(key.size) };
            let mut buffer = Buffer::new(&mut f.system, Metrics::new(key.size, lh));
            buffer.set_wrap(if key.wrap { Wrap::WordOrGlyph } else { Wrap::None });
            buffer.set_size(key.width, None);
            let a = attrs(&key);
            f.shape(&mut buffer, |b| b.set_text(&key.text, &a, Shaping::Advanced, None));
            // `maxLines`: if the text overflows the line budget, truncate it and append an ellipsis.
            if key.max_lines > 0 {
                let max = key.max_lines as usize;
                if buffer.layout_runs().count() > max {
                    // Character boundary offsets, so slices never split a codepoint.
                    let mut cuts: Vec<usize> = key.text.char_indices().map(|(i, _)| i).collect();
                    cuts.push(key.text.len());
                    let fits = |buffer: &mut Buffer, system: &mut FontSystem, k: usize| -> bool {
                        let s = format!("{}…", key.text[..cuts[k]].trim_end());
                        buffer.set_text(&s, &a, Shaping::Advanced, None);
                        buffer.shape_until_scroll(system, false);
                        buffer.layout_runs().count() <= max
                    };
                    // Largest prefix length (in chars) whose text + "…" still fits in `max` lines.
                    let (mut lo, mut hi) = (0usize, cuts.len() - 1);
                    while lo < hi {
                        let mid = (lo + hi).div_ceil(2);
                        if fits(&mut buffer, &mut f.system, mid) {
                            lo = mid;
                        } else {
                            hi = mid - 1;
                        }
                    }
                    let s = format!("{}…", key.text[..cuts[lo]].trim_end());
                    buffer.set_text(&s, &a, Shaping::Advanced, None);
                    buffer.shape_until_scroll(&mut f.system, false);
                }
            }
            *cache = Some(TextCache { key, buffer });
        });
    }
    cache.as_mut().unwrap()
}

/// Size of laid-out text (width of the widest line, total height).
pub fn measure(c: &TextCache) -> (f32, f32) {
    let mut w: f32 = 0.0;
    let mut h: f32 = 0.0;
    for run in c.buffer.layout_runs() {
        w = w.max(run.line_w);
        h = h.max(run.line_top + run.line_height);
    }
    if h == 0.0 {
        h = line_height(c.key.size);
    }
    (w.ceil(), h.ceil())
}

/// x offset of the caret placed before byte `index` (single line).
pub fn caret_x(c: &TextCache, index: usize) -> f32 {
    let mut x = 0.0;
    for run in c.buffer.layout_runs() {
        for g in run.glyphs {
            if g.start >= index {
                return g.x;
            }
            x = g.x + g.w;
        }
    }
    x
}

/// Byte index closest to x (single line).
/// Per-visual-line highlight spans for the byte range `[lo, hi)`: `(x0, x1, top_y)` in logical
/// pixels relative to the text origin. Used to paint a multi-line selection.
pub fn selection_rects(c: &TextCache, lo: usize, hi: usize) -> Vec<(f32, f32, f32)> {
    let mut rects = Vec::new();
    for run in c.buffer.layout_runs() {
        let mut x0: Option<f32> = None;
        let mut x1 = 0.0f32;
        for g in run.glyphs {
            if g.start < hi && g.end > lo {
                x0 = Some(x0.map_or(g.x, |v: f32| v.min(g.x)));
                x1 = x1.max(g.x + g.w);
            }
        }
        if let Some(x0) = x0 {
            rects.push((x0, x1, run.line_top));
        }
    }
    rects
}

pub fn hit_index(c: &TextCache, x: f32) -> usize {
    for run in c.buffer.layout_runs() {
        for g in run.glyphs {
            if x < g.x + g.w / 2.0 {
                return g.start;
            }
        }
    }
    c.key.text.len()
}

/// How a glyph looks.
pub(crate) enum Ink<'a> {
    /// Coverage and the color to fill it with.
    Mask(&'a [u8], u32),
    /// A picture of its own (emoji), RGBA.
    Picture(&'a [u8]),
}

/// Draw text: `put` receives each glyph and its place relative to the text.
pub(crate) fn draw(buffer: &mut Buffer, color: u32, mut put: impl FnMut(Ink, Area)) {
    with_fonts(|f| {
        buffer.shape_until_scroll(&mut f.system, false);
        for run in buffer.layout_runs() {
            for g in run.glyphs {
                let p = g.physical((0.0, run.line_y), 1.0);
                // `Color` is ARGB.
                let color = g.color_opt.map_or(color, |c| c.0.rotate_left(8));
                if let Some(i) = f.swash.get_image(&mut f.system, p.cache_key) {
                    let ink = match i.content {
                        SwashContent::Mask => Ink::Mask(&i.data, color),
                        SwashContent::Color => Ink::Picture(&i.data),
                        SwashContent::SubpixelMask => continue, // never asked for
                    };
                    let (x, y) = (p.x + i.placement.left, p.y - i.placement.top);
                    let (w, h) = (i.placement.width as i32, i.placement.height as i32);
                    put(ink, Area { x0: x, y0: y, x1: x + w, y1: y + h });
                }
            }
        }
    });
}

/// Byte offset where line `line` (split at '\n') starts in `text`.
fn line_start(text: &str, line: usize) -> usize {
    if line == 0 {
        return 0;
    }
    text.match_indices('\n').nth(line - 1).map_or(text.len(), |(i, _)| i + 1)
}

/// Caret position (x, top of line) before byte `index`, for multi-line and wrapped text.
pub fn caret_pos(c: &TextCache, index: usize) -> (f32, f32) {
    let text = &c.key.text;
    // The program may have changed the text under the caret.
    let index = text.floor_char_boundary(index);
    let line = text[..index].matches('\n').count();
    let col = index - line_start(text, line);
    let mut last = None;
    for run in c.buffer.layout_runs().filter(|r| r.line_i == line) {
        for g in run.glyphs {
            if g.start >= col {
                return (g.x, run.line_top);
            }
            last = Some((g.x + g.w, run.line_top));
        }
        if last.is_none() {
            last = Some((0.0, run.line_top));
        }
    }
    last.unwrap_or((0.0, line as f32 * line_height(c.key.size)))
}

/// Byte index closest to (x, y), for multi-line and wrapped text.
pub fn hit_pos(c: &TextCache, x: f32, y: f32) -> usize {
    let text = &c.key.text;
    let mut best = text.len();
    for run in c.buffer.layout_runs() {
        if y >= run.line_top + run.line_height {
            continue;
        }
        let start = line_start(text, run.line_i);
        for g in run.glyphs {
            if x < g.x + g.w / 2.0 {
                return start + g.start;
            }
        }
        best = start + run.glyphs.last().map_or(0, |g| g.end);
        break;
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_systems_fonts_are_read_only_when_needed() {
        let key = |text: &str| TextKey { text: text.into(), size: 14.0, ..TextKey::default() };
        let read = || with_fonts(|f| f.with_system);
        layout(&mut None, key("Salom, привет! \"№\" → 1\n2"));
        assert!(!read());
        layout(&mut None, key("你好"));
        assert!(read());
    }
}
