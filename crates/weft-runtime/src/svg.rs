//! Vector and raster pictures: `Svg`, `Icon`, and the decoders behind `Image`
//! (PNG always; SVG, JPEG and WebP with the `svg` feature).

use tiny_skia::Pixmap;

/// Decode a raster image file (PNG, JPEG, WebP) by its content.
pub fn load_raster(path: &str) -> Option<Pixmap> {
    let bytes = std::fs::read(path).ok()?;
    decode_raster(&bytes)
}

pub fn decode_raster(bytes: &[u8]) -> Option<Pixmap> {
    if bytes.starts_with(b"\x89PNG") {
        return Pixmap::decode_png(bytes).ok();
    }
    #[cfg(feature = "svg")]
    {
        if bytes.starts_with(&[0xff, 0xd8]) {
            return jpeg(bytes);
        }
        if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
            return webp(bytes);
        }
    }
    None
}

#[cfg(feature = "svg")]
fn from_rgba(w: u32, h: u32, rgba: &[u8]) -> Option<Pixmap> {
    let mut pm = Pixmap::new(w, h)?;
    for (dst, src) in pm.pixels_mut().iter_mut().zip(rgba.as_chunks::<4>().0) {
        let c = tiny_skia::ColorU8::from_rgba(src[0], src[1], src[2], src[3]);
        *dst = c.premultiply();
    }
    Some(pm)
}

#[cfg(feature = "svg")]
fn jpeg(bytes: &[u8]) -> Option<Pixmap> {
    use zune_jpeg::JpegDecoder;
    use zune_jpeg::zune_core::bytestream::ZCursor;
    use zune_jpeg::zune_core::colorspace::ColorSpace;
    use zune_jpeg::zune_core::options::DecoderOptions;
    let opts = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut d = JpegDecoder::new_with_options(ZCursor::new(bytes), opts);
    let px = d.decode().ok()?;
    let (w, h) = d.dimensions()?;
    from_rgba(w as u32, h as u32, &px)
}

#[cfg(feature = "svg")]
fn webp(bytes: &[u8]) -> Option<Pixmap> {
    let mut d = image_webp::WebPDecoder::new(std::io::Cursor::new(bytes)).ok()?;
    let (w, h) = d.dimensions();
    let mut buf = vec![0u8; d.output_buffer_size()?];
    d.read_image(&mut buf).ok()?;
    if d.has_alpha() {
        from_rgba(w, h, &buf)
    } else {
        let rgba: Vec<u8> = buf.as_chunks::<3>().0.iter().flat_map(|&[r, g, b]| [r, g, b, 255]).collect();
        from_rgba(w, h, &rgba)
    }
}

/// A parsed SVG document.
#[cfg(feature = "svg")]
pub struct Svg(resvg::usvg::Tree);

#[cfg(not(feature = "svg"))]
pub struct Svg;

impl Svg {
    /// Parse SVG text; `current_color` fills `currentColor`.
    #[cfg(feature = "svg")]
    pub fn parse(text: &str, current_color: u32, dir: Option<&std::path::Path>) -> Result<Svg, String> {
        use resvg::usvg;
        #[cfg(feature = "svg-text")]
        thread_local! {
            static FONTS: std::sync::Arc<usvg::fontdb::Database> = {
                let mut db = usvg::fontdb::Database::new();
                db.load_font_data(include_bytes!("../fonts/Inter-Regular.otf").to_vec());
                db.load_font_data(include_bytes!("../fonts/Inter-Bold.otf").to_vec());
                db.set_sans_serif_family("Inter");
                db.set_serif_family("Inter");
                std::sync::Arc::new(db)
            };
        }
        let c = current_color;
        let opt = usvg::Options {
            resources_dir: dir.map(|d| d.to_path_buf()),
            font_family: "Inter".into(),
            style_sheet: Some(format!(
                "svg {{ color: rgba({}, {}, {}, {}) }}",
                c >> 24,
                (c >> 16) & 0xff,
                (c >> 8) & 0xff,
                (c & 0xff) as f32 / 255.0
            )),
            ..usvg::Options::default()
        };
        #[cfg(feature = "svg-text")]
        let fonts = {
            let db = FONTS.with(|f| f.clone());
            usvg::FontdbResolver::new(move || db)
        };
        #[cfg(feature = "svg-text")]
        let resolvers = usvg::Resolvers { font: &fonts, ..usvg::Resolvers::default() };
        #[cfg(not(feature = "svg-text"))]
        let resolvers = usvg::Resolvers::default();
        usvg::Tree::from_str(text, &opt, &resolvers).map(Svg).map_err(|e| e.to_string())
    }

    #[cfg(not(feature = "svg"))]
    pub fn parse(_: &str, _: u32, _: Option<&std::path::Path>) -> Result<Svg, String> {
        Err("SVG needs the `svg` feature".into())
    }

    /// Natural size in SVG units.
    pub fn size(&self) -> (f32, f32) {
        #[cfg(feature = "svg")]
        {
            let s = self.0.size();
            (s.width(), s.height())
        }
        #[cfg(not(feature = "svg"))]
        (0.0, 0.0)
    }

    /// Draw scaled by (sx, sy) with the top-left at device pixel (dx, dy).
    pub fn render(&self, pm: &mut Pixmap, sx: f32, sy: f32, dx: f32, dy: f32) {
        #[cfg(feature = "svg")]
        resvg::render(&self.0, tiny_skia::Transform::from_row(sx, 0.0, 0.0, sy, dx, dy), &mut pm.as_mut());
        #[cfg(not(feature = "svg"))]
        let _ = (pm, sx, sy, dx, dy);
    }
}
