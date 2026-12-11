//! Tooltip: iced `tooltip` with Primer style and a hover delay.

use std::time::Duration;

use iced::widget::{container, tooltip as iced_tooltip};
use iced::{Border, Element, Padding, Theme};

use super::metrics::RADIUS_MEDIUM;
use super::theme::tokens;
use super::typography::small;

const DELAY: Duration = Duration::from_millis(500);

/// Wrap `content` with a text tooltip below it.
pub fn tip<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    label: impl Into<String>,
) -> Element<'a, M> {
    iced_tooltip(
        content,
        container(
            small(label.into()).style(|theme: &Theme| iced::widget::text::Style {
                color: Some(tokens(theme).fg_on_emphasis),
            }),
        )
        .padding(Padding::from([4.0, 8.0]))
        .style(|theme: &Theme| container::Style {
            background: Some(tokens(theme).bg_emphasis.into()),
            border: Border {
                radius: RADIUS_MEDIUM.into(),
                ..Border::default()
            },
            ..container::Style::default()
        }),
        iced_tooltip::Position::Bottom,
    )
    .gap(4)
    .delay(DELAY)
    .snap_within_viewport(true)
    .into()
}
