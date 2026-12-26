//! Text shaping and drawing (cosmic-text) with an embedded font (Inter, Latin + Cyrillic). Letters
//! that it lacks come from the fonts of the system, which are looked for when first needed.

use crate::clock::Instant;
use crate::damage::Area;
use crate::node::Rect;
use cosmic_text::{
    Attrs, Buffer, Fallback, Family, FontSystem, LayoutGlyph, Metrics, PlatformFallback, Shaping, Style, SwashCache,
    SwashContent, Weight, Wrap, fontdb,
};
use std::cell::RefCell;
use std::sync::{Arc, LazyLock};
use std::time::Duration;
use unicode_script::Script;
use unicode_segmentation::UnicodeSegmentation;

static REGULAR: &[u8] = include_bytes!("../fonts/Inter-Regular.otf");
/// Latin, Cyrillic, arrows and box drawing of JetBrains Mono, for `CodeEditor` and `font.mono`.
static MONO: &[u8] = include_bytes!("../fonts/JetBrainsMono-Regular.ttf");
static BOLD: &[u8] = include_bytes!("../fonts/Inter-Bold.otf");

pub struct Fonts {
    pub system: FontSystem,
    pub swash: SwashCache,
    /// Bytes of the glyphs that `swash` keeps.
    drawn: usize,
    /// The fonts of the system are in `system` too.
    #[cfg(not(browser))]
    with_system: bool,
    #[cfg(browser)]
    page: crate::page_font::PageFont,
}

impl Fonts {
    /// Set the text with `f` and shape it, with the letters that the page has to draw.
    #[cfg(browser)]
    pub fn shape(&mut self, buffer: &mut Buffer, f: impl Fn(&mut Buffer)) {
        f(buffer);
        let inter = self.system.db().faces().next().map(|f| (f.id, f.weight));
        if let Some(font) = inter.and_then(|(id, weight)| self.system.get_font(id, weight)) {
            let map = font.as_swash().charmap();
            for line in &buffer.lines {
                self.page.learn(&mut self.system, line.text(), |c| map.map(c) != 0);
            }
        }
        buffer.shape_until_scroll(&mut self.system, false);
    }

