//! Calendar colors: parsing, default palette, tint alpha with an AA guarantee.
//! Pure functions, no widgets.

use iced::Color;

use super::tokens::{CALENDAR_PALETTE, Tokens};

/// Parse `#RGB`, `#RRGGBB` or `#RRGGBBAA` (alpha is dropped; iPhone sends `#RRGGBBFF`).
pub fn parse_color(s: &str) -> Option<Color> {
    let hex = s.trim().strip_prefix('#')?;
    if !hex.is_ascii() {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    let (r, g, b) = match hex.len() {
        3 => {
            let n = |i: usize| u8::from_str_radix(&hex[i..i + 1], 16).ok().map(|v| v * 17);
            (n(0)?, n(1)?, n(2)?)
        }
        6 | 8 => (byte(0)?, byte(2)?, byte(4)?),
        _ => return None,
    };
    if hex.len() == 8 {
        byte(6)?; // validate alpha digits
    }
    Some(Color::from_rgb8(r, g, b))
}

/// Stable default color for a calendar without a usable color (FNV-1a over the URL).
pub fn default_color(calendar_url: &str) -> Color {
    let mut h: u32 = 0x811c_9dc5;
    for b in calendar_url.bytes() {
        h ^= u32::from(b);
        h = h.wrapping_mul(0x0100_0193);
    }
    CALENDAR_PALETTE[h as usize % CALENDAR_PALETTE.len()]
}

/// Color from the server value, falling back to [`default_color`].
pub fn resolve_color(server_color: Option<&str>, calendar_url: &str) -> Color {
    server_color
        .and_then(parse_color)
        .unwrap_or_else(|| default_color(calendar_url))
}

fn linear(c: f32) -> f32 {
    if c <= 0.03928 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// WCAG 2.x relative luminance (alpha ignored).
pub fn luminance(c: Color) -> f32 {
    0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
}

/// WCAG 2.x contrast ratio of two opaque colors (1.0 ..= 21.0).
pub fn contrast(a: Color, b: Color) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Source-over: `over` (with its alpha) on top of an opaque `under`.
pub fn composite(over: Color, under: Color) -> Color {
    let a = over.a;
    Color::from_rgb(
        over.r * a + under.r * (1.0 - a),
        over.g * a + under.g * (1.0 - a),
        over.b * a + under.b * (1.0 - a),
    )
}

/// Minimum contrast for text (WCAG AA, normal size).
pub const AA: f32 = 4.5;

/// Colors derived from one calendar color for one theme.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CalendarPaint {
    /// Solid bar on the chip's left edge, dots, travel text accents.
    pub bar: Color,
    /// Translucent chip background (composite over `bg_default` to read it).
    pub tint: Color,
    /// 1px hover outline.
    pub hover_line: Color,
    /// Travel-time stripe.
    pub stripe: Color,
    /// Alpha actually used for `tint` (standard, or reduced to keep AA).
    pub tint_alpha: f32,
}

/// Minimum contrast for non-text marks such as the chip bar (WCAG 1.4.11).
pub const NON_TEXT: f32 = 3.0;

/// A calendar color as a dot or bar on the page of `t` (lifted in dark mode only).
pub fn mark_color(color: Color, t: &Tokens) -> Color {
    if t.is_dark {
        lift_for_dark(color, t.bg_default)
    } else {
        color
    }
}

/// Dark mode only (PRP dark-mode Q3): a very dark calendar color would vanish
/// into the page, so mix it toward white until the bar is 3:1 against `bg`.
/// The server's color is never changed; light mode and the tint keep it as is.
pub fn lift_for_dark(color: Color, bg: Color) -> Color {
    if contrast(color, bg) >= NON_TEXT {
        return color;
    }
    let mut out = color;
    for step in 1..=20 {
        if contrast(out, bg) >= NON_TEXT {
            break;
        }
        let k = step as f32 * 0.05;
        out = Color::from_rgb(
            color.r + (1.0 - color.r) * k,
            color.g + (1.0 - color.g) * k,
            color.b + (1.0 - color.b) * k,
        );
    }
    out
}

impl CalendarPaint {
    pub fn new(color: Color, t: &Tokens) -> Self {
        let (std_tint, hover) = if t.is_dark {
            (0x3d, 0x99)
        } else {
            (0x29, 0x80)
        };
        let with = |a: f32| Color { a, ..color };
        let ok = |a: u32| {
            let bg = composite(with(a as f32 / 255.0), t.bg_default);
            contrast(t.fg_default, bg) >= AA && contrast(t.fg_muted, bg) >= AA
        };
        let mut alpha = std_tint;
        while alpha > 0 && !ok(alpha) {
            alpha -= 1;
        }
        Self {
            bar: if t.is_dark {
                lift_for_dark(color, t.bg_default)
            } else {
                color
            },
            tint: with(alpha as f32 / 255.0),
            hover_line: with(hover as f32 / 255.0),
            stripe: with(0x1a as f32 / 255.0),
            tint_alpha: alpha as f32 / 255.0,
        }
    }

    /// Chip background for a hidden calendar: (background, text/bar color).
    pub fn hidden(t: &Tokens) -> (Color, Color) {
        (t.bg_neutral_muted, t.fg_disabled)
    }

    /// The opaque color the tinted chip shows over the page background.
    pub fn flattened(&self, t: &Tokens) -> Color {
        composite(self.tint, t.bg_default)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tokens::{DARK, LIGHT};
    use super::*;

    #[test]
    fn parses_hex_forms() {
        assert_eq!(parse_color("#fff"), Some(Color::WHITE));
        assert_eq!(parse_color("#0969da"), Some(Color::from_rgb8(9, 105, 218)));
        // iPhone style: alpha is dropped
        assert_eq!(
            parse_color("#0969DAFF"),
            Some(Color::from_rgb8(9, 105, 218))
        );
        assert_eq!(parse_color(" #000 "), Some(Color::BLACK));
    }

    #[test]
    fn rejects_bad_colors() {
        for bad in [
            "",
            "#",
            "0969da",
            "#12",
            "#12345",
            "#1234567",
            "#gg0000",
            "#00000g00",
            "#ééé",
        ] {
            assert_eq!(parse_color(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn default_color_is_stable_and_from_palette() {
        let url = "https://cal.example/user/work/";
        assert_eq!(default_color(url), default_color(url));
        assert!(CALENDAR_PALETTE.contains(&default_color(url)));
        let distinct: std::collections::HashSet<_> = (0..60)
            .map(|i| format!("{:?}", default_color(&format!("https://x/{i}"))))
            .collect();
        assert!(distinct.len() >= 4, "palette poorly spread");
    }

    #[test]
    fn resolve_falls_back() {
        let url = "https://x/y";
        assert_eq!(resolve_color(Some("#fff"), url), Color::WHITE);
        assert_eq!(resolve_color(Some("nope"), url), default_color(url));
        assert_eq!(resolve_color(None, url), default_color(url));
    }

    #[test]
    fn wcag_reference_values() {
        assert!((contrast(Color::BLACK, Color::WHITE) - 21.0).abs() < 1e-3);
        assert!((contrast(Color::WHITE, Color::WHITE) - 1.0).abs() < 1e-6);
        // #767676 on white is the classic 4.54:1
        let grey = Color::from_rgb8(0x76, 0x76, 0x76);
        assert!((contrast(grey, Color::WHITE) - 4.54).abs() < 0.01);
    }

    #[test]
    fn composite_blends() {
        let half = Color {
            a: 0.5,
            ..Color::BLACK
        };
        let c = composite(half, Color::WHITE);
        assert!((c.r - 0.5).abs() < 1e-6);
        assert_eq!(composite(Color::BLACK, Color::WHITE), Color::BLACK);
    }

    #[test]
    fn standard_palette_keeps_standard_alpha_and_aa() {
        for t in [&LIGHT, &DARK] {
            for color in CALENDAR_PALETTE {
                let p = CalendarPaint::new(color, t);
                let std = if t.is_dark { 0x3d } else { 0x29 } as f32 / 255.0;
                assert!(
                    (p.tint_alpha - std).abs() < 1e-6,
                    "{color:?} dark={}",
                    t.is_dark
                );
                let bg = p.flattened(t);
                assert!(contrast(t.fg_default, bg) >= AA);
                assert!(contrast(t.fg_muted, bg) >= AA);
            }
        }
    }

    #[test]
    fn every_grid_color_gets_readable_text() {
        let steps: Vec<u8> = (0..=255).step_by(17).collect();
        for t in [&LIGHT, &DARK] {
            for &r in &steps {
                for &g in &steps {
                    for &b in &steps {
                        let p = CalendarPaint::new(Color::from_rgb8(r, g, b), t);
                        let bg = p.flattened(t);
                        assert!(contrast(t.fg_default, bg) >= AA, "{r},{g},{b}");
                        assert!(contrast(t.fg_muted, bg) >= AA, "{r},{g},{b} muted");
                    }
                }
            }
        }
    }

    #[test]
    fn dark_bar_is_visible_for_any_color_and_light_is_untouched() {
        let steps: Vec<u8> = (0..=255).step_by(17).collect();
        for &r in &steps {
            for &g in &steps {
                for &b in &steps {
                    let c = Color::from_rgb8(r, g, b);
                    let dark = CalendarPaint::new(c, &DARK);
                    assert!(
                        contrast(dark.bar, DARK.bg_default) >= NON_TEXT,
                        "{r},{g},{b}"
                    );
                    assert_eq!(CalendarPaint::new(c, &LIGHT).bar, c);
                }
            }
        }
        // A color that is already visible is not changed.
        let blue = Color::from_rgb8(0x58, 0xa6, 0xff);
        assert_eq!(CalendarPaint::new(blue, &DARK).bar, blue);
    }

    #[test]
    fn chrome_text_is_readable_in_both_modes() {
        for t in [&LIGHT, &DARK] {
            for bg in [t.bg_default, t.bg_muted, t.overlay] {
                assert!(contrast(t.fg_default, bg) >= AA);
                assert!(contrast(t.fg_muted, bg) >= AA, "muted dark={}", t.is_dark);
            }
            assert!(contrast(t.border_default, t.bg_default) >= 1.2);
        }
    }
}
