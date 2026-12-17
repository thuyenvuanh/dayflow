//! OPS-8 (PRP `splash`, design v5 `SplashOptions` B / `SplashSpec`): what the startup splash looks
//! like. The art is pre-rendered (logo + "Dayflow", no border: DWM draws the
//! round corners, shadow and 1 px border), one PNG per theme and scale. The
//! Win32 window that shows it lives in `crate::splash_win`.

use iced::Color;

use super::tokens::{DARK, LIGHT, Tokens};

/// Logical size at 100 %.
pub const WIDTH: f32 = 360.0;
pub const HEIGHT: f32 = 220.0;

/// One pre-rendered PNG: `scale` x (`WIDTH` x `HEIGHT`) pixels.
#[derive(Debug, Clone, Copy)]
pub struct Art {
    pub scale: f32,
    pub png: &'static [u8],
}

macro_rules! art {
    ($theme:literal, $scale:literal, $value:expr) => {
        Art {
            scale: $value,
            png: include_bytes!(concat!(
                "../../../assets/splash/dayflow-splash-",
                $theme,
                "-",
                $scale,
                "x.png"
            )),
        }
    };
}

const LIGHT_ART: [Art; 4] = [
    art!("light", "1", 1.0),
    art!("light", "1.25", 1.25),
    art!("light", "1.5", 1.5),
    art!("light", "2", 2.0),
];

const DARK_ART: [Art; 4] = [
    art!("dark", "1", 1.0),
    art!("dark", "1.25", 1.25),
    art!("dark", "1.5", 1.5),
    art!("dark", "2", 2.0),
];

fn tokens(dark: bool) -> &'static Tokens {
    if dark { &DARK } else { &LIGHT }
}

/// The art for a monitor at `scale` (DPI / 96): the exported scale when there
/// is one, else the next larger one (drawn a little smaller stays sharp), else
/// the largest.
pub fn art(dark: bool, scale: f32) -> Art {
    let set = if dark { &DARK_ART } else { &LIGHT_ART };
    set.iter()
        .copied()
        .find(|a| a.scale >= scale - 0.01)
        .unwrap_or(set[set.len() - 1])
}

/// Splash background (`bgColor-default`, same as the grid behind it).
pub fn background(dark: bool) -> Color {
    tokens(dark).bg_default
}

/// DWM border (`borderColor-default`), set with `DWMWA_BORDER_COLOR`.
pub fn border(dark: bool) -> Color {
    tokens(dark).border_default
}

/// Win32 `COLORREF` (0x00BBGGRR) of an opaque color.
pub fn colorref(c: Color) -> u32 {
    let [r, g, b, _] = c.into_rgba8();
    u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode(png_bytes: &[u8]) -> (u32, u32, [u8; 3]) {
        let decoder = png::Decoder::new(std::io::Cursor::new(png_bytes));
        let mut reader = decoder.read_info().expect("splash PNG header");
        let mut buf = vec![0; reader.output_buffer_size().expect("buffer size")];
        let info = reader.next_frame(&mut buf).expect("splash PNG data");
        let channels = info.color_type.samples();
        assert!(channels >= 3, "splash art must be RGB(A)");
        (info.width, info.height, [buf[0], buf[1], buf[2]])
    }

    #[test]
    fn every_art_has_its_size_and_the_token_background() {
        for dark in [false, true] {
            let [r, g, b, _] = background(dark).into_rgba8();
            for a in if dark { DARK_ART } else { LIGHT_ART } {
                let (w, h, corner) = decode(a.png);
                assert_eq!(w, (WIDTH * a.scale).round() as u32, "{dark} {}", a.scale);
                assert_eq!(h, (HEIGHT * a.scale).round() as u32, "{dark} {}", a.scale);
                // Design and kit must not drift apart (ADR D6).
                assert_eq!(corner, [r, g, b], "{dark} {}", a.scale);
            }
        }
    }

    #[test]
    fn picks_exact_then_next_larger_scale() {
        assert_eq!(art(false, 1.0).scale, 1.0);
        assert_eq!(art(false, 1.25).scale, 1.25);
        assert_eq!(art(true, 1.5).scale, 1.5);
        assert_eq!(art(false, 1.75).scale, 2.0);
        assert_eq!(art(false, 3.0).scale, 2.0);
        assert_eq!(art(false, 1.1).scale, 1.25);
    }

    #[test]
    fn colorref_is_bgr() {
        assert_eq!(colorref(Color::from_rgb8(0xd1, 0xd9, 0xe0)), 0x00e0d9d1);
        assert_eq!(colorref(border(true)), 0x004d443d);
    }
}