    /// Shape with `f`; if a letter is in none of the built-in fonts, find the system's and repeat.
    #[cfg(not(browser))]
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

const MOST_DRAWN: usize = 32 << 20;

/// Is a paragraph of it broken into so many lines that the font system has to be renewed?
fn is_long(buffer: &Buffer) -> bool {
    buffer.lines.iter().any(|l| l.layout_opt().is_some_and(|l| l.len() > 1000))
}

impl Fonts {
    /// cosmic-text keeps a line of scratch for every line of the longest paragraph so far, and moves them
    /// all with each text that follows: after a huge one everything would stay slow.
    fn renew(&mut self) {
        let empty = system(String::new(), fontdb::Database::new());
        let (locale, db) = std::mem::replace(&mut self.system, empty).into_locale_and_db();
        self.system = system(locale, db);
    }
}

/// Where to look first for a letter that the built-in fonts lack.
struct SystemFonts;

impl Fallback for SystemFonts {
    fn common_fallback(&self) -> &'static [&'static str] {
        // Emoji in color; the usual lists have fonts with black ones before them.
        static NAMES: LazyLock<Vec<&str>> = LazyLock::new(|| {
            let color = [
                #[cfg(any(browser, test))]
                crate::page_font::FAMILY,
                "Noto Color Emoji",
                "Apple Color Emoji",
                "Segoe UI Emoji",
            ];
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

pub(crate) fn system(locale: String, db: fontdb::Database) -> FontSystem {
    FontSystem::new_with_locale_and_db_and_fallback(locale, db, SystemFonts)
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
            Fonts {
                system: system(locale, db),
                swash: SwashCache::new(),
                drawn: 0,
                #[cfg(not(browser))]
                with_system: false,
                #[cfg(browser)]
                page: Default::default(),
            }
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
    /// How much of the text is shown, in bytes: less than all of it when `max_lines` cuts it.
    pub shown: usize,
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
            let mut shown = key.text.len();
            let long = is_long(&buffer);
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
                    shown = key.text[..cuts[lo]].trim_end().len();
                    let s = format!("{}…", &key.text[..shown]);
                    f.shape(&mut buffer, |b| b.set_text(&s, &a, Shaping::Advanced, None));
                }
            }
            if long {
                f.renew();
            }
            *cache = Some(TextCache { key, shown, buffer });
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

/// The bytes `lo..hi` on the screen: a box on each line, in logical pixels from the start of the text.
pub fn selection_rects(c: &TextCache, lo: usize, hi: usize) -> Vec<Rect> {
    let mut rects = Vec::new();
    let (mut line, mut start) = (0, 0);
    for run in c.buffer.layout_runs() {
        // Glyphs count from the start of their line.
        if run.line_i != line {
            start += line_start(&c.key.text[start..], run.line_i - line);
            line = run.line_i;
        }
        let mut x0: Option<f32> = None;
        let mut x1 = 0.0f32;
        for g in run.glyphs {
            if start + g.start < hi && start + g.end > lo {
                x0 = Some(x0.map_or(g.x, |v: f32| v.min(g.x)));
                x1 = x1.max(g.x + g.w);
            }
        }
        if let Some(x0) = x0 {
            rects.push(Rect { x: x0, y: run.line_top, w: x1 - x0, h: run.line_height });
        }
    }
    rects
}

/// Byte index closest to x (single line).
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
                #[cfg(browser)]
                if let Some(i) = f.page.draw(g.font_id, g.glyph_id, g.font_size) {
                    let ink = if i.color { Ink::Picture(&i.data) } else { Ink::Mask(&i.data, color) };
                    let (x, y) = (p.x + i.left, p.y - i.top);
                    put(ink, Area { x0: x, y0: y, x1: x + i.w, y1: y + i.h });
                    continue;
                }
                let known = f.swash.image_cache.len();
                if let Some(i) = f.swash.get_image(&mut f.system, p.cache_key) {
                    let ink = match i.content {
                        SwashContent::Mask => Ink::Mask(&i.data, color),
                        SwashContent::Color => Ink::Picture(&i.data),
                        SwashContent::SubpixelMask => continue, // never asked for
                    };
                    let (x, y) = (p.x + i.placement.left, p.y - i.placement.top);
                    let (w, h) = (i.placement.width as i32, i.placement.height as i32);
                    put(ink, Area { x0: x, y0: y, x1: x + w, y1: y + h });
                    let size = i.data.len();
                    if f.swash.image_cache.len() > known {
                        f.drawn += size;
                    }
                }
            }
        }
        // A size that changes all the time would fill the memory with letters of every size.
        if f.drawn > MOST_DRAWN {
            f.swash.image_cache.clear();
            f.drawn = 0;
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
        for (i, g) in run.glyphs.iter().enumerate() {
            if g.start >= col {
                // The space that a line is broken at has no glyph: before it is the end of that line.
                let broken = last.filter(|_| i == 0 && g.start > col);
                return broken.unwrap_or((g.x, run.line_top));
            }
            last = Some((g.x + g.w, run.line_top));
        }
        if last.is_none() {
            last = Some((0.0, run.line_top));
        }
    }
    last.unwrap_or((0.0, line as f32 * line_height(c.key.size)))
}

/// Byte index closest to (x, y), for multi-line and wrapped text; within what is shown.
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
    // Past the ellipsis.
    best.min(c.shown)
}

/// Where the visual line with the caret before byte `index` starts and ends. A wrapped line ends
/// before the space it is broken at, because the caret after that is on the next line.
pub(crate) fn line_ends(c: &TextCache, index: usize) -> (usize, usize) {
    let text = &c.key.text;
    let (from, to) = paragraph(text, index);
    let line = text[..from].matches('\n').count();
    let start = |glyphs: &[LayoutGlyph]| from + glyphs.iter().map(|g| g.start).min().unwrap_or(0);
    let mut runs = c.buffer.layout_runs().filter(|r| r.line_i == line).peekable();
    let mut first = from;
    while let Some(run) = runs.next() {
        first = start(run.glyphs).min(c.shown);
        let Some(next) = runs.peek().map(|r| start(r.glyphs)).filter(|n| index < *n && *n <= c.shown) else {
            continue;
        };
        let end = first + text[first..next].trim_end().len();
        return (first, if end < next { end.max(index) } else { sign_before(text, next) });
    }
    (first, to.min(c.shown).max(index))
}

