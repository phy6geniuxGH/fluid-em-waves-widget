//! Dark and Light theme tokens (WCAG 2.1 verified) mapped to `egui::Visuals`.
//!
//! All hex values match `docs/UX.md` section 5.

use eframe::egui::{self, Color32, Stroke, Visuals};

/// Active UI theme mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Theme {
    #[default]
    Dark,
    #[allow(dead_code)] // Constructed by c0003-controls theme toggle and settings loader.
    Light,
}

/// Complete color token set for a UI theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeTokens {
    pub bg_canvas: Color32,
    pub bg_surface: Color32,
    pub bg_elevated: Color32,
    pub bg_hover: Color32,
    pub border: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub icon_default: Color32,
    pub icon_active: Color32,
    pub accent: Color32,
    pub accent_em: Color32,
    pub danger: Color32,
}

impl ThemeTokens {
    /// Dark theme tokens (default).
    pub const DARK: Self = Self {
        bg_canvas: Color32::from_rgb(0x0B, 0x0E, 0x14),
        bg_surface: Color32::from_rgb(0x14, 0x19, 0x22),
        bg_elevated: Color32::from_rgb(0x1E, 0x25, 0x32),
        bg_hover: Color32::from_rgb(0x28, 0x31, 0x42),
        border: Color32::from_rgb(0x6E, 0x7F, 0x99),
        text_primary: Color32::from_rgb(0xF1, 0xF5, 0xF9),
        text_secondary: Color32::from_rgb(0xA7, 0xB4, 0xC7),
        icon_default: Color32::from_rgb(0xCB, 0xD5, 0xE1),
        icon_active: Color32::from_rgb(0x0B, 0x0E, 0x14),
        accent: Color32::from_rgb(0x38, 0xBD, 0xF8),
        accent_em: Color32::from_rgb(0xF5, 0x9E, 0x0B),
        danger: Color32::from_rgb(0xF8, 0x71, 0x71),
    };

    /// Light theme tokens.
    pub const LIGHT: Self = Self {
        bg_canvas: Color32::from_rgb(0xF8, 0xFA, 0xFC),
        bg_surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
        bg_elevated: Color32::from_rgb(0xF1, 0xF5, 0xF9),
        bg_hover: Color32::from_rgb(0xE2, 0xE8, 0xF0),
        border: Color32::from_rgb(0x64, 0x74, 0x8B),
        text_primary: Color32::from_rgb(0x0F, 0x17, 0x2A),
        text_secondary: Color32::from_rgb(0x47, 0x55, 0x69),
        icon_default: Color32::from_rgb(0x1E, 0x29, 0x3B),
        icon_active: Color32::from_rgb(0xFF, 0xFF, 0xFF),
        accent: Color32::from_rgb(0x03, 0x69, 0xA1),
        accent_em: Color32::from_rgb(0xB4, 0x53, 0x09),
        danger: Color32::from_rgb(0xB9, 0x1C, 0x1C),
    };
}

impl Theme {
    /// Stable lowercase key persisted in `settings.appearance.theme`.
    #[cfg_attr(not(test), allow(dead_code))]
    pub const fn as_key(self) -> &'static str {
        match self {
            Theme::Dark => "dark",
            Theme::Light => "light",
        }
    }

    /// Parses a persisted theme key (`"dark"`, `"light"`, `"system"` -> `Dark` fallback).
    /// Unknown keys fall back to `Theme::Dark`.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn from_key(key: &str) -> Self {
        if key.eq_ignore_ascii_case("light") {
            Theme::Light
        } else {
            // `"dark"`, `"system"`, and any unknown key resolve to Dark until OS theme query lands.
            Theme::Dark
        }
    }

    /// Toggles between Dark and Light themes (`T` shortcut).
    #[cfg_attr(not(test), allow(dead_code))]
    pub const fn toggle(self) -> Self {
        match self {
            Theme::Dark => Theme::Light,
            Theme::Light => Theme::Dark,
        }
    }

    /// Returns the color token table for this theme.
    pub const fn tokens(self) -> ThemeTokens {
        match self {
            Theme::Dark => ThemeTokens::DARK,
            Theme::Light => ThemeTokens::LIGHT,
        }
    }

    /// Builds `egui::Visuals` configured with this theme's tokens.
    pub fn to_visuals(self) -> Visuals {
        let t = self.tokens();
        let mut visuals = match self {
            Theme::Dark => Visuals::dark(),
            Theme::Light => Visuals::light(),
        };

        visuals.override_text_color = Some(t.text_primary);
        visuals.panel_fill = t.bg_surface;
        visuals.window_fill = t.bg_surface;
        visuals.faint_bg_color = t.bg_elevated;
        visuals.extreme_bg_color = t.bg_canvas;
        visuals.window_stroke = Stroke::new(1.0, t.border);
        visuals.selection.bg_fill = t.accent;
        visuals.selection.stroke = Stroke::new(1.5, t.icon_active);
        visuals.hyperlink_color = t.accent;
        visuals.warn_fg_color = t.accent_em;
        visuals.error_fg_color = t.danger;

        visuals.widgets.noninteractive.bg_fill = t.bg_surface;
        visuals.widgets.noninteractive.weak_bg_fill = t.bg_surface;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, t.border);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, t.text_secondary);

        visuals.widgets.inactive.bg_fill = t.bg_elevated;
        visuals.widgets.inactive.weak_bg_fill = t.bg_elevated;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, t.border);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.5, t.icon_default);

        visuals.widgets.hovered.bg_fill = t.bg_hover;
        visuals.widgets.hovered.weak_bg_fill = t.bg_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, t.border);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.5, t.text_primary);

        visuals.widgets.active.bg_fill = t.accent;
        visuals.widgets.active.weak_bg_fill = t.accent;
        visuals.widgets.active.bg_stroke = Stroke::new(1.5, t.accent);
        visuals.widgets.active.fg_stroke = Stroke::new(1.5, t.icon_active);

        visuals.widgets.open.bg_fill = t.bg_elevated;
        visuals.widgets.open.weak_bg_fill = t.bg_elevated;
        visuals.widgets.open.bg_stroke = Stroke::new(1.0, t.accent);
        visuals.widgets.open.fg_stroke = Stroke::new(1.5, t.text_primary);

        visuals
    }

    /// Applies this theme's visuals to an `egui::Context`.
    pub fn apply(self, ctx: &egui::Context) {
        ctx.set_visuals(self.to_visuals());
    }
}

