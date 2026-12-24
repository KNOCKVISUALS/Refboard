//! Colour themes. Every piece of chrome reads its colours from here through [`th`].

use eframe::egui::{self, Color32, CornerRadius, Stroke};
use std::cell::Cell;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub id: &'static str,
    pub name: &'static str,
    pub light: bool,
    pub accent: Color32,
    /// Accent for text, icons and outlines on chrome (darker than `accent` on light themes).
    pub accent_bright: Color32,
    /// Text and icons on top of an `accent` fill.
    pub on_accent: Color32,
    /// Top bar, tool rail and inspector.
    pub chrome: Color32,
    /// Menus, dialogs, cards.
    pub elevated: Color32,
    /// Text fields, slider tracks, segmented-control wells.
    pub well: Color32,
    /// Resting and hovered buttons.
    pub button: Color32,
    pub button_hover: Color32,
    pub text: Color32,
    pub text_sec: Color32,
    pub text_muted: Color32,
    pub danger: Color32,
    pub warning: Color32,
    pub success: Color32,
    /// Grey level behind [`Theme::ink`].
    ink_level: u8,
}

impl Theme {
    /// Translucent overlay that is visible on this theme's surfaces: white on dark, black on light.
    /// Used for hairlines, hover fills and icon tints on chrome.
    pub fn ink(&self, alpha: u8) -> Color32 {
        match self.ink_level {
            255 => Color32::from_white_alpha(alpha),
            g => Color32::from_rgba_unmultiplied(g, g, g, alpha),
        }
    }

    /// Blend towards `to`, for cross-fades.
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

    /// egui's own widgets (text fields, sliders, dialogs) in this theme.
    pub fn visuals(&self) -> egui::Visuals {
        let mut v = if self.light { egui::Visuals::light() } else { egui::Visuals::dark() };
        v.panel_fill = self.chrome;
        v.window_fill = self.elevated;
        v.extreme_bg_color = self.well;
        v.faint_bg_color = self.ink(8);
        v.code_bg_color = self.well;
        v.hyperlink_color = self.accent_bright;
        v.warn_fg_color = self.warning;
        v.error_fg_color = self.danger;
        let w = &mut v.widgets;
        for (state, fill, border, text) in [
            (&mut w.noninteractive, self.chrome, 20, self.text),
            (&mut w.inactive, self.button, 18, self.text),
            (&mut w.hovered, self.button_hover, 34, self.text),
            (&mut w.active, self.button_hover, 48, self.text),
            (&mut w.open, self.button_hover, 34, self.text),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = Stroke::new(1.0_f32, self.ink(border));
            state.fg_stroke = Stroke::new(1.0_f32, text);
            state.corner_radius = CornerRadius::same(6);
        }
        v.selection.bg_fill = self.accent.gamma_multiply(0.32);
        v.selection.stroke = Stroke::new(1.0_f32, self.accent_bright);
        v.window_corner_radius = CornerRadius::same(12);
        v.menu_corner_radius = CornerRadius::same(10);
        v.window_stroke = Stroke::new(1.0_f32, self.ink(28));
        let shadow = |y, blur, a| egui::epaint::Shadow {
            offset: [0, y],
            blur,
            spread: 0,
            color: Color32::from_black_alpha(if self.light { a / 3 } else { a }),
        };
        v.popup_shadow = shadow(6, 18, 120);
        v.window_shadow = shadow(12, 32, 140);
        v
    }
}

