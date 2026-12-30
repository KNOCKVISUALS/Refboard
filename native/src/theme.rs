use eframe::egui::{self, Color32, CornerRadius, Stroke};
use std::cell::Cell;

// every line and quiet fill has one of these strengths
pub const HOVER: u8 = 20;
pub const LINE: u8 = 24;
pub const SELECT: u8 = 32;
pub const EDGE: u8 = 36;
pub const STRONG: u8 = 72;

/// See-through grey exactly as strong as `alpha` says. egui's own mix in linear light and come out about four times brighter.
pub fn veil(level: u8, alpha: u8) -> Color32 {
    let v = (level as u32 * alpha as u32 / 255) as u8;
    Color32::from_rgba_premultiplied(v, v, v, alpha)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub id: &'static str,
    pub name: &'static str,
    pub light: bool,
    pub accent: Color32,
    pub accent_bright: Color32,
    pub on_accent: Color32,
    pub chrome: Color32,
    pub elevated: Color32,
    pub well: Color32,
    /// Behind the images, on every board that follows the theme.
    pub board: Color32,
    pub button: Color32,
    pub button_hover: Color32,
    pub text: Color32,
    pub text_sec: Color32,
    pub text_muted: Color32,
    pub danger: Color32,
    pub warning: Color32,
    pub success: Color32,
    ink_level: u8,
}

impl Theme {
    pub fn ink(&self, alpha: u8) -> Color32 {
        veil(self.ink_level, alpha)
    }

    /// 0 on a dark theme and 1 on a light one, in between while one fades into the other.
    pub fn lightness(&self) -> f32 {
        1.0 - self.ink_level as f32 / 255.0
    }

    /// What shadows are made of: the darkest tone this theme has.
    pub fn shade(&self) -> Color32 {
        let c = if self.light { self.text } else { self.well };
        if self.light { c } else { Color32::from_rgb(c.r() / 2, c.g() / 2, c.b() / 2) }
    }

    /// A part of a switch that is not chosen: the text sunk into the well, less deep under the pointer.
    pub fn dim(&self, hover: f32) -> Color32 {
        self.sunk(if self.light { 0.68 } else { 0.54 }, hover)
    }

    /// The same for the views in the top bar, which stay faint until the pointer comes.
    pub fn faint(&self, hover: f32) -> Color32 {
        self.sunk(0.25, hover)
    }

    fn sunk(&self, rest: f32, hover: f32) -> Color32 {
        let up = if self.light { 0.85 } else { 0.80 };
        let k = rest + (up - rest) * hover;
        let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * k).round() as u8;
        let (a, b) = (self.well, self.text);
        Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
    }

    pub fn lerp(&self, to: &Theme, t: f32) -> Theme {
        let t = t.clamp(0.0, 1.0);
        let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        let c = |a: Color32, b: Color32| Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()));
        Theme {
            accent: c(self.accent, to.accent),
            accent_bright: c(self.accent_bright, to.accent_bright),
            on_accent: c(self.on_accent, to.on_accent),
            chrome: c(self.chrome, to.chrome),
            elevated: c(self.elevated, to.elevated),
            well: c(self.well, to.well),
            board: c(self.board, to.board),
            button: c(self.button, to.button),
            button_hover: c(self.button_hover, to.button_hover),
            text: c(self.text, to.text),
            text_sec: c(self.text_sec, to.text_sec),
            text_muted: c(self.text_muted, to.text_muted),
            danger: c(self.danger, to.danger),
            warning: c(self.warning, to.warning),
            success: c(self.success, to.success),
            ink_level: m(self.ink_level, to.ink_level),
            ..if t < 0.5 { *self } else { *to }
        }
    }

    pub fn visuals(&self) -> egui::Visuals {
        let mut v = if self.light { egui::Visuals::light() } else { egui::Visuals::dark() };
        v.panel_fill = self.chrome;
        v.window_fill = self.elevated;
        v.extreme_bg_color = self.well;
        v.faint_bg_color = self.ink(12);
        v.code_bg_color = self.well;
        v.hyperlink_color = self.accent_bright;
        v.warn_fg_color = self.warning;
        v.error_fg_color = self.danger;
        let w = &mut v.widgets;
        for (state, fill, border) in [
            (&mut w.noninteractive, self.chrome, LINE),
            (&mut w.inactive, self.well, LINE),
            (&mut w.hovered, self.well, STRONG),
            (&mut w.active, self.well, STRONG),
            (&mut w.open, self.well, STRONG),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = Stroke::new(1.0_f32, self.ink(border));
            state.fg_stroke = Stroke::new(1.0_f32, self.text);
            state.corner_radius = CornerRadius::same(6);
            state.expansion = 0.0;
        }
        v.selection.bg_fill = self.accent.gamma_multiply(0.4);
        v.selection.stroke = Stroke::new(1.0_f32, self.accent_bright);
        v.text_cursor.stroke = Stroke::new(1.5_f32, self.accent_bright);
        v.window_corner_radius = CornerRadius::same(10);
        v.menu_corner_radius = CornerRadius::same(10);
        v.window_stroke = Stroke::new(1.0_f32, self.elevated.blend(self.ink(EDGE)));
        v.popup_shadow = egui::epaint::Shadow {
            offset: [0, 4],
            blur: 16,
            spread: 0,
            color: self.shade().gamma_multiply(if self.light { 0.14 } else { 0.4 }),
        };
        v.window_shadow = v.popup_shadow;
        v
    }
}

