//! Colors and container styles. One place to tune the look of the app.

use iced::widget::container;
use iced::{Background, Border, Color, Theme, color};

pub const ACCENT: Color = color!(0x4f6bed);
pub const SURFACE: Color = color!(0xffffff);
pub const BACKGROUND: Color = color!(0xf4f5f8);
pub const SIDEBAR: Color = color!(0xeceef3);
pub const BORDER: Color = color!(0xe1e4ea);
pub const MUTED_TEXT: Color = color!(0x8a90a0);

pub fn theme() -> Theme {
    Theme::custom(
        "Dayflow Light".to_string(),
        iced::theme::Palette {
            background: BACKGROUND,
            text: color!(0x1f2430),
            primary: ACCENT,
            success: color!(0x2e9e6a),
            warning: color!(0xd99a1e),
            danger: color!(0xd64545),
        },
    )
}

pub fn app_background(_theme: &Theme) -> container::Style {
    container::Style::default().background(BACKGROUND)
}

pub fn sidebar_panel(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(SIDEBAR)),
        ..container::Style::default()
    }
}

pub fn day_cell(is_today: bool, in_month: bool) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        background: Some(Background::Color(if in_month {
            SURFACE
        } else {
            BACKGROUND
        })),
        border: Border {
            color: if is_today { ACCENT } else { BORDER },
            width: if is_today { 2.0 } else { 1.0 },
            radius: 8.0.into(),
        },
        ..container::Style::default()
    }
}