const fn c(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

const DARK: Theme = Theme {
    id: "studio",
    name: "Studio Dark",
    light: false,
    accent: c(0x2B89B0),
    accent_bright: c(0x42A6CE),
    on_accent: c(0xFFFFFF),
    chrome: c(0x222222),
    elevated: c(0x282828),
    well: c(0x181818),
    button: c(0x2D2D2D),
    button_hover: c(0x3A3A3A),
    text: c(0xE8E8EC),
    text_sec: c(0x9A9AA4),
    text_muted: c(0x7C7C87),
    danger: c(0xDF5A5A),
    warning: c(0xD8A04A),
    success: c(0x45B27C),
    ink_level: 255,
};

const LIGHT: Theme = Theme {
    id: "daylight",
    name: "Daylight",
    light: true,
    accent: c(0x2F6FED),
    accent_bright: c(0x1F5BD0),
    on_accent: c(0xFFFFFF),
    chrome: c(0xF4F5F7),
    elevated: c(0xFFFFFF),
    well: c(0xE6E8EC),
    button: c(0xEBEDF0),
    button_hover: c(0xDDE0E5),
    text: c(0x1D2026),
    text_sec: c(0x555B66),
    text_muted: c(0x737985),
    danger: c(0xC93A3A),
    warning: c(0x9A6410),
    success: c(0x1F7F50),
    ink_level: 0,
};

/// The house theme. Neutral mid grey, as in a viewing booth, so the chrome never tints the colours
/// being judged; the accent is the yellow note from the mark. See DESIGN.md.
const BRAND: Theme = Theme {
    id: "refboard",
    name: "Refboard",
    accent: c(0xF2B233),
    accent_bright: c(0xF7C45A),
    on_accent: c(0x1F1A0E),
    chrome: c(0x383838),
    elevated: c(0x404040),
    well: c(0x2A2A2A),
    button: c(0x484848),
    button_hover: c(0x565656),
    text: c(0xF5F5F5),
    text_sec: c(0xC4C4C4),
    text_muted: c(0xA3A3A3),
    danger: c(0xFF8585),
    warning: c(0xFF9F5A),
    success: c(0x7CCB9A),
    ..DARK
};

/// The first one is the default.
pub const THEMES: &[Theme] = &[
    BRAND,
    DARK,
    Theme {
        id: "midnight",
        name: "Midnight",
        accent: c(0x3F7CB8),
        accent_bright: c(0x8FC1EE),
        chrome: c(0x141829),
        elevated: c(0x1B2036),
        well: c(0x0D101D),
        button: c(0x222842),
        button_hover: c(0x2E3657),
        text: c(0xE6E9F7),
        text_sec: c(0x9BA3C4),
        text_muted: c(0x7780A6),
        ..DARK
    },
    Theme {
        id: "carbon",
        name: "Carbon",
        accent: c(0x6E6E78),
        accent_bright: c(0xD4D4DC),
        chrome: c(0x0A0A0B),
        elevated: c(0x131315),
        well: c(0x000000),
        button: c(0x1B1B1E),
        button_hover: c(0x29292D),
        text: c(0xF2F2F4),
        text_sec: c(0x9C9CA4),
        text_muted: c(0x76767E),
        ..DARK
    },
    Theme {
        id: "fjord",
        name: "Fjord",
        accent: c(0x4F7F9F),
        accent_bright: c(0x88C0D0),
        chrome: c(0x2B303B),
        elevated: c(0x343A47),
        well: c(0x222630),
        button: c(0x3B4252),
        button_hover: c(0x4A5367),
        text: c(0xECEFF4),
        text_sec: c(0xB0B9C9),
        text_muted: c(0x9099AA),
        danger: c(0xE07A84),
        warning: c(0xEBCB8B),
        success: c(0xA3BE8C),
        ..DARK
    },
    Theme {
        id: "ember",
        name: "Ember",
        accent: c(0xC25A2B),
        accent_bright: c(0xF29A62),
        chrome: c(0x231D1A),
        elevated: c(0x2C2521),
        well: c(0x191412),
        button: c(0x352C27),
        button_hover: c(0x453932),
        text: c(0xF3EAE3),
        text_sec: c(0xB3A398),
        text_muted: c(0x8F8076),
        ..DARK
    },
    Theme {
        id: "forest",
        name: "Forest",
        accent: c(0x3A8A5F),
        accent_bright: c(0x74C69A),
        chrome: c(0x18211C),
        elevated: c(0x1F2A24),
        well: c(0x101713),
        button: c(0x27342C),
        button_hover: c(0x34453B),
        text: c(0xE6EFE9),
        text_sec: c(0x9DB0A4),
        text_muted: c(0x7B8F83),
        ..DARK
    },
    Theme {
        id: "plum",
        name: "Plum",
        accent: c(0x9B59C6),
        accent_bright: c(0xCF9BF0),
        chrome: c(0x211A28),
        elevated: c(0x2A2133),
        well: c(0x17121D),
        button: c(0x33293E),
        button_hover: c(0x433651),
        text: c(0xF0E8F6),
        text_sec: c(0xAE9FBC),
        text_muted: c(0x8B7D9A),
        ..DARK
    },
    LIGHT,
    Theme {
        id: "paper",
        name: "Paper",
        accent: c(0x3A3F45),
        accent_bright: c(0x2A2E33),
        chrome: c(0xECEDEA),
        elevated: c(0xFAFAF8),
        well: c(0xDEDFDB),
        button: c(0xE2E3DF),
        button_hover: c(0xD2D4CF),
        text: c(0x1F2123),
        text_sec: c(0x54585C),
        text_muted: c(0x6E7276),
        ..LIGHT
    },
];

/// Look a theme up by its saved id; unknown ids get the default.
pub fn by_id(id: &str) -> &'static Theme {
    THEMES.iter().find(|t| t.id == id).unwrap_or(&THEMES[0])
}

thread_local!(static CURRENT: Cell<Theme> = const { Cell::new(BRAND) });

/// The active theme.
pub fn th() -> Theme {
    CURRENT.get()
}

pub fn set(theme: Theme) {
    CURRENT.set(theme);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lum(c: Color32) -> f32 {
        let f = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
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
                check(&format!("text_muted/{name}"), t.text_muted, bg, 3.0);
            }
            check("text/button_hover", t.text, t.button_hover, 6.0);
            for (name, bg) in [("chrome", t.chrome), ("elevated", t.elevated)] {
                check(&format!("accent_bright/{name}"), t.accent_bright, bg, 4.5);
                for (n, col) in [("danger", t.danger), ("warning", t.warning), ("success", t.success)] {
                    check(&format!("{n}/{name}"), col, bg, 3.0);
                }
            }
            check("on_accent/accent", t.on_accent, t.accent, 3.5);
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn ids_are_unique_and_fades_end_exactly() {
        for (i, a) in THEMES.iter().enumerate() {
            assert_eq!(by_id(a.id), a);
            assert!(THEMES[i + 1..].iter().all(|b| b.id != a.id));
            assert_eq!(DARK.lerp(a, 1.0), *a);
            assert_eq!(a.lerp(&LIGHT, 0.0), *a);
        }
        assert_eq!(DARK.ink(40), Color32::from_white_alpha(40));
        assert_eq!(LIGHT.ink(40), Color32::from_black_alpha(40));
        assert_eq!(by_id("no-such-theme").id, "refboard");
        assert!(THEMES.iter().filter(|t| t.light).count() >= 2);
    }
}