const fn c(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

const DARK: Theme = Theme {
    id: "studio",
    name: "Studio",
    light: false,
    accent: c(0x54A7FE),
    accent_bright: c(0x85C4FF),
    on_accent: c(0x06101C),
    chrome: c(0x222222),
    elevated: c(0x2A2A2A),
    well: c(0x171717),
    board: c(0x161616),
    button: c(0x353535),
    button_hover: c(0x424242),
    text: c(0xECECEC),
    text_sec: c(0xBEBEBE),
    text_muted: c(0x9E9E9E),
    danger: c(0xFF8386),
    warning: c(0xFEB354),
    success: c(0x73E0B4),
    ink_level: 255,
};

const LIGHT: Theme = Theme {
    id: "daylight",
    name: "Daylight",
    light: true,
    accent: c(0x1E6DEB),
    accent_bright: c(0x0E4BC2),
    on_accent: c(0xFFFFFF),
    chrome: c(0xE9E9E9),
    elevated: c(0xFAFAFA),
    well: c(0xD9D9D9),
    board: c(0xDADADA),
    button: c(0xD8D8D8),
    button_hover: c(0xC8C8C8),
    text: c(0x1A1A1A),
    text_sec: c(0x444444),
    text_muted: c(0x555555),
    danger: c(0xA20519),
    warning: c(0x925B0C),
    success: c(0x086E53),
    ink_level: 0,
};

const BRAND: Theme = Theme {
    id: "refboard",
    name: "Refboard",
    accent: c(0xF2B233),
    accent_bright: c(0xF7C45A),
    on_accent: c(0x1F1A0E),
    chrome: c(0x323232),
    elevated: c(0x3A3A3A),
    well: c(0x262626),
    board: c(0x1D1D1D),
    button: c(0x464646),
    button_hover: c(0x525252),
    text: c(0xF2F2F2),
    text_sec: c(0xC8C8C8),
    text_muted: c(0xAEAEAE),
    danger: c(0xFF939D),
    warning: c(0xFE9257),
    success: c(0x81EDC6),
    ..DARK
};

/// In the order of the picker: the first row is quiet, the second is colour.
pub const THEMES: &[Theme] = &[
    BRAND,
    DARK,
    Theme {
        id: "carbon",
        name: "Carbon",
        accent: c(0xEEEEEE),
        accent_bright: c(0xFFFFFF),
        on_accent: c(0x0A0A0A),
        chrome: c(0x0A0A0A),
        elevated: c(0x161616),
        well: c(0x000000),
        board: c(0x000000),
        button: c(0x282828),
        button_hover: c(0x3A3A3A),
        text: c(0xFFFFFF),
        text_sec: c(0xD2D2D2),
        text_muted: c(0xACACAC),
        danger: c(0xFF8688),
        warning: c(0xFEC348),
        success: c(0x73ECBC),
        ..DARK
    },
    LIGHT,
    Theme {
        id: "paper",
        name: "Paper",
        accent: c(0x017E88),
        accent_bright: c(0x025763),
        on_accent: c(0xFFFFFF),
        chrome: c(0xF2EBDC),
        elevated: c(0xFDFAF2),
        well: c(0xE5DCC5),
        board: c(0xDEDBD4),
        button: c(0xE3D9C2),
        button_hover: c(0xD5CAB0),
        text: c(0x231F17),
        text_sec: c(0x4E473A),
        text_muted: c(0x5C5446),
        danger: c(0x970818),
        warning: c(0x995814),
        success: c(0x15724F),
        ..LIGHT
    },
    Theme {
        id: "midnight",
        name: "Midnight",
        accent: c(0x75D4EB),
        accent_bright: c(0x9CE5F4),
        on_accent: c(0x09192C),
        chrome: c(0x141B2D),
        elevated: c(0x1E263B),
        well: c(0x0A0F1D),
        board: c(0x0F1117),
        button: c(0x2B344D),
        button_hover: c(0x3C4763),
        text: c(0xEAEEF8),
        text_sec: c(0xBBC4DA),
        text_muted: c(0x98A3BE),
        danger: c(0xFD8692),
        warning: c(0xFBB961),
        success: c(0x7DED9F),
        ..DARK
    },
    Theme {
        id: "forest",
        name: "Forest",
        accent: c(0xBADB78),
        accent_bright: c(0xCEE794),
        on_accent: c(0x172408),
        chrome: c(0x27392F),
        elevated: c(0x2F4438),
        well: c(0x192820),
        board: c(0x181E1B),
        button: c(0x3A5245),
        button_hover: c(0x476153),
        text: c(0xEEF6EF),
        text_sec: c(0xCBD9CD),
        text_muted: c(0xAEC0B1),
        danger: c(0xFE9AA2),
        warning: c(0xFBA060),
        success: c(0x89E5D9),
        ..DARK
    },
    Theme {
        id: "ember",
        name: "Ember",
        accent: c(0xFC9545),
        accent_bright: c(0xFDB677),
        on_accent: c(0x26130A),
        chrome: c(0x281C17),
        elevated: c(0x342620),
        well: c(0x19100D),
        board: c(0x171210),
        button: c(0x46352D),
        button_hover: c(0x5A453C),
        text: c(0xF4EDE6),
        text_sec: c(0xCFC1B4),
        text_muted: c(0xB1A193),
        danger: c(0xF9879E),
        warning: c(0xF1D85B),
        success: c(0x70DFC3),
        ..DARK
    },
    Theme {
        id: "plum",
        name: "Plum",
        accent: c(0xDC94F2),
        accent_bright: c(0xE7B5F7),
        on_accent: c(0x230E2A),
        chrome: c(0x2B1D2C),
        elevated: c(0x382739),
        well: c(0x1D111E),
        board: c(0x181419),
        button: c(0x49354A),
        button_hover: c(0x5D475E),
        text: c(0xF4EDF5),
        text_sec: c(0xD3C3D3),
        text_muted: c(0xB5A2B6),
        danger: c(0xFF887E),
        warning: c(0xF5C761),
        success: c(0x75E7BF),
        ..DARK
    },
    Theme {
        id: "blossom",
        name: "Blossom",
        accent: c(0xC92D84),
        accent_bright: c(0x95175F),
        on_accent: c(0xFFFFFF),
        chrome: c(0xF7E0E6),
        elevated: c(0xFEF6F8),
        well: c(0xEDCDD6),
        board: c(0xE1D8DA),
        button: c(0xEBCAD2),
        button_hover: c(0xE0BAC4),
        text: c(0x2D1C24),
        text_sec: c(0x5B424D),
        text_muted: c(0x6A4F5B),
        danger: c(0x9C1D07),
        warning: c(0x885F07),
        success: c(0x046850),
        ..LIGHT
    },
];

pub fn by_id(id: &str) -> &'static Theme {
    // Fjord became part of Midnight, so nobody who chose it lands on the default
    let id = if id == "fjord" { "midnight" } else { id };
    THEMES.iter().find(|t| t.id == id).unwrap_or(&THEMES[0])
}

