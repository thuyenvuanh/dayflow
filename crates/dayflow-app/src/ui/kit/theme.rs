//! iced `Theme` for the two Primer modes, and token lookup from a `&Theme`.

use iced::Theme;
use iced::theme::Palette;

use super::tokens::{DARK, LIGHT, Tokens};

/// Which Primer mode is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Light,
    Dark,
}

impl Mode {
    pub fn toggled(self) -> Self {
        match self {
            Mode::Light => Mode::Dark,
            Mode::Dark => Mode::Light,
        }
    }

    pub fn tokens(self) -> &'static Tokens {
        match self {
            Mode::Light => &LIGHT,
            Mode::Dark => &DARK,
        }
    }
}

/// iced theme for `mode`. The palette is built from tokens so stock iced widgets
/// (scrollable, rule...) also match.
pub fn theme(mode: Mode) -> Theme {
    let t = mode.tokens();
    let name = match mode {
        Mode::Light => "Dayflow Light",
        Mode::Dark => "Dayflow Dark",
    };
    Theme::custom(
        name.to_string(),
        Palette {
            background: t.bg_default,
            text: t.fg_default,
            primary: t.bg_accent_emphasis,
            success: t.fg_success,
            warning: t.fg_attention,
            danger: t.bg_danger_emphasis,
        },
    )
}

/// Tokens for the mode of `theme`. Any theme that is not dark gets light tokens.
pub fn tokens(theme: &Theme) -> &'static Tokens {
    if theme.extended_palette().is_dark {
        &DARK
    } else {
        &LIGHT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_follow_theme_mode() {
        assert!(!tokens(&theme(Mode::Light)).is_dark);
        assert!(tokens(&theme(Mode::Dark)).is_dark);
        assert_eq!(Mode::Light.toggled(), Mode::Dark);
    }
}
