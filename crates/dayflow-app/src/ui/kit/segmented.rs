//! SegmentedControl (Ngày / Tuần).

use iced::widget::{button, container, row};
use iced::{Background, Border, Element, Padding, Theme};

use super::focus::ring;
use super::metrics::{CONTROL_MEDIUM, RADIUS_MEDIUM};
use super::theme::tokens;
use super::typography::{self, BODY_MEDIUM};

pub struct Segment<'a, M> {
    pub label: &'a str,
    pub on_press: M,
    pub focused: bool,
}

/// `selected` is the index of the active segment.
pub fn segmented<'a, M: Clone + 'a>(
    segments: Vec<Segment<'a, M>>,
    selected: usize,
) -> Element<'a, M> {
    let mut r = row![];
    for (i, s) in segments.into_iter().enumerate() {
        let on = i == selected;
        let weight = if on {
            iced::font::Weight::Semibold
        } else {
            iced::font::Weight::Medium
        };
        let b = button(
            container(BODY_MEDIUM.text(s.label).font(typography::font(weight)))
                .center_y(iced::Length::Fill),
        )
        .padding(Padding::from([0.0, 12.0]))
        .height(CONTROL_MEDIUM)
        .on_press(s.on_press)
        .style(move |theme: &Theme, status| {
            let t = tokens(theme);
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: if on {
                    Some(Background::Color(t.bg_default))
                } else if hovered {
                    Some(Background::Color(t.control_bg_hover))
                } else {
                    None
                },
                text_color: t.fg_default,
                border: Border {
                    color: if on {
                        t.control_border_emphasis
                    } else {
                        iced::Color::TRANSPARENT
                    },
                    width: 1.0,
                    radius: RADIUS_MEDIUM.into(),
                },
                ..button::Style::default()
            }
        });
        r = r.push(ring(b, s.focused, RADIUS_MEDIUM));
    }
    container(r)
        .height(CONTROL_MEDIUM)
        .style(|theme: &Theme| container::Style {
            background: Some(Background::Color(tokens(theme).bg_neutral_muted)),
            border: Border {
                radius: RADIUS_MEDIUM.into(),
                ..Border::default()
            },
            ..container::Style::default()
        })
        .into()
}
