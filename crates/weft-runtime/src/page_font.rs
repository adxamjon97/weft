//! Letters that the built-in fonts lack, on a page. The page has no fonts to read, but its browser
//! can draw any text, emoji too. So such letters get a font made here: it knows only their widths,
//! which is enough to lay text out, and the browser draws them when they are painted.
//!
//! One glyph stands for one unit of text: a letter with its marks, a whole emoji, or a word of a
//! script whose letters join, such as Arabic. The font puts a unit together with the `ccmp` feature.

use cosmic_text::{FontSystem, fontdb};
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use unicode_script::{Script, UnicodeScript};
use unicode_segmentation::UnicodeSegmentation;

/// The name of the font.
pub(crate) const FAMILY: &str = "Weft Page";
/// Units of a font are for `EM` wide letters. The rest is as in Inter, so lines do not move.
const EM: u16 = 2048;
const ASCENT: i16 = 1984;
const DESCENT: i16 = -494;
/// Offsets inside a font have 16 bits; past this many bytes of units a new font is begun.
const FULL: usize = 50_000;

#[cfg_attr(not(browser), allow(dead_code))]
/// How the browser drew a unit; `left` and `top` are from the start of the baseline.
#[derive(Clone, Default)]
pub(crate) struct Drawn {
    pub left: i32,
    pub top: i32,
    pub w: i32,
    pub h: i32,
    /// RGBA if `color`, otherwise coverage.
    pub color: bool,
    pub data: Vec<u8>,
}

/// The units of one font; the number of a glyph is its place + 1.
#[derive(Clone, Default)]
struct Units {
    all: Vec<String>,
    known: HashMap<String, u16>,
    /// Bytes that the units of several letters take.
    size: usize,
}

type Drawing = (fontdb::ID, u16, u32);

#[derive(Default)]
pub(crate) struct PageFont {
    units: Units,
    /// The regular and the bold font in use.
    now: Vec<fontdb::ID>,
    /// Laid out text goes on using the fonts it was laid out with.
    fonts: HashMap<fontdb::ID, (Rc<Units>, bool)>,
    drawn: HashMap<Drawing, Rc<Drawn>>,
}

impl PageFont {
    /// Make sure `text` can be laid out. `has` tells what the built-in fonts have.
    pub fn learn(&mut self, system: &mut FontSystem, text: &str, has: impl Fn(char) -> bool) {
        if text.is_ascii() {
            return;
        }
        let needed: Vec<&str> = units(text, has).collect();
        if needed.iter().all(|u| self.units.known.contains_key(*u)) {
            return;
        }
        needed.iter().for_each(|u| self.units.add(u));
        if self.units.size > FULL {
            self.units = Units::default();
            needed.iter().for_each(|u| self.units.add(u));
        }
        let units = Rc::new(self.units.clone());
        // The old fonts leave the list, and the system that remembers them goes with them.
        let empty = FontSystem::new_with_locale_and_db(String::new(), fontdb::Database::new());
        let (locale, mut db) = std::mem::replace(system, empty).into_locale_and_db();
        for id in self.now.drain(..) {
            db.remove_face(id);
        }
        for bold in [false, true] {
            let ids = db.load_font_source(fontdb::Source::Binary(Arc::new(units.font(bold))));
            for id in ids {
                self.now.push(id);
                self.fonts.insert(id, (units.clone(), bold));
            }
        }
        *system = crate::text::system(locale, db);
    }

    /// The picture of a glyph, if it is of this font.
    pub fn draw(&mut self, font: fontdb::ID, glyph: u16, size: f32) -> Option<Rc<Drawn>> {
        let (units, bold) = self.fonts.get(&font)?;
        let drawn = self.drawn.entry((font, glyph, size.to_bits())).or_insert_with(|| {
            let unit = (glyph as usize).checked_sub(1).and_then(|i| units.all.get(i));
            Rc::new(unit.map(|u| browser::draw(u, size, *bold)).unwrap_or_default())
        });
        Some(drawn.clone())
    }
}

