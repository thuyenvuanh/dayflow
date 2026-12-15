//! Plain surfaces for app chrome: page background, side panel, grid cell, muted text.

use iced::widget::{container, text};
use iced::{Background, Border, Theme};

use super::metrics::RADIUS_MEDIUM;
use super::theme::tokens;

/// Page background (`bgColor-default`) and default text color.
pub fn page(theme: &Theme) -> container::Style {
    let t = tokens(theme);
    container::Style {
        background: Some(Background::Color(t.bg_default)),
        text_color: Some(t.fg_default),
        ..container::Style::default()
    }
}

/// Sidebar: `bgColor-muted` with a right border.
pub fn panel(theme: &Theme) -> container::Style {
    let t = tokens(theme);
    container::Style {
        background: Some(Background::Color(t.bg_muted)),
        text_color: Some(t.fg_default),
        ..container::Style::default()
    }
}

/// Day cell of the month grid. `today` gets the accent border, `dim` is outside the month.
pub fn cell(today: bool, dim: bool) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let t = tokens(theme);
        container::Style {
            background: Some(Background::Color(if dim {
                t.bg_inset
            } else {
                t.bg_default
            })),
            border: Border {
                color: if today {
                    t.border_accent_emphasis
                } else {
                    t.border_muted
                },
                width: if today { 2.0 } else { 1.0 },
                radius: RADIUS_MEDIUM.into(),
            },
            ..container::Style::default()
        }
    }
}

/// `fgColor-muted` text.
pub fn muted(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(tokens(theme).fg_muted),
    }
}

/// Small floating bar over the grid (shortcut hint): page color, border, soft shadow.
pub fn floating(theme: &Theme) -> container::Style {
    let t = tokens(theme);
    container::Style {
        background: Some(Background::Color(t.bg_default)),
        text_color: Some(t.fg_default),
        border: Border {
            color: t.border_default,
            width: 1.0,
            radius: RADIUS_MEDIUM.into(),
        },
        shadow: iced::Shadow {
            color: t.shadow,
            offset: iced::Vector::new(0.0, 1.0),
            blur_radius: 3.0,
        },
        ..container::Style::default()
    }
}

/// 1px vertical divider in `borderColor-default` (Plan mode columns).
pub fn divider_v<'a, M: 'a>() -> iced::Element<'a, M> {
    container(iced::widget::column![])
        .width(1)
        .height(iced::Length::Fill)
        .style(|theme: &Theme| container::Style {
            background: Some(Background::Color(tokens(theme).border_default)),
            ..container::Style::default()
        })
        .into()
}

/// 1px horizontal divider in `borderColor-default`.
pub fn divider_h<'a, M: 'a>() -> iced::Element<'a, M> {
    container(iced::widget::column![])
        .width(iced::Length::Fill)
        .height(1)
        .style(|theme: &Theme| container::Style {
            background: Some(Background::Color(tokens(theme).border_default)),
            ..container::Style::default()
        })
        .into()
}

/// 1px horizontal divider in `borderColor-muted`, inset by the sidebar padding.
pub fn divider_muted_h<'a, M: 'a>() -> iced::Element<'a, M> {
    container(
        container(iced::widget::column![])
            .width(iced::Length::Fill)
            .height(1)
            .style(|theme: &Theme| container::Style {
                background: Some(Background::Color(tokens(theme).border_muted)),
                ..container::Style::default()
            }),
    )
    .padding(iced::Padding {
        top: 0.0,
        bottom: 0.0,
        left: super::metrics::SPACE_4,
        right: super::metrics::SPACE_4,
    })
    .into()
}

/// `fgColor-attention` text (travel warnings).
pub fn attention(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(tokens(theme).fg_attention),
    }
}

/// 1px vertical divider of a fixed height in `borderColor-muted` (header groups).
pub fn divider_short<'a, M: 'a>(height: f32) -> iced::Element<'a, M> {
    container(iced::widget::column![])
        .width(1)
        .height(height)
        .style(|theme: &Theme| container::Style {
            background: Some(Background::Color(tokens(theme).border_muted)),
            ..container::Style::default()
        })
        .into()
}

/// Whole-window frame (UI-9): 1px `borderColor-default`, square corners.
pub fn window_frame(theme: &Theme) -> container::Style {
    container::Style {
        border: Border {
            color: tokens(theme).border_default,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..container::Style::default()
    }
}

/// `bgColor-muted` strip (Setup screen's caption row).
pub fn strip(theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(tokens(theme).bg_muted)),
        ..container::Style::default()
    }
}
