//! Themes: the look of the built-in elements (colors, corner radius) in one place.
//!
//! A window picks one with `theme: "material"`. Built in: `weft`, `material`, `fluent`,
//! `cupertino`, each also as `-dark`. A `.weft` file can declare its own on top of one:
//! `theme Brand: material { primary: "#0f766e"; radius: 12 }`.

use crate::reactive::Prop;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

/// Theme tokens. Colors are RGBA (`0xrrggbbaa`).
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub name: String,
    /// Built-in look it is based on: weft, material, fluent or cupertino.
    pub family: String,
    pub dark: bool,
    /// Window background.
    pub background: u32,
    /// Main text color.
    pub text: u32,
    /// Secondary text (placeholders, hints).
    pub muted: u32,
    /// Accent: primary buttons, checked boxes, slider fill, focus ring.
    pub primary: u32,
    pub primary_hover: u32,
    pub primary_pressed: u32,
    /// Text on the accent color.
    pub on_primary: u32,
    /// Background of buttons, inputs, unchecked boxes.
    pub surface: u32,
    pub surface_hover: u32,
    pub surface_pressed: u32,
    /// Outlines of buttons, inputs, boxes; slider track.
    pub border: u32,
    /// Corner radius of buttons and inputs.
    pub radius: f32,
    /// Corner radius of check boxes.
    pub check_radius: f32,
    /// Whether secondary buttons have an outline.
    pub outlined: bool,
    /// The two shadows of a soft relief in the color of the background; 0: made from it.
    pub shadow_light: u32,
    pub shadow_dark: u32,
}

fn light(name: &str, primary: u32, hover: u32, pressed: u32) -> Theme {
    Theme {
        name: name.into(),
        family: name.trim_end_matches("-dark").into(),
        dark: false,
        background: 0xf4f5f7ff,
        text: 0x1f2328ff,
        muted: 0x8c959fff,
        primary,
        primary_hover: hover,
        primary_pressed: pressed,
        on_primary: 0xffffffff,
        surface: 0xffffffff,
        surface_hover: 0xf3f4f6ff,
        surface_pressed: 0xe5e7ebff,
        border: 0xd0d7deff,
        radius: 6.0,
        check_radius: 4.0,
        outlined: true,
        shadow_light: 0,
        shadow_dark: 0,
    }
}