impl Units {
    fn add(&mut self, unit: &str) {
        let single = unit.chars().nth(1).is_none();
        if self.known.contains_key(unit) || self.all.len() >= u16::MAX as usize - 1 {
            return;
        }
        if self.size > FULL && !single {
            unit.chars().for_each(|c| self.add(c.encode_utf8(&mut [0; 4])));
            return;
        }
        self.all.push(unit.into());
        self.known.insert(unit.into(), self.all.len() as u16);
        if !single {
            // Its letters are what the unit is put together from.
            for seq in orders(unit) {
                self.size += 6 + 2 * seq.len();
                seq.iter().for_each(|c| self.add(c.encode_utf8(&mut [0; 4])));
            }
        }
    }

    fn glyph(&self, c: char) -> u16 {
        self.known.get(c.encode_utf8(&mut [0; 4]) as &str).copied().unwrap_or(0)
    }

    /// The file of the font.
    fn font(&self, bold: bool) -> Vec<u8> {
        let count = self.all.len() as u16 + 1;
        let mut widths = vec![0u16; count as usize];
        for (w, unit) in widths[1..].iter_mut().zip(&self.all) {
            *w = (browser::width(unit, bold) * EM as f32).round().clamp(0.0, 65535.0) as u16;
        }
        let widest = widths.iter().copied().max().unwrap_or(0);
        let weight: u16 = if bold { 700 } else { 400 };

        let mut head = Bytes::default();
        head.u32(0x10000).u32(0x10000).u32(0).u32(0x5F0F3CF5).u16(0).u16(EM);
        head.u32(0).u32(0).u32(0).u32(0); // dates
        head.u16(0).i16(DESCENT).u16(EM).i16(ASCENT).u16(bold as u16).u16(8).u16(2).u16(0).u16(0);
        let mut hhea = Bytes::default();
        hhea.u32(0x10000).i16(ASCENT).i16(DESCENT).u16(0).u16(widest);
        hhea.0.extend([0; 22]);
        hhea.u16(count);
        let mut maxp = Bytes::default();
        maxp.u32(0x10000).u16(count);
        maxp.0.extend([0; 26]);
        let mut os2 = Bytes::default();
        os2.u16(4).u16(EM / 2).u16(weight).u16(5).u16(0);
        os2.0.extend([0; 20]); // subscripts and strikeout
        os2.u16(0);
        os2.0.extend([0; 10 + 16 + 4]); // panose, ranges, vendor
        os2.u16(if bold { 0x20 } else { 0x40 }).u16(0x20).u16(0xFFFF);
        os2.i16(ASCENT).i16(DESCENT).u16(0).i16(ASCENT).i16(-DESCENT);
        os2.0.extend([0; 8 + 4 + 6]);
        let mut hmtx = Bytes::default();
        widths.iter().for_each(|w| {
            hmtx.u16(*w).u16(0);
        });
        let mut post = Bytes::default();
        post.u32(0x30000);
        post.0.extend([0; 28]);

        let mut tables: Vec<(&[u8; 4], Vec<u8>)> = vec![
            (b"GSUB", self.gsub()),
            (b"OS/2", os2.0),
            (b"cmap", self.cmap()),
            (b"glyf", vec![0; 4]),
            (b"head", head.0),
            (b"hhea", hhea.0),
            (b"hmtx", hmtx.0),
            (b"loca", vec![0; 2 * (count as usize + 1)]),
            (b"maxp", maxp.0),
            (b"name", name(bold)),
            (b"post", post.0),
        ];
        let mut file = Bytes::default();
        file.u32(0x10000).u16(tables.len() as u16).u16(128).u16(3).u16(48);
        let mut at = 12 + 16 * tables.len();
        for (tag, data) in &mut tables {
            file.0.extend(*tag);
            // Nothing here reads the checksums.
            file.u32(0).u32(at as u32).u32(data.len() as u32);
            data.resize(data.len().next_multiple_of(4), 0);
            at += data.len();
        }
        tables.iter().for_each(|(_, data)| file.0.extend(data));
        file.0
    }