/// The byte one line above or below the caret; from the first line the start, from the last the end.
pub(crate) fn line_beside(c: &TextCache, index: usize, up: bool) -> usize {
    let (x, y) = caret_pos(c, index);
    let h = c.buffer.metrics().line_height;
    let y = if up { y - h / 2.0 } else { y + h * 1.5 };
    if y < 0.0 { 0 } else { hit_pos(c, x, y) }
}

/// The start of the sign before byte `at`. By whole signs: a letter with its accents, an emoji of
/// several parts.
pub(crate) fn sign_before(s: &str, at: usize) -> usize {
    s[..at].grapheme_indices(true).next_back().map_or(0, |(i, _)| i)
}

/// The end of the sign after byte `at`.
pub(crate) fn sign_after(s: &str, at: usize) -> usize {
    at + s[at..].graphemes(true).next().map_or(0, str::len)
}

pub(crate) fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The word around byte `at`; empty between other signs.
pub(crate) fn word(s: &str, at: usize) -> (usize, usize) {
    let after = s[at..].trim_start_matches(is_word);
    (s[..at].trim_end_matches(is_word).len(), s.len() - after.len())
}

fn is_mark(c: char) -> bool {
    !is_word(c) && !c.is_whitespace()
}

/// The start of the word, or of the marks, before byte `at`.
pub(crate) fn word_left(s: &str, at: usize) -> usize {
    let s = s[..at].trim_end();
    if s.ends_with(is_word) { s.trim_end_matches(is_word).len() } else { s.trim_end_matches(is_mark).len() }
}

/// The start of what comes after the word, or the marks, at byte `at`.
pub(crate) fn word_right(s: &str, at: usize) -> usize {
    let rest = &s[at..];
    let rest =
        if rest.starts_with(is_word) { rest.trim_start_matches(is_word) } else { rest.trim_start_matches(is_mark) };
    s.len() - rest.trim_start().len()
}

/// The line around byte `at`, between line feeds.
pub(crate) fn paragraph(s: &str, at: usize) -> (usize, usize) {
    // A long text is shown cut.
    let at = s.floor_char_boundary(at);
    (s[..at].rfind('\n').map_or(0, |i| i + 1), s[at..].find('\n').map_or(s.len(), |i| at + i))
}

/// Counts presses of the mouse that follow each other at one place.
pub(crate) struct Clicks<P>(Option<(Instant, P, u8)>);

impl<P> Default for Clicks<P> {
    fn default() -> Self {
        Clicks(None)
    }
}

impl<P: PartialEq> Clicks<P> {
    /// One more press: 1, 2 (a word), 3 (a line, all of the text), then 1 again.
    pub fn press(&mut self, p: P) -> u8 {
        let now = Instant::now();
        let times = match &self.0 {
            Some((t, q, k)) if *q == p && now - *t < Duration::from_millis(400) => k % 3 + 1,
            _ => 1,
        };
        self.0 = Some((now, p, times));
        times
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_of_every_size_do_not_fill_the_memory() {
        for size in 0..150 {
            let key = TextKey { text: "WMOQ@".into(), size: 850.0 + size as f32, ..TextKey::default() };
            draw(&mut layout(&mut None, key).buffer, 0xff, |_, _| {});
        }
        let kept = with_fonts(|f| f.swash.image_cache.values().flatten().map(|i| i.data.len()).sum::<usize>());
        assert!(kept <= MOST_DRAWN, "{kept}");
    }

    /// Letters of the new Uzbek alphabet come from the built-in fonts, not from the system.
    #[test]
    fn uzbek_letters_are_built_in() {
        let mut db = fontdb::Database::new();
        for data in [REGULAR, BOLD, MONO] {
            let ids = db.load_font_source(fontdb::Source::Binary(Arc::new(data)));
            let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), std::mem::take(&mut db));
            let weight = fonts.db().face(ids[0]).unwrap().weight;
            let font = fonts.get_font(ids[0], weight).unwrap();
            for c in "ŞşÇçÖöĞğ".chars() {
                assert_ne!(font.as_swash().charmap().map(c), 0, "no {c}");
            }
        }
    }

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