/// Computes the WCAG 2.1 relative luminance of an sRGB `Color32` in `[0.0, 1.0]`.
#[cfg(test)]
pub(crate) fn relative_luminance(c: Color32) -> f64 {
    fn linearize(channel: u8) -> f64 {
        let s = f64::from(channel) / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * linearize(c.r()) + 0.7152 * linearize(c.g()) + 0.0722 * linearize(c.b())
}

/// Computes the WCAG 2.1 contrast ratio between two opaque sRGB colors (`1.0..=21.0`).
#[cfg(test)]
pub(crate) fn contrast_ratio(fg: Color32, bg: Color32) -> f64 {
    let l1 = relative_luminance(fg);
    let l2 = relative_luminance(bg);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_theme_wcag(name: &str, t: ThemeTokens) {
        let text_pairs: [(&str, Color32, Color32); 9] = [
            ("text_primary on bg_surface", t.text_primary, t.bg_surface),
            ("text_primary on bg_elevated", t.text_primary, t.bg_elevated),
            ("text_primary on bg_canvas", t.text_primary, t.bg_canvas),
            (
                "text_secondary on bg_surface",
                t.text_secondary,
                t.bg_surface,
            ),
            (
                "text_secondary on bg_elevated",
                t.text_secondary,
                t.bg_elevated,
            ),
            ("text_secondary on bg_hover", t.text_secondary, t.bg_hover),
            ("accent on bg_surface", t.accent, t.bg_surface),
            ("accent_em on bg_surface", t.accent_em, t.bg_surface),
            ("danger on bg_surface", t.danger, t.bg_surface),
        ];

        for (label, fg, bg) in text_pairs {
            let ratio = contrast_ratio(fg, bg);
            assert!(
                ratio >= 4.5,
                "{name} text pair `{label}` failed WCAG AA (4.5:1): got {ratio:.2}:1"
            );
        }

        let non_text_pairs: [(&str, Color32, Color32); 10] = [
            ("icon_default on bg_surface", t.icon_default, t.bg_surface),
            ("icon_default on bg_elevated", t.icon_default, t.bg_elevated),
            ("icon_default on bg_hover", t.icon_default, t.bg_hover),
            ("icon_active on accent", t.icon_active, t.accent),
            ("icon_active on accent_em", t.icon_active, t.accent_em),
            ("danger (close hover) on bg_hover", t.danger, t.bg_hover),
            ("border on bg_surface", t.border, t.bg_surface),
            ("border on bg_elevated", t.border, t.bg_elevated),
            ("border on bg_hover", t.border, t.bg_hover),
            ("border on bg_canvas", t.border, t.bg_canvas),
        ];

        for (label, fg, bg) in non_text_pairs {
            let ratio = contrast_ratio(fg, bg);
            assert!(
                ratio >= 3.0,
                "{name} non-text pair `{label}` failed WCAG 1.4.11 (3.0:1): got {ratio:.2}:1"
            );
        }
    }

    #[test]
    fn dark_theme_passes_wcag_2_1() {
        assert_theme_wcag("Dark", Theme::Dark.tokens());
    }

    #[test]
    fn light_theme_passes_wcag_2_1() {
        assert_theme_wcag("Light", Theme::Light.tokens());
    }

    #[test]
    fn theme_key_round_trip_fallback_and_toggle() {
        for t in [Theme::Dark, Theme::Light] {
            assert_eq!(Theme::from_key(t.as_key()), t);
        }
        assert_eq!(Theme::from_key("LIGHT"), Theme::Light);
        assert_eq!(Theme::from_key("dark"), Theme::Dark);
        assert_eq!(Theme::from_key("system"), Theme::Dark);
        assert_eq!(Theme::from_key("unknown"), Theme::Dark);
        assert_eq!(Theme::Dark.toggle(), Theme::Light);
        assert_eq!(Theme::Light.toggle(), Theme::Dark);
    }

    #[test]
    fn visuals_map_surface_and_accent_tokens() {
        for theme in [Theme::Dark, Theme::Light] {
            let tokens = theme.tokens();
            let visuals = theme.to_visuals();
            assert_eq!(visuals.panel_fill, tokens.bg_surface);
            assert_eq!(visuals.window_fill, tokens.bg_surface);
            assert_eq!(visuals.extreme_bg_color, tokens.bg_canvas);
            assert_eq!(visuals.selection.bg_fill, tokens.accent);
            assert_eq!(visuals.override_text_color, Some(tokens.text_primary));
        }
    }
}
