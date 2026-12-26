//! Web export: turn a laid-out Weft tree into a self-contained static HTML page.
//!
//! This is the first step of the web target (`weft build --web`). It renders the
//! current UI as positioned HTML+CSS that mirrors what the native painter draws,
//! so a Weft screen opens in any browser. Interactivity (handlers, reactive
//! updates) is the next step; this export is the static layer it builds on.

use crate::layout::{TAB_HEADER, font_size, layout, shown_children, tab_rects};
use crate::node::NodeRc;
use crate::reactive::flush;
use crate::theme::{self, Theme};

const DEFAULT_BACKGROUND: u32 = 0xf4f5f7ff;
const DEFAULT_TEXT: u32 = 0x1f2328ff;

/// Render `root` (a `Window` or any element) to a full HTML document, sized `width`×`height`.
pub fn to_html(root: &NodeRc, width: f32, height: f32) -> String {
    if root.kind() == "Window" {
        theme::set_current(&root.text("theme"));
    }
    layout(root, width, height);
    flush();
    let t = theme::current();

    let mut body = String::new();
    emit(root, &t, 1.0, 0, "", &mut body);
    // `animations: false`, or the reader's system asks for less motion.
    let calm = root.kind() == "Window" && !root.get("animations").as_bool();
    let calm = if calm { "all" } else { "(prefers-reduced-motion:reduce)" };

    let bg = css(themed(root_bg(root), DEFAULT_BACKGROUND, t.background));
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\n\
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
<title>{title}</title>\n\
<style>\n\
 *{{margin:0;padding:0;box-sizing:border-box}}\n\
 html,body{{background:{bg}}}\n\
 .weft-root{{position:relative;width:{w}px;height:{h}px;margin:0 auto;\n\
   font-family:-apple-system,Segoe UI,Roboto,Inter,system-ui,sans-serif;overflow:hidden}}\n\
 .weft-root *{{position:absolute;overflow:hidden}}\n\
 .weft-t{{white-space:pre;display:flex;align-items:center}}\n\
 .weft-root svg,.weft-root img{{position:static;width:100%;height:100%;object-fit:contain}}\n\
 @media {calm}{{.weft-root *{{animation:none!important}}}}\n\
 @keyframes weft-enter{{from{{opacity:0}}}}\n\
 @keyframes weft-enter-slide{{from{{opacity:0;transform:translateY(16px)}}}}\n\
 @keyframes weft-enter-scale{{from{{opacity:0;transform:scale(.85)}}}}\n\
</style></head><body>\n\
<div class=\"weft-root\">\n{body}</div>\n</body></html>\n",
        title = esc(&window_title(root)),
        w = width as i32,
        h = height as i32,
    )
}

fn window_title(root: &NodeRc) -> String {
    let t = root.text("title");
    if t.is_empty() { "Weft".into() } else { t }
}

fn root_bg(root: &NodeRc) -> u32 {
    if root.kind() == "Window" { root.color("background") } else { 0 }
}

