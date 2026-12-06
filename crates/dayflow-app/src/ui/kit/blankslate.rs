//! Blankslate and KeybindingHint.

use iced::widget::{column, container, row};
use iced::{Background, Border, Color, Element, Length, Padding, Theme};

use super::button::button_with;
use super::icon::{Icon, icon};
use super::metrics::{RADIUS_LARGE, RADIUS_SMALL};
use super::theme::tokens;
use super::typography::{body, caption, title_small};

/// Empty state: icon, title, muted description, optional action.
pub fn blankslate<'a, M: Clone + 'a>(
    glyph: Icon,
    title: &'a str,
    description: &'a str,
    action: Option<(&'a str, M)>,
) -> Element<'a, M> {
    let mut col = column![
        icon(glyph, 24.0, Color::BLACK).style(|theme: &Theme, _| iced::widget::svg::Style {
            color: Some(tokens(theme).fg_muted)
        }),
        title_small(title),
        body(description).style(|theme: &Theme| iced::widget::text::Style {
            color: Some(tokens(theme).fg_muted)
        }),
    ]
    .spacing(4)
    .align_x(iced::Center);
    if let Some((label, m)) = action {
        col = col.push(
            container(button_with::<M>(label).on_press(m)).padding(Padding {
                top: 8.0,
                ..Padding::ZERO
            }),
        );
    }
    container(col)
        .padding(Padding::from([20.0, 28.0]))
        .style(|theme: &Theme| {
            let t = tokens(theme);
            container::Style {
                background: Some(Background::Color(t.bg_default)),
                border: Border {
                    color: t.border_muted,
                    width: 1.0,
                    radius: RADIUS_LARGE.into(),
                },
                ..container::Style::default()
            }
        })
        .into()
}

/// `Ctrl` `D`: one bordered cell per key.
pub fn keybinding_hint<'a, M: 'a>(keys: &[&'a str]) -> Element<'a, M> {
    let mut r = row![].spacing(4).align_y(iced::Center);
    for k in keys {
        r = r.push(
            container(
                caption(*k).style(|theme: &Theme| iced::widget::text::Style {
                    color: Some(tokens(theme).fg_muted),
                }),
            )
            .padding(Padding::from([0.0, 6.0]))
            .center_x(Length::Shrink)
            .style(|theme: &Theme| {
                let t = tokens(theme);
                container::Style {
                    background: Some(Background::Color(t.bg_default)),
                    border: Border {
                        color: t.border_default,
                        width: 1.0,
                        radius: RADIUS_SMALL.into(),
                    },
                    ..container::Style::default()
                }
            }),
        );
    }
    r.into()
}