    /// Letters to glyphs.
    fn cmap(&self) -> Vec<u8> {
        let letters: BTreeMap<char, u16> = self
            .all
            .iter()
            .filter_map(|u| {
                let mut chars = u.chars();
                let c = chars.next()?;
                chars.next().is_none().then(|| (c, self.glyph(c)))
            })
            .collect();
        let mut b = Bytes::default();
        b.u16(0).u16(1).u16(3).u16(10).u32(12);
        b.u16(12).u16(0).u32(16 + 12 * letters.len() as u32).u32(0).u32(letters.len() as u32);
        for (c, glyph) in letters {
            b.u32(c as u32).u32(c as u32).u32(glyph as u32);
        }
        b.0
    }

    /// Letters that follow each other to one glyph.
    fn gsub(&self) -> Vec<u8> {
        // By the first letter: the others and what they make.
        let mut sets: BTreeMap<u16, Vec<(Vec<u16>, u16)>> = BTreeMap::new();
        for (unit, made) in self.all.iter().zip(1u16..) {
            if unit.chars().nth(1).is_none() {
                continue;
            }
            for seq in orders(unit) {
                let glyphs: Vec<u16> = seq.iter().map(|c| self.glyph(*c)).collect();
                if glyphs.contains(&0) {
                    continue; // no more room
                }
                sets.entry(glyphs[0]).or_default().push((glyphs[1..].to_vec(), made));
            }
        }
        let mut b = Bytes::default();
        // The only script is `DFLT`: then letters come here in the order they are written.
        b.u32(0x10000).u16(10).u16(30).u16(44);
        b.u16(1).tag(b"DFLT").u16(8).u16(4).u16(0).u16(0).u16(0xFFFF).u16(1).u16(0);
        let features = b.0.len();
        b.u16(1).tag(b"ccmp").u16(8).u16(0).u16(1).u16(0);
        let lookups = b.0.len();
        // A list of no lookups would do as well, but one that finds nothing needs no other way.
        b.u16(1).u16(4).u16(4).u16(0).u16(1).u16(8);
        b.put(6, features as u16);
        b.put(8, lookups as u16);

        let start = b.0.len();
        let cover = 6 + 2 * sets.len();
        b.u16(1).u16(cover as u16).u16(sets.len() as u16);
        let mut at = cover + 4 + 2 * sets.len();
        let mut bodies = Bytes::default();
        for set in sets.values_mut() {
            b.u16(at as u16);
            // The longest first, or a family is taken for its first member.
            set.sort_by_key(|(rest, _)| std::cmp::Reverse(rest.len()));
            let mut inner = 2 + 2 * set.len();
            bodies.u16(set.len() as u16);
            for (rest, _) in set.iter() {
                bodies.u16(inner as u16);
                inner += 4 + 2 * rest.len();
            }
            for (rest, made) in set.iter() {
                bodies.u16(*made).u16(rest.len() as u16 + 1);
                rest.iter().for_each(|g| {
                    bodies.u16(*g);
                });
            }
            at += inner;
        }
        debug_assert_eq!(b.0.len() - start, cover);
        b.u16(1).u16(sets.len() as u16);
        sets.keys().for_each(|g| {
            b.u16(*g);
        });
        b.0.extend(bodies.0);
        b.0
    }
}

fn name(bold: bool) -> Vec<u8> {
    let style = if bold { "Bold" } else { "Regular" };
    let full = format!("{FAMILY} {style}");
    let script = full.replace(' ', "");
    let names = [(1, FAMILY), (2, style), (4, full.as_str()), (6, script.as_str())];
    let mut b = Bytes::default();
    b.u16(0).u16(names.len() as u16).u16(6 + 12 * names.len() as u16);
    let mut text = Bytes::default();
    for (id, s) in names {
        b.u16(3).u16(1).u16(0x409).u16(id).u16(2 * s.len() as u16).u16(text.0.len() as u16);
        s.encode_utf16().for_each(|c| {
            text.u16(c);
        });
    }
    b.0.extend(text.0);
    b.0
}