/// Walk pre-order, writing one absolutely-positioned box per visible node. `z` is the stacking
/// index applied to this node and its subtree (a Dialog lifts its subtree above the page).
fn emit(n: &NodeRc, t: &Theme, parent_opacity: f32, z: i32, tip: &str, out: &mut String) {
    if !n.get("visible").as_bool() {
        return;
    }
    // The boxes are not nested, so each carries the `tooltip` of what it lies in.
    let own = n.text("tooltip");
    let tip = if own.is_empty() { tip } else { &own };
    let start = out.len();
    // A closed Dialog renders nothing.
    if n.kind() == "Dialog" && !n.get("open").as_bool() {
        return;
    }
    let opacity =
        parent_opacity * n.real("opacity").clamp(0.0, 1.0) * if n.get("enabled").as_bool() { 1.0 } else { 0.5 };
    let r = n.geom.get();
    let zc = if z > 0 { format!(";z-index:{z}") } else { String::new() };
    let base = format!("left:{}px;top:{}px;width:{}px;height:{}px;opacity:{:.3}{zc}", r.x, r.y, r.w, r.h, opacity);
    // `enter:` animates the element in on page load (opacity, and a slide/scale transform).
    let base = match n.enter_spec() {
        Some(lc) => {
            let anim = match lc.kind {
                crate::node::TransKind::Fade => "weft-enter",
                crate::node::TransKind::Slide => "weft-enter-slide",
                crate::node::TransKind::Scale => "weft-enter-scale",
            };
            format!("{base};animation:{anim} {}ms {} both", lc.ms, lc.easing.css_name())
        }
        None => base,
    };

    match n.kind() {
        "Window" => {
            let c = css(themed(n.color("background"), DEFAULT_BACKGROUND, t.background));
            out.push_str(&format!("<div style=\"{base};background:{c}\"></div>\n"));
        }
        "Rectangle" => {
            let radius = n.real("radius");
            // Per-corner radii: a corner at -1 inherits the uniform radius. CSS order is TL TR BR BL.
            let corner = |name: &str| {
                let v = n.real(name);
                if v < 0.0 { radius } else { v }
            };
            let corners = [
                corner("radius.topLeft"),
                corner("radius.topRight"),
                corner("radius.bottomRight"),
                corner("radius.bottomLeft"),
            ];
            let br = if corners.iter().any(|&c| c != radius) {
                format!("{}px {}px {}px {}px", corners[0], corners[1], corners[2], corners[3])
            } else {
                format!("{radius}px")
            };
            let bw = n.real("border.width");
            // Per-side border widths; a side at -1 inherits `border.width`. CSS order T R B L.
            let bside = |name: &str| {
                let v = n.real(name);
                if v < 0.0 { bw } else { v }
            };
            let bs = [bside("border.top"), bside("border.right"), bside("border.bottom"), bside("border.left")];
            let bcol = css(n.color("border.color"));
            let border = if bs.iter().any(|&s| s != bw) {
                let mut out = String::new();
                for (name, w) in [("top", bs[0]), ("right", bs[1]), ("bottom", bs[2]), ("left", bs[3])] {
                    if w > 0.0 {
                        out.push_str(&format!(";border-{name}:{w}px solid {bcol}"));
                    }
                }
                out
            } else if bw > 0.0 {
                format!(";border:{bw}px solid {bcol}")
            } else {
                String::new()
            };
            // CSS draws the first one on top.
            let shadows: Vec<_> = crate::shadow::of(n)
                .iter()
                .rev()
                .map(|l| {
                    let inset = if l.inset { " inset" } else { "" };
                    format!("{}px {}px {}px {}{inset}", l.x, l.y, l.blur, css(l.color))
                })
                .collect();
            let shadow = if shadows.is_empty() { String::new() } else { format!(";box-shadow:{}", shadows.join(",")) };
            out.push_str(&format!(
                "<div style=\"{base};background:{};border-radius:{}{}{shadow}\"></div>\n",
                css(n.color("color")),
                br,
                border
            ));
        }
        "Text" => {
            let fs = font_size(n);
            let color = css(themed(n.color("color"), DEFAULT_TEXT, t.text));
            let align = match n.get("textAlign").as_str() {
                "center" => "center",
                "end" => "flex-end",
                _ => "flex-start",
            };
            let ls = n.get("font.letterSpacing").as_real() as f32;
            let lh = n.get("font.lineHeight").as_real() as f32;
            let ml = n.get("maxLines").as_int();
            let spacing = if ls != 0.0 { format!("letter-spacing:{ls}px;") } else { String::new() };
            let line = if lh != 0.0 { format!("line-height:{lh}px;") } else { String::new() };
            let clamp = if ml > 0 {
                format!("display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:{ml};overflow:hidden;")
            } else {
                String::new()
            };
            let pick = if n.get("selectable").as_bool() {
                "-webkit-user-select:text;user-select:text;cursor:text;"
            } else {
                ""
            };
            out.push_str(&format!(
                "<div class=\"weft-t\" style=\"{base};color:{color};font-size:{fs}px;{weight}{spacing}{line}{clamp}{pick}justify-content:{align};white-space:pre-wrap\">{}</div>\n",
                esc(&n.text("text")),
                weight = font_weight(n),
            ));
        }
        "Button" => {
            let primary = n.get("primary").as_bool();
            let (bg, fg) = if primary {
                (t.primary, t.on_primary)
            } else {
                (t.surface, if t.outlined { t.text } else { t.primary })
            };
            let radius = t.radius.min(r.h / 2.0);
            let flat = n.get("flat").as_bool();
            let bg = if flat { 0 } else { bg };
            let border = if !primary && t.outlined && !flat {
                format!(";border:1px solid {}", css(t.border))
            } else {
                String::new()
            };
            out.push_str(&format!(
                "<div class=\"weft-t\" style=\"{base};background:{};color:{};border-radius:{}px;font-size:{}px;{}justify-content:center{}\">{}</div>\n",
                css(bg), css(fg), radius, font_size(n), font_weight(n), border, esc(&n.text("text"))
            ));
        }
        "TextInput" => {
            let radius = t.radius.min(8.0).min(r.h / 2.0);
            let edge = if t.outlined { t.border } else { theme::mix(t.border, t.background, 0.5) };
            let (back, edge) = if n.get("flat").as_bool() { (0, 0) } else { (t.surface, edge) };
            let text = n.text("text");
            let (shown, color) = if text.is_empty() { (n.text("placeholder"), t.muted) } else { (text, t.text) };
            out.push_str(&format!(
                "<div class=\"weft-t\" style=\"{base};background:{};border:1px solid {};border-radius:{}px;color:{};font-size:{}px;padding:0 10px\">{}</div>\n",
                css(back), css(edge), radius, css(color), font_size(n), esc(&shown)
            ));
        }
        "Checkbox" => {
            let checked = n.get("checked").as_bool();
            let box_bg = if checked { t.primary } else { t.surface };
            let box_top = (r.h - 18.0) / 2.0;
            let mark = if checked {
                format!(
                    "<span class=\"weft-t\" style=\"left:0;top:{}px;width:18px;height:18px;justify-content:center;color:{};font-size:13px;font-weight:700\">\u{2713}</span>",
                    box_top,
                    css(t.on_primary)
                )
            } else {
                String::new()
            };
            out.push_str(&format!(
                "<div style=\"{base}\">\
<span style=\"left:0;top:{}px;width:18px;height:18px;background:{};border:1.5px solid {};border-radius:4px\"></span>{}\
<span class=\"weft-t\" style=\"left:26px;top:0;height:{}px;color:{};font-size:{}px\">{}</span></div>\n",
                box_top,
                css(box_bg),
                css(if checked { t.primary } else { t.border }),
                mark,
                r.h,
                css(t.text),
                font_size(n),
                esc(&n.text("text"))
            ));
        }
        "Slider" => {
            let (min, max) = (n.real("min"), n.real("max"));
            let k = if max > min { ((n.real("value") - min) / (max - min)).clamp(0.0, 1.0) } else { 0.0 };
            let track_bg = if t.outlined { t.border } else { theme::mix(t.primary, t.background, 0.75) };
            let tw = r.w - 16.0;
            out.push_str(&format!(
                "<div style=\"{base}\">\
<span style=\"left:8px;top:{cy}px;width:{tw}px;height:4px;background:{bg};border-radius:2px\"></span>\
<span style=\"left:8px;top:{cy}px;width:{fw}px;height:4px;background:{pri};border-radius:2px\"></span>\
<span style=\"left:{kx}px;top:{ky}px;width:18px;height:18px;background:{knob};border:1px solid {bd};border-radius:50%\"></span></div>\n",
                cy = r.h / 2.0 - 2.0,
                bg = css(track_bg),
                fw = tw * k,
                pri = css(t.primary),
                kx = 8.0 + tw * k - 9.0,
                ky = r.h / 2.0 - 9.0,
                knob = css(if t.outlined { t.surface } else { t.primary }),
                bd = css(t.border),
            ));
        }
        "ProgressBar" => {
            let (min, max) = (n.real("min"), n.real("max"));
            let k = if max > min { ((n.real("value") - min) / (max - min)).clamp(0.0, 1.0) } else { 0.0 };
            let h = r.h.min(8.0);
            let bg = if t.outlined { t.border } else { theme::mix(t.primary, t.background, 0.75) };
            out.push_str(&format!(
                "<div style=\"{base}\">\
<span style=\"left:0;top:{ty}px;width:{w}px;height:{h}px;background:{bg};border-radius:{br}px\"></span>\
<span style=\"left:0;top:{ty}px;width:{fw}px;height:{h}px;background:{pri};border-radius:{br}px\"></span></div>\n",
                ty = (r.h - h) / 2.0,
                w = r.w,
                h = h,
                bg = css(bg),
                br = h / 2.0,
                fw = (r.w * k).max(if k > 0.0 { h } else { 0.0 }),
                pri = css(t.primary),
            ));
        }
        "Switch" => {
            let on = n.get("checked").as_bool();
            let off = if t.outlined { t.border } else { theme::mix(t.border, t.background, 0.3) };
            out.push_str(&format!(
                "<div style=\"{base}\">\
<span style=\"left:0;top:{ty}px;width:36px;height:20px;background:{track};border-radius:10px\"></span>\
<span style=\"left:{kx}px;top:{ky}px;width:16px;height:16px;background:#fff;border-radius:50%;box-shadow:0 1px 2px rgba(0,0,0,.2)\"></span>\
<span class=\"weft-t\" style=\"left:46px;top:0;height:{h}px;color:{fg};font-size:{fs}px\">{label}</span></div>\n",
                ty = (r.h - 20.0) / 2.0,
                track = css(if on { t.primary } else { off }),
                kx = if on { 18.0 } else { 2.0 },
                ky = (r.h - 20.0) / 2.0 + 2.0,
                h = r.h,
                fg = css(t.text),
                fs = font_size(n),
                label = esc(&n.text("text")),
            ));
        }
        "RadioButton" => {
            let checked = n.get("checked").as_bool();
            let dot = if checked {
                format!(
                    "<span style=\"left:4.5px;top:{}px;width:9px;height:9px;background:{};border-radius:50%\"></span>",
                    r.h / 2.0 - 4.5,
                    css(t.primary)
                )
            } else {
                String::new()
            };
            out.push_str(&format!(
                "<div style=\"{base}\">\
<span style=\"left:0.75px;top:{cy}px;width:16.5px;height:16.5px;background:{surf};border:1.5px solid {bd};border-radius:50%\"></span>{dot}\
<span class=\"weft-t\" style=\"left:26px;top:0;height:{h}px;color:{fg};font-size:{fs}px\">{label}</span></div>\n",
                cy = r.h / 2.0 - 8.25,
                surf = css(t.surface),
                bd = css(if checked { t.primary } else { t.border }),
                h = r.h,
                fg = css(t.text),
                fs = font_size(n),
                label = esc(&n.text("text")),
            ));
        }
        "ComboBox" => {
            let radius = t.radius.min(8.0).min(r.h / 2.0);
            let edge = if t.outlined { t.border } else { theme::mix(t.border, t.background, 0.5) };
            let current = n.text("currentText");
            let (shown, color) = if current.is_empty() { (n.text("placeholder"), t.muted) } else { (current, t.text) };
            out.push_str(&format!(
                "<div class=\"weft-t\" style=\"{base};background:{};border:1px solid {};border-radius:{}px;color:{};font-size:{}px;padding:0 10px\">{} <span style=\"position:static;margin-left:auto;color:{}\">\u{25be}</span></div>\n",
                css(t.surface), css(edge), radius, css(color), font_size(n), esc(&shown), css(t.muted)
            ));
        }
        "TextArea" => {
            let radius = t.radius.min(8.0);
            let edge = if t.outlined { t.border } else { theme::mix(t.border, t.background, 0.5) };
            let text = n.text("text");
            let (shown, color) = if text.is_empty() { (n.text("placeholder"), t.muted) } else { (text, t.text) };
            out.push_str(&format!(
                "<div style=\"{base};background:{};border:1px solid {};border-radius:{}px;color:{};font-size:{}px;padding:8px 10px;white-space:pre-wrap\">{}</div>\n",
                css(t.surface), css(edge), radius, css(color), font_size(n), esc(&shown)
            ));
        }
        "CodeEditor" => {
            let size = n.real("font.size");
            let (mut lines, mut nums) = (String::new(), String::new());
            for (i, l) in n.text("text").split('\n').enumerate() {
                nums.push_str(&format!("{}\n", i + 1));
                lines.push_str(&format!("{}\n", esc(l)));
            }
            out.push_str(&format!(
                "<div style=\"{base};display:flex;gap:16px;overflow:auto;background:{};color:{};font:{size}px/1.5 'JetBrains Mono',monospace;white-space:pre;tab-size:4\"><div style=\"color:{};text-align:right;padding-left:24px\">{nums}</div><div>{lines}</div></div>\n",
                css(n.get("background").as_color()), css(n.get("color").as_color()), css(n.get("gutterColor").as_color())
            ));
        }
        "Separator" => {
            out.push_str(&format!("<div style=\"{base};background:{}\"></div>\n", css(t.border)));
        }
        "Icon" => {
            // Built-in icons are inline SVGs that stroke with currentColor, so they follow the theme.
            let svg = crate::schema::icon_svg(&n.text("name")).unwrap_or_default();
            let color = css(themed(n.color("color"), DEFAULT_TEXT, t.text));
            out.push_str(&format!("<div style=\"{base};color:{color}\">{svg}</div>\n"));
        }
        "Svg" | "Image" if n.text("source").trim_start().starts_with('<') => {
            // Inline SVG source embeds directly, scaled to the box.
            let svg = n.text("source");
            let color = css(themed(n.color("color"), DEFAULT_TEXT, t.text));
            out.push_str(&format!("<div style=\"{base};color:{color}\">{svg}</div>\n"));
        }
        "Image" => {
            // Raster image by path: referenced as-is (served next to the page).
            let src = n.text("source");
            // `radius` rounds the thumbnail; the per-corner props override it. CSS order TL TR BR BL.
            let radius = n.real("radius");
            let corner = |name: &str| {
                let v = n.real(name);
                if v < 0.0 { radius } else { v }
            };
            let c = [
                corner("radius.topLeft"),
                corner("radius.topRight"),
                corner("radius.bottomRight"),
                corner("radius.bottomLeft"),
            ];
            let round = if c.iter().any(|&v| v > 0.0) {
                if c.iter().any(|&v| v != radius) {
                    format!(";border-radius:{}px {}px {}px {}px;overflow:hidden", c[0], c[1], c[2], c[3])
                } else {
                    format!(";border-radius:{radius}px;overflow:hidden")
                }
            } else {
                String::new()
            };
            if src.is_empty() {
                out.push_str(&format!("<div style=\"{base};background:rgba(229,231,235,0.5){round}\"></div>\n"));
            } else {
                out.push_str(&format!("<div style=\"{base}{round}\"><img src=\"{}\" alt=\"\"></div>\n", esc(&src)));
            }
        }
        "TabView" => {
            // Header strip with the tab titles; the current tab's body comes from shown_children.
            let cur = n.get("currentIndex").as_int();
            let fs = font_size(n);
            let mut head = String::new();
            let titles: Vec<String> =
                n.children().iter().filter(|c| c.kind() == "Tab").map(|c| c.text("title")).collect();
            for (i, (tab, title)) in tab_rects(n).into_iter().zip(titles).enumerate() {
                let selected = i as i64 == cur;
                let color = if selected { t.primary } else { t.muted };
                let underline =
                    if selected { format!(";border-bottom:3px solid {}", css(t.primary)) } else { String::new() };
                head.push_str(&format!(
                    "<div class=\"weft-t\" style=\"left:{lx}px;top:{ty}px;width:{w}px;height:{hh}px;color:{c};font-size:{fs}px;justify-content:center{u}\">{title}</div>",
                    lx = tab.x - r.x,
                    ty = tab.y - r.y,
                    w = tab.w,
                    hh = TAB_HEADER,
                    c = css(color),
                    u = underline,
                    title = esc(&title),
                ));
            }
            out.push_str(&format!(
                "<div style=\"{base}\"><span style=\"left:0;top:{line}px;width:{w}px;height:1px;background:{bd}\"></span>{head}</div>\n",
                line = TAB_HEADER - 1.0,
                w = r.w,
                bd = css(t.border),
            ));
        }
        "Divider" => {
            let c = css(themed(n.color("color"), 0x00000000, t.border));
            out.push_str(&format!("<div style=\"{base};background:{c}\"></div>\n"));
        }
        "Dialog" => {
            // The scrim fills the window; the content (children) is centered over it by layout.
            out.push_str(&format!("<div style=\"{base};background:{}\"></div>\n", css(n.color("scrim"))));
        }
        _ => {
            // Layout containers (Column, Row, Item, Spacer, …) draw nothing themselves.
            out.push_str(&format!("<div style=\"{base}\"></div>\n"));
        }
    }

    let mut attrs = String::new();
    if !tip.is_empty() {
        attrs.push_str(&format!(" title=\"{}\"", esc(tip).replace('"', "&quot;")));
    }
    let name = n.get("accessibleName").to_string();
    if !name.is_empty() {
        // A screen reader passes by the name of a box without a role.
        let role = match n.kind() {
            "Image" | "Svg" | "Icon" | "Canvas" | "Shader" | "Viewport3D" => "img",
            "Button" => "button",
            "Dialog" => "dialog",
            _ => "group",
        };
        attrs.push_str(&format!(" role=\"{role}\" aria-label=\"{}\"", esc(&name).replace('"', "&quot;")));
    }
    if let Some(i) = out[start..].find(' ') {
        out.insert_str(start + i, &attrs);
    }

    // A Dialog lifts its whole subtree above the page so the overlay sits on top.
    let cz = if n.kind() == "Dialog" { 100 } else { z };
    for c in shown_children(n) {
        emit(&c, t, opacity, cz, tip, out);
    }
}