/// The built-in themes.
pub fn builtin(name: &str) -> Option<Theme> {
    let t = match name {
        "weft" => light("weft", 0x2563ebff, 0x1d4ed8ff, 0x1e40afff),
        "weft-dark" => Theme {
            name: name.into(),
            dark: true,
            background: 0x16181dff,
            text: 0xe6e8ebff,
            muted: 0x8b929cff,
            primary: 0x3b82f6ff,
            primary_hover: 0x60a5faff,
            primary_pressed: 0x2563ebff,
            on_primary: 0xffffffff,
            surface: 0x22262dff,
            surface_hover: 0x2b3038ff,
            surface_pressed: 0x343a44ff,
            border: 0x3a404aff,
            ..light(name, 0, 0, 0)
        },
        // Material 3 baseline palette: pill buttons, tonal surfaces.
        "material" => Theme {
            background: 0xfef7ffff,
            text: 0x1d1b20ff,
            muted: 0x79747eff,
            surface: 0xf3edf7ff,
            surface_hover: 0xe8e0eeff,
            surface_pressed: 0xddd5e3ff,
            border: 0x79747eff,
            radius: 20.0,
            check_radius: 2.0,
            outlined: false,
            ..light(name, 0x6750a4ff, 0x7965afff, 0x5a4495ff)
        },
        "material-dark" => Theme {
            dark: true,
            background: 0x141218ff,
            text: 0xe6e0e9ff,
            muted: 0x938f99ff,
            on_primary: 0x381e72ff,
            surface: 0x211f26ff,
            surface_hover: 0x2b2930ff,
            surface_pressed: 0x36343bff,
            border: 0x938f99ff,
            radius: 20.0,
            check_radius: 2.0,
            outlined: false,
            ..light(name, 0xd0bcffff, 0xdccbffff, 0xb69df8ff)
        },
        // Fluent 2: small radius, neutral greys, blue accent.
        "fluent" => Theme {
            background: 0xfafafaff,
            text: 0x242424ff,
            muted: 0x707070ff,
            surface_hover: 0xf5f5f5ff,
            surface_pressed: 0xe0e0e0ff,
            border: 0xd1d1d1ff,
            radius: 4.0,
            check_radius: 2.0,
            ..light(name, 0x0f6cbdff, 0x115ea3ff, 0x0c3b5eff)
        },
        "fluent-dark" => Theme {
            dark: true,
            background: 0x1f1f1fff,
            text: 0xffffffff,
            muted: 0xadadadff,
            surface: 0x292929ff,
            surface_hover: 0x3d3d3dff,
            surface_pressed: 0x1f1f1fff,
            border: 0x666666ff,
            radius: 4.0,
            check_radius: 2.0,
            ..light(name, 0x479ef5ff, 0x62abf5ff, 0x2886deff)
        },
        // Cupertino: system blue, grouped grey background, no outlines.
        "cupertino" => Theme {
            background: 0xf2f2f7ff,
            text: 0x000000ff,
            muted: 0x8e8e93ff,
            surface: 0xffffffff,
            surface_hover: 0xf2f2f7ff,
            surface_pressed: 0xe5e5eaff,
            border: 0xc6c6c8ff,
            radius: 10.0,
            check_radius: 9.0,
            outlined: false,
            ..light(name, 0x007affff, 0x0a84ffff, 0x0062ccff)
        },
        "cupertino-dark" => Theme {
            dark: true,
            background: 0x000000ff,
            text: 0xffffffff,
            muted: 0x8e8e93ff,
            surface: 0x1c1c1eff,
            surface_hover: 0x2c2c2eff,
            surface_pressed: 0x3a3a3cff,
            border: 0x38383aff,
            radius: 10.0,
            check_radius: 9.0,
            outlined: false,
            ..light(name, 0x0a84ffff, 0x409cffff, 0x0071e3ff)
        },
        _ => return None,
    };
    Some(Theme { name: name.into(), family: name.trim_end_matches("-dark").into(), ..t })
}

/// Names of the built-in themes, for docs and error messages.
pub const BUILTIN: &[&str] = weft_schema::THEMES;

/// A token value from a `theme` declaration.
#[derive(Clone, Debug, PartialEq)]
pub enum TokenValue {
    Color(u32),
    Real(f32),
}

thread_local! {
    static CUSTOM: RefCell<HashMap<String, Theme>> = RefCell::new(HashMap::new());
    static VERSION: Cell<u32> = const { Cell::new(0) };
    static CURRENT: RefCell<Theme> = RefCell::new(builtin("weft").unwrap());
    /// `VERSION` for bindings that count with a color of the theme.
    static SEEN: Prop<u32> = Prop::new(0);
}

/// Register `theme Name: base { ... }` (called once at start by generated code / the interpreter).
pub fn register(name: &str, base: &str, tokens: &[(&str, TokenValue)]) {
    let mut t = find(base).unwrap_or_else(|| builtin("weft").unwrap());
    t.name = name.into();
    for (k, v) in tokens {
        match (*k, v) {
            ("background", TokenValue::Color(c)) => t.background = *c,
            ("text", TokenValue::Color(c)) => t.text = *c,
            ("muted", TokenValue::Color(c)) => t.muted = *c,
            ("primary", TokenValue::Color(c)) => {
                // Hover/pressed follow the new accent unless set too.
                t.primary = *c;
                t.primary_hover = mix(*c, if t.dark { 0xffffffff } else { 0x000000ff }, 0.12);
                t.primary_pressed = mix(*c, 0x000000ff, 0.24);
            }
            ("primaryHover", TokenValue::Color(c)) => t.primary_hover = *c,
            ("primaryPressed", TokenValue::Color(c)) => t.primary_pressed = *c,
            ("onPrimary", TokenValue::Color(c)) => t.on_primary = *c,
            ("surface", TokenValue::Color(c)) => t.surface = *c,
            ("surfaceHover", TokenValue::Color(c)) => t.surface_hover = *c,
            ("surfacePressed", TokenValue::Color(c)) => t.surface_pressed = *c,
            ("border", TokenValue::Color(c)) => t.border = *c,
            ("shadowLight", TokenValue::Color(c)) => t.shadow_light = *c,
            ("shadowDark", TokenValue::Color(c)) => t.shadow_dark = *c,
            ("radius", TokenValue::Real(r)) => t.radius = *r,
            ("checkRadius", TokenValue::Real(r)) => t.check_radius = *r,
            _ => {}
        }
    }
    CUSTOM.with(|m| m.borrow_mut().insert(name.into(), t));
}