/// Numbers in the order that fonts have them.
#[derive(Default)]
struct Bytes(Vec<u8>);

impl Bytes {
    fn u16(&mut self, v: u16) -> &mut Self {
        self.0.extend(v.to_be_bytes());
        self
    }
    fn i16(&mut self, v: i16) -> &mut Self {
        self.u16(v as u16)
    }
    fn u32(&mut self, v: u32) -> &mut Self {
        self.0.extend(v.to_be_bytes());
        self
    }
    fn tag(&mut self, t: &[u8; 4]) -> &mut Self {
        self.0.extend(t);
        self
    }
    fn put(&mut self, at: usize, v: u16) {
        self.0[at..at + 2].copy_from_slice(&v.to_be_bytes());
    }
}

/// Asks for an emoji in color.
const COLOR: char = '\u{FE0F}';

/// The units of `text` that the built-in fonts cannot show.
fn units(text: &str, has: impl Fn(char) -> bool) -> impl Iterator<Item = &str> {
    let skip = move |c: char| c.is_whitespace() || c.is_control() || has(c);
    let mut word: Range<usize> = 0..0;
    let mut out: Vec<&str> = Vec::new();
    for (at, g) in text.grapheme_indices(true) {
        if joins(g) || (!word.is_empty() && g.chars().all(goes_on)) {
            if word.is_empty() {
                word.start = at;
            }
            word.end = at + g.len();
            continue;
        }
        if !word.is_empty() {
            out.push(&text[word.clone()]);
            word = 0..0;
        }
        if g.contains(COLOR) || !g.chars().all(&skip) {
            out.push(g);
        }
    }
    if !word.is_empty() {
        out.push(&text[word]);
    }
    out.into_iter()
}

/// A letter of a script that is written joined.
fn joins(g: &str) -> bool {
    use Script::*;
    g.chars().next().is_some_and(|c| {
        c.is_alphabetic()
            && matches!(c.script(), Arabic | Syriac | Nko | Mandaic | Mongolian | Phags_Pa | Adlam | Hanifi_Rohingya)
    })
}

/// Inside of a joined word: the line that makes it longer, and what joins or parts letters.
fn goes_on(c: char) -> bool {
    matches!(c, '\u{640}' | '\u{200C}' | '\u{200D}')
}

fn is_mark(c: char) -> bool {
    matches!(c, '\u{591}'..='\u{5C7}') || (c.script() == Script::Inherited && !matches!(c, '\u{200C}' | '\u{200D}'))
}

/// The orders in which the letters of a unit can come to the font: marks are sorted on the way, and
/// the Thai and Lao vowel `am` is taken apart.
fn orders(unit: &str) -> Vec<Vec<char>> {
    let mut whole: Vec<char> = Vec::new();
    for c in unit.chars() {
        if let '\u{E33}' | '\u{EB3}' = c {
            // Its ring goes before the marks above the letter.
            let above = |c: &char| matches!(*c as u32 & !0x80, 0xE31 | 0xE34..=0xE37 | 0xE47..=0xE4E);
            let at = whole.iter().rposition(|c| !above(c)).map_or(0, |i| i + 1);
            whole.insert(at, char::from_u32(c as u32 + 0x1A).unwrap_or(c));
            whole.push(char::from_u32(c as u32 - 1).unwrap_or(c));
        } else {
            whole.push(c);
        }
    }
    let mut out = vec![whole];
    // Two or three marks on one letter in any order; more than one such letter only in words.
    let mut i = 0;
    while i < out[0].len() {
        let len = out[0][i..].iter().take_while(|c| is_mark(**c)).count();
        if len > 1 && len <= 3 && out.len() <= 6 {
            for mut seq in std::mem::take(&mut out) {
                for turn in 0..len {
                    out.push(seq.clone());
                    if len == 3 {
                        let mut other = seq.clone();
                        other.swap(i + 1, i + 2);
                        out.push(other);
                    }
                    if turn + 1 < len {
                        seq[i..i + len].rotate_left(1);
                    }
                }
            }
        }
        i += len.max(1);
    }
    out
}