fn themed(c: u32, default: u32, token: u32) -> u32 {
    if c == default { token } else { c }
}

/// `font.bold` / `font.weight` → a CSS `font-weight:` declaration (with trailing `;`), or empty.
fn font_weight(n: &NodeRc) -> String {
    let w = n.get("font.weight").as_int();
    if w > 0 {
        format!("font-weight:{w};")
    } else if n.get("font.bold").as_bool() {
        "font-weight:700;".into()
    } else {
        String::new()
    }
}

/// 0xRRGGBBAA → a CSS `rgba(...)` string.
fn css(c: u32) -> String {
    let r = (c >> 24) & 0xff;
    let g = (c >> 16) & 0xff;
    let b = (c >> 8) & 0xff;
    let a = c & 0xff;
    format!("rgba({r},{g},{b},{:.3})", a as f32 / 255.0)
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_to_css() {
        assert_eq!(css(0xff0000ff), "rgba(255,0,0,1.000)");
        assert_eq!(css(0x00000000), "rgba(0,0,0,0.000)");
        assert_eq!(css(0x3366cc80), "rgba(51,102,204,0.502)");
    }

    #[test]
    fn escapes_markup() {
        assert_eq!(esc("a<b>&c"), "a&lt;b&gt;&amp;c");
    }

    #[test]
    fn a_name_for_screen_readers() {
        let n = crate::Node::new(weft_schema::element("Icon").unwrap(), "Icon");
        n.set("name", "check");
        assert!(!to_html(&n, 50.0, 50.0).contains("role="));
        n.set("accessibleName", "\"Done\" & sent");
        let page = to_html(&n, 50.0, 50.0);
        assert!(page.contains("<div role=\"img\" aria-label=\"&quot;Done&quot; &amp; sent\" style="), "{page}");
    }
}
