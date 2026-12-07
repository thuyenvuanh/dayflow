//! Font choice and the five Primer text styles.

use std::path::Path;
use std::sync::OnceLock;

use iced::font::Weight;
use iced::widget::{Text, text};
use iced::{Font, Pixels, widget::text::LineHeight};

/// Font families by preference. `Variable` is Windows 11, `Segoe UI` is Windows 10.
pub const VARIABLE: &str = "Segoe UI Variable Text";
pub const SEGOE: &str = "Segoe UI";
const VARIABLE_FILE: &str = r"C:\Windows\Fonts\SegUIVar.ttf";

/// `%WINDIR%\Fonts\SegUIVar.ttf`, falling back to the default install path.
fn variable_font_path() -> std::path::PathBuf {
    std::env::var_os("WINDIR")
        .map(|w| Path::new(&w).join("Fonts").join("SegUIVar.ttf"))
        .unwrap_or_else(|| Path::new(VARIABLE_FILE).to_path_buf())
}

/// Pick the UI family. `exists` is injected so the choice is testable.
/// Returns `None` where Segoe is not expected (non-Windows dev builds).
pub fn choose_family(is_windows: bool, exists: impl Fn(&Path) -> bool) -> Option<&'static str> {
    if !is_windows {
        return None;
    }
    Some(if exists(&variable_font_path()) {
        VARIABLE
    } else {
        SEGOE
    })
}

static FAMILY: OnceLock<Option<&'static str>> = OnceLock::new();

fn family() -> Option<&'static str> {
    *FAMILY.get_or_init(|| choose_family(cfg!(windows), |p| p.exists()))
}

/// Default font for `application().default_font(..)`.
pub fn default_font() -> Font {
    match family() {
        Some(name) => Font::with_name(name),
        None => Font::DEFAULT,
    }
}

/// The UI font at `weight` (snapped by [`safe_weight`]).
pub fn font(weight: Weight) -> Font {
    Font {
        weight: safe_weight(family(), weight),
        ..default_font()
    }
}

/// A weight that renders correctly with `family`.
///
/// Segoe UI Variable draws wrong glyphs at weight 500 (bug DE001); only its
/// 400 and 600 render reliably, so every other weight snaps to the nearest of
/// those. Other families keep the requested weight.
pub fn safe_weight(family: Option<&str>, weight: Weight) -> Weight {
    if family != Some(VARIABLE) {
        return weight;
    }
    match weight {
        Weight::Thin | Weight::ExtraLight | Weight::Light | Weight::Normal => Weight::Normal,
        Weight::Medium | Weight::Semibold | Weight::Bold | Weight::ExtraBold | Weight::Black => {
            Weight::Semibold
        }
    }
}

/// A Primer text style: size / line height / weight.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    pub size: f32,
    pub line_height: f32,
    pub weight: Weight,
}

pub const TITLE_MEDIUM: Style = Style {
    size: 20.0,
    line_height: 28.0,
    weight: Weight::Semibold,
};
pub const TITLE_SMALL: Style = Style {
    size: 16.0,
    line_height: 24.0,
    weight: Weight::Semibold,
};
pub const BODY_MEDIUM: Style = Style {
    size: 14.0,
    line_height: 20.0,
    weight: Weight::Normal,
};
pub const BODY_SMALL: Style = Style {
    size: 12.0,
    line_height: 16.0,
    weight: Weight::Normal,
};
pub const CAPTION: Style = Style {
    size: 12.0,
    line_height: 16.0,
    weight: Weight::Normal,
};

impl Style {
    pub fn semibold(self) -> Self {
        Self {
            weight: Weight::Semibold,
            ..self
        }
    }

    pub fn medium(self) -> Self {
        Self {
            weight: Weight::Medium,
            ..self
        }
    }

    pub fn text<'a>(self, content: impl text::IntoFragment<'a>) -> Text<'a> {
        text(content)
            .size(Pixels(self.size))
            .line_height(LineHeight::Absolute(Pixels(self.line_height)))
            .font(font(self.weight))
    }
}

pub fn title_medium<'a>(s: impl text::IntoFragment<'a>) -> Text<'a> {
    TITLE_MEDIUM.text(s)
}
pub fn title_small<'a>(s: impl text::IntoFragment<'a>) -> Text<'a> {
    TITLE_SMALL.text(s)
}
pub fn body<'a>(s: impl text::IntoFragment<'a>) -> Text<'a> {
    BODY_MEDIUM.text(s)
}
pub fn small<'a>(s: impl text::IntoFragment<'a>) -> Text<'a> {
    BODY_SMALL.text(s)
}
pub fn caption<'a>(s: impl text::IntoFragment<'a>) -> Text<'a> {
    CAPTION.text(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_variable_when_file_exists() {
        assert_eq!(choose_family(true, |_| true), Some(VARIABLE));
    }

    #[test]
    fn falls_back_to_segoe_ui() {
        assert_eq!(choose_family(true, |_| false), Some(SEGOE));
    }

    #[test]
    fn no_segoe_off_windows() {
        assert_eq!(choose_family(false, |_| true), None);
    }

    #[test]
    fn variable_font_never_gets_medium() {
        // DE001: weight 500 garbles glyphs on Segoe UI Variable.
        let v = Some(VARIABLE);
        assert_eq!(safe_weight(v, Weight::Medium), Weight::Semibold);
        assert_eq!(safe_weight(v, Weight::Semibold), Weight::Semibold);
        assert_eq!(safe_weight(v, Weight::Bold), Weight::Semibold);
        assert_eq!(safe_weight(v, Weight::Normal), Weight::Normal);
        assert_eq!(safe_weight(v, Weight::Light), Weight::Normal);
    }

    #[test]
    fn other_families_keep_weight() {
        assert_eq!(safe_weight(Some(SEGOE), Weight::Medium), Weight::Medium);
        assert_eq!(safe_weight(None, Weight::Medium), Weight::Medium);
    }

    #[test]
    fn five_styles_match_primer() {
        assert_eq!((TITLE_MEDIUM.size, TITLE_MEDIUM.line_height), (20.0, 28.0));
        assert_eq!((TITLE_SMALL.size, TITLE_SMALL.line_height), (16.0, 24.0));
        assert_eq!((BODY_MEDIUM.size, BODY_MEDIUM.line_height), (14.0, 20.0));
        assert_eq!((CAPTION.size, CAPTION.line_height), (12.0, 16.0));
        assert_eq!(BODY_SMALL.size, 12.0);
    }
}