thread_local! {
    static CURRENT: Cell<Theme> = const { Cell::new(BRAND) };
    static ON_LIGHT: Cell<bool> = const { Cell::new(false) };
}

pub fn th() -> Theme {
    CURRENT.get()
}

pub fn set(theme: Theme) {
    CURRENT.set(theme);
}

/// Shadows are softer over a light board, whatever the theme is.
pub fn over_light_board() -> bool {
    ON_LIGHT.get()
}

pub fn set_over_light_board(on: bool) {
    ON_LIGHT.set(on);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn lum(c: Color32) -> f32 {
        let f = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    }

    pub(crate) fn contrast(a: Color32, b: Color32) -> f32 {
        let (a, b) = (lum(a), lum(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn every_theme_is_readable() {
        let mut bad = Vec::new();
        for t in THEMES {
            let mut check = |what: &str, fg, bg, min: f32| {
                let k = contrast(fg, bg);
                if k < min {
                    bad.push(format!("{} {what}: {k:.2} < {min}", t.id));
                }
            };
            for (name, bg) in [("chrome", t.chrome), ("elevated", t.elevated), ("well", t.well), ("button", t.button)] {
                check(&format!("text/{name}"), t.text, bg, 7.0);
                check(&format!("text_sec/{name}"), t.text_sec, bg, 4.5);
                check(&format!("text_muted/{name}"), t.text_muted, bg, if name == "button" { 4.2 } else { 4.5 });
            }
            check("dim/well", t.dim(0.0), t.well, 4.5);
            check("text/button_hover", t.text, t.button_hover, 6.0);
            check("text_sec/button_hover", t.text_sec, t.button_hover, 4.2);
            for (name, bg) in [("chrome", t.chrome), ("elevated", t.elevated)] {
                for (what, a) in [("hover", HOVER), ("select", SELECT)] {
                    check(&format!("text/{name} {what}"), t.text, bg.blend(t.ink(a)), 6.0);
                    check(&format!("text_sec/{name} {what}"), t.text_sec, bg.blend(t.ink(a)), 4.5);
                    check(&format!("accent_bright/{name} {what}"), t.accent_bright, bg.blend(t.ink(a)), 4.5);
                }
            }
            for (name, bg) in [("chrome", t.chrome), ("elevated", t.elevated)] {
                check(&format!("accent_bright/{name}"), t.accent_bright, bg, 4.5);
                for (n, col) in [("danger", t.danger), ("warning", t.warning), ("success", t.success)] {
                    check(&format!("{n}/{name}"), col, bg, 4.5);
                }
            }
            check("on_accent/accent", t.on_accent, t.accent, 4.5);
            check("on_accent/accent hover", t.on_accent, t.accent.lerp_to_gamma(t.accent_bright, 0.6), 4.5);
            check("accent_bright/thumb", t.accent_bright, if t.light { t.elevated } else { t.button_hover }, 4.5);
            let (ink, soft, line, title) = if t.light { (0x1E1E1E, 0x5B5B66, 0x858591, 50) } else { (0xECECEF, 0xA0A0AA, 0x5A5A68, 0xA8) };
            check("outline/board", if t.light { t.accent_bright } else { t.accent }, t.board, 3.0);
            check("ink/board", c(ink), t.board, 7.0);
            check("soft ink/board", c(soft), t.board, 4.5);
            check("line/board", c(line), t.board, 2.4);
            check("frame title/board", Color32::from_gray(title), t.board, 4.5);
            for (name, bg) in [("chrome", t.chrome), ("elevated", t.elevated), ("well", t.well)] {
                check(&format!("accent/{name}"), t.accent, bg, 3.0);
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn lines_are_as_strong_as_they_say() {
        for a in [HOVER, LINE, SELECT, EDGE, STRONG] {
            let want = 0x3A as f32 + (255.0 - 0x3A as f32) * a as f32 / 255.0;
            let got = Color32::from_gray(0x3A).blend(BRAND.ink(a)).r() as f32;
            assert!((got - want).abs() <= 1.5, "{a}: {got}, not {want}");
        }
    }

    #[test]
    fn surfaces_do_not_colour_the_images_on_them() {
        for t in THEMES {
            for s in [t.chrome, t.elevated, t.well, t.button, t.button_hover] {
                let tint = s.r().max(s.g()).max(s.b()) - s.r().min(s.g()).min(s.b());
                let most = if matches!(t.id, "refboard" | "studio" | "carbon" | "daylight") { 0 } else { 40 };
                assert!(tint <= most, "{}: {s:?} is tinted by {tint}", t.id);
            }
            let b = t.board;
            let tint = b.r().max(b.g()).max(b.b()) - b.r().min(b.g()).min(b.b());
            assert!(tint <= if t.chrome.r() == t.chrome.b() { 0 } else { 10 }, "{}: the board is tinted by {tint}", t.id);
            assert!(lum(b) < lum(t.chrome), "{}: the board is not the lowest layer", t.id);
        }
    }

    #[test]
    fn ids_are_unique_and_fades_end_exactly() {
        for (i, a) in THEMES.iter().enumerate() {
            assert_eq!(by_id(a.id), a);
            assert!(THEMES[i + 1..].iter().all(|b| b.id != a.id));
            assert_eq!(DARK.lerp(a, 1.0), *a);
            assert_eq!(a.lerp(&LIGHT, 0.0), *a);
        }
        assert_eq!(LIGHT.ink(40), Color32::from_black_alpha(40));
        assert_eq!(by_id("no-such-theme").id, "refboard");
        assert_eq!(by_id("fjord").id, "midnight");
        assert_eq!(THEMES.len(), 10);
        assert!(THEMES.iter().all(|t| t.lightness() == t.light as u8 as f32));
        assert_eq!(THEMES[0].board, c(0x1D1D1D), "boards of the default theme look as they did");
        assert!(THEMES.iter().filter(|t| t.light).count() >= 3);
    }
}