#[cfg(browser)]
use crate::window as browser;

/// In tests there is no browser: every unit is as wide as its place in the text needs.
#[cfg(not(browser))]
mod browser {
    pub fn width(unit: &str, bold: bool) -> f32 {
        if unit.chars().count() > 1 { 2.0 } else { 0.5 + bold as u8 as f32 }
    }
    pub fn draw(_: &str, size: f32, _: bool) -> super::Drawn {
        super::Drawn { w: size as i32, ..Default::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmic_text::{Attrs, Buffer, Family, Metrics, Shaping, Weight};

    /// Places and widths (in letters) of the glyphs that `text` gets from the font of the page.
    fn shaped(font: &mut PageFont, system: &mut FontSystem, text: &str, bold: bool) -> Vec<(String, f32)> {
        let inter = system.db().faces().next().unwrap().id;
        let built_in = system.get_font(inter, Weight::NORMAL).unwrap();
        font.learn(system, text, |c| built_in.as_swash().charmap().map(c) != 0);
        let mut b = Buffer::new(system, Metrics::new(10.0, 13.0));
        let weight = if bold { Weight::BOLD } else { Weight::NORMAL };
        b.set_text(text, &Attrs::new().family(Family::Name("Inter")).weight(weight), Shaping::Advanced, None);
        b.shape_until_scroll(system, false);
        let mut out = Vec::new();
        for run in b.layout_runs() {
            for g in run.glyphs {
                assert_ne!(g.glyph_id, 0, "nothing for {:?} in {text}", &text[g.start..g.end]);
                if font.draw(g.font_id, g.glyph_id, 10.0).is_some() {
                    out.push((text[g.start..g.end].to_string(), g.w / 10.0));
                }
            }
        }
        out
    }

    fn start() -> (PageFont, FontSystem) {
        let mut db = fontdb::Database::new();
        for data in [&include_bytes!("../fonts/Inter-Regular.otf")[..], include_bytes!("../fonts/Inter-Bold.otf")] {
            db.load_font_source(fontdb::Source::Binary(Arc::new(data)));
        }
        (PageFont::default(), crate::text::system("en-US".into(), db))
    }

    #[test]
    fn one_glyph_for_a_unit() {
        let (mut font, mut system) = start();
        for unit in ["👨‍👩‍👧", "🇺🇿", "👍🏽", "❤️", "1️⃣", "العربية", "مُحَمَّد", "می‌روم", "क्षि", "தொ", "น้ำ", "שָּׁ", "ញ៉ាំ"]
        {
            for bold in [false, true] {
                let glyphs = shaped(&mut font, &mut system, &format!("a {unit} b"), bold);
                assert_eq!(glyphs, [(unit.to_string(), 2.0)], "{unit} {bold}");
            }
        }
        // Single letters, and what the built-in font has stays with it.
        let glyphs = shaped(&mut font, &mut system, "Salom, привет 日本 ❤ 1", false);
        assert_eq!(glyphs, [("日".into(), 0.5), ("本".into(), 0.5), ("❤".into(), 0.5)]);
    }

    #[test]
    fn a_full_font_gives_way_to_a_new_one() {
        let (mut font, mut system) = start();
        let letters: Vec<char> = "بتثجحخسشصضطظ".chars().collect();
        let word = |mut i: usize| -> String {
            let next = |_| {
                let c = letters[i % letters.len()];
                i /= letters.len();
                c
            };
            (0..5).map(next).collect()
        };
        let many = |from: usize| (from..from + 1500).map(word).collect::<Vec<_>>().join(" ");
        shaped(&mut font, &mut system, "日", false);
        let first = *font.now.first().unwrap();
        for i in 0..4 {
            assert_eq!(shaped(&mut font, &mut system, &many(i * 1500), false).len(), 1500);
        }
        assert!(font.units.size < 2 * FULL);
        assert_eq!(system.db().len(), 4, "old fonts are gone from the list");
        assert!(font.draw(first, 1, 10.0).is_some(), "and can still be drawn");
    }
}