/// A registered or built-in theme by name.
pub fn find(name: &str) -> Option<Theme> {
    CUSTOM.with(|m| m.borrow().get(name).cloned()).or_else(|| builtin(name))
}

/// Make `name` the current theme (unknown names keep the default). Called before painting.
pub fn set_current(name: &str) {
    let t = find(name).unwrap_or_else(|| builtin("weft").unwrap());
    CURRENT.with(|c| {
        if c.borrow().name != t.name || *c.borrow() != t {
            *c.borrow_mut() = t;
            VERSION.set(VERSION.get() + 1);
        }
    });
    SEEN.with(|s| s.set(version()));
}

/// Grows whenever the current theme becomes another one.
pub(crate) fn version() -> u32 {
    VERSION.get()
}

/// The theme being painted with.
pub fn current() -> Theme {
    CURRENT.with(|c| c.borrow().clone())
}

/// `a` mixed with `b` by `t` (0..1), alpha kept from `a`.
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ch = |c: u32, s: u32| ((c >> s) & 0xff) as f32;
    let m = |s: u32| ((ch(a, s) * (1.0 - t) + ch(b, s) * t).round() as u32) << s;
    m(24) | m(16) | m(8) | (a & 0xff)
}

/// The light and the dark side of a relief on the background of `t`.
fn relief(t: &Theme) -> (u32, u32) {
    // By the background itself: a theme of one's own may turn a light one dark.
    let c = t.background;
    let dark = ((c >> 24) & 0xff) * 3 + ((c >> 16) & 0xff) * 6 + ((c >> 8) & 0xff) < 1280;
    let made = if dark {
        (mix(c, 0xffffffff, 0.08), mix(c, 0x000000ff, 0.5))
    } else {
        (mix(c, 0xffffffff, 0.8), mix(c, t.text, 0.22))
    };
    let or = |own: u32, made: u32| if own == 0 { made } else { own };
    (or(t.shadow_light, made.0), or(t.shadow_dark, made.1))
}

/// Value of token `name` in theme `t`.
pub fn token(t: &Theme, name: &str) -> Option<TokenValue> {
    use TokenValue::{Color as C, Real as R};
    Some(match name {
        "background" => C(t.background),
        "text" => C(t.text),
        "muted" => C(t.muted),
        "primary" => C(t.primary),
        "primaryHover" => C(t.primary_hover),
        "primaryPressed" => C(t.primary_pressed),
        "onPrimary" => C(t.on_primary),
        "surface" => C(t.surface),
        "surfaceHover" => C(t.surface_hover),
        "surfacePressed" => C(t.surface_pressed),
        "border" => C(t.border),
        "radius" => R(t.radius),
        "checkRadius" => R(t.check_radius),
        "shadowLight" => C(relief(t).0),
        "shadowDark" => C(relief(t).1),
        _ => return None,
    })
}

/// A `theme.x` color constant -> the current theme's color; any other color unchanged.
pub fn resolve_color(c: u32) -> u32 {
    match weft_schema::theme_color_token(c).and_then(|n| token(&current(), n)) {
        Some(TokenValue::Color(v)) => v,
        _ => c,
    }
}

/// The same in a binding, which is computed again when the theme changes.
pub(crate) fn watch_color(c: u32) -> u32 {
    if weft_schema::theme_color_token(c).is_some() {
        SEEN.with(|s| s.get());
    }
    resolve_color(c)
}

/// A `theme.x` number constant -> the current theme's number; any other number unchanged.
pub fn resolve_real(v: f64) -> f64 {
    match weft_schema::theme_real_token(v).and_then(|n| token(&current(), n)) {
        Some(TokenValue::Real(x)) => x as f64,
        _ => v,
    }
}
