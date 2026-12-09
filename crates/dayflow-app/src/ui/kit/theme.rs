//! iced `Theme` for the two Primer modes, and token lookup from a `&Theme`.

use dayflow_core::ThemePref;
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

/// P1-DARK: the mode to show for the user's `pref` while Windows reports `system`.
pub fn resolve(pref: ThemePref, system: Mode) -> Mode {
    match pref {
        ThemePref::System => system,
        ThemePref::Light => Mode::Light,
        ThemePref::Dark => Mode::Dark,
    }
}

/// Mode reported by iced for the OS. `None` (unknown) keeps `previous`.
pub fn from_system(reported: iced::theme::Mode, previous: Mode) -> Mode {
    match reported {
        iced::theme::Mode::Light => Mode::Light,
        iced::theme::Mode::Dark => Mode::Dark,
        iced::theme::Mode::None => previous,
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

    #[test]
    fn resolve_follows_system_only_for_system_pref() {
        for sys in [Mode::Light, Mode::Dark] {
            assert_eq!(resolve(ThemePref::System, sys), sys);
            assert_eq!(resolve(ThemePref::Light, sys), Mode::Light);
            assert_eq!(resolve(ThemePref::Dark, sys), Mode::Dark);
        }
    }

    #[test]
    fn unknown_system_mode_keeps_previous() {
        use iced::theme::Mode as M;
        assert_eq!(from_system(M::None, Mode::Dark), Mode::Dark);
        assert_eq!(from_system(M::Light, Mode::Dark), Mode::Light);
        assert_eq!(from_system(M::Dark, Mode::Light), Mode::Dark);
    }
}
