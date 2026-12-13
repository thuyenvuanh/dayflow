//! Vertical section list of the Settings dialog (NavList): 32px rows, the
//! selected one marked by a 2x20 accent bar and semibold text.

use iced::widget::{button, column, container, row, space};
use iced::{Background, Border, Color, Element, Length, Padding, Theme};

use super::focus::ring;
use super::icon::{Icon, icon};
use super::metrics::{CONTROL_MEDIUM, RADIUS_MEDIUM};
use super::theme::tokens;
use super::typography::BODY_MEDIUM;

pub struct NavItem<M> {
    pub icon: Icon,
    pub label: &'static str,
    pub selected: bool,
    pub focused: bool,
    pub on_press: M,
}

pub fn nav_list<'a, M: Clone + 'a>(items: Vec<NavItem<M>>) -> Element<'a, M> {
    let mut col = column![].spacing(2).width(Length::Fill);
    for it in items {
        let selected = it.selected;
        let bar = container(space())
            .width(2)
            .height(20)
            .style(move |theme: &Theme| container::Style {
                background: Some(Background::Color(if selected {
                    tokens(theme).bg_accent_emphasis
                } else {
                    Color::TRANSPARENT
                })),
                border: Border {
                    radius: 1.0.into(),
                    ..Border::default()
                },
                ..container::Style::default()
            });
        let style = if selected {
            BODY_MEDIUM.semibold()
        } else {
            BODY_MEDIUM
        };
        let label = style.text(it.label).width(Length::Fill);
        let content = row![
            bar,
            icon(it.icon, 16.0, Color::BLACK).style(|theme: &Theme, _| {
                iced::widget::svg::Style {
                    color: Some(tokens(theme).fg_muted),
                }
            }),
            label
        ]
        .spacing(8)
        .align_y(iced::Center);
        // 32px for one line; a long label wraps and the row grows.
        let b = button(container(content).center_y(Length::Shrink))
            .width(Length::Fill)
            .padding(Padding {
                top: (CONTROL_MEDIUM - BODY_MEDIUM.line_height) / 2.0,
                bottom: (CONTROL_MEDIUM - BODY_MEDIUM.line_height) / 2.0,
                right: 8.0,
                left: 0.0,
            })
            .on_press(it.on_press)
            .style(move |theme: &Theme, status| {
                let t = tokens(theme);
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: (selected || hovered)
                        .then_some(Background::Color(t.bg_neutral_muted)),
                    text_color: t.fg_default,
                    border: Border {
                        radius: RADIUS_MEDIUM.into(),
                        ..Border::default()
                    },
                    ..button::Style::default()
                }
            });
        col = col.push(ring(b, it.focused, RADIUS_MEDIUM));
    }
    col.into()
}
