//! ActionList: rows of 32px with leading visual, label and trailing element.

use iced::widget::{Column, button, column, container, row, space};
use iced::{Background, Border, Color, Element, Length, Padding, Theme};

use super::calendar::mark_color;
use super::checkbox::check_box;
use super::focus::ring;
use super::icon::{Icon, icon};
use super::metrics::{CONTROL_MEDIUM, RADIUS_MEDIUM};
use super::theme::tokens;
use super::typography::body;

pub enum Leading {
    Checkbox(bool),
    /// Checkbox followed by a 10px calendar dot (sidebar, setup).
    CheckboxDot(bool, Color),
    /// 10px calendar dot.
    Dot(Color),
    Icon(Icon),
    /// Reserve the leading width (aligns items that have no visual).
    Blank,
}

pub struct Item<'a, M> {
    pub leading: Option<Leading>,
    pub label: String,
    pub trailing: Option<Element<'a, M>>,
    pub selected: bool,
    pub disabled: bool,
    /// Label drawn in the disabled color but still clickable (hidden calendars).
    pub dimmed: bool,
    pub focused: bool,
    pub on_press: Option<M>,
}

pub fn item<'a, M>(label: impl Into<String>) -> Item<'a, M> {
    Item {
        leading: None,
        label: label.into(),
        trailing: None,
        selected: false,
        disabled: false,
        dimmed: false,
        focused: false,
        on_press: None,
    }
}

impl<'a, M> Item<'a, M> {
    pub fn leading(mut self, l: Leading) -> Self {
        self.leading = Some(l);
        self
    }
    pub fn trailing(mut self, e: impl Into<Element<'a, M>>) -> Self {
        self.trailing = Some(e.into());
        self
    }
    pub fn selected(mut self, s: bool) -> Self {
        self.selected = s;
        self
    }
    pub fn dimmed(mut self, d: bool) -> Self {
        self.dimmed = d;
        self
    }
    pub fn disabled(mut self, d: bool) -> Self {
        self.disabled = d;
        self
    }
    pub fn focused(mut self, f: bool) -> Self {
        self.focused = f;
        self
    }
    pub fn on_press(mut self, m: M) -> Self {
        self.on_press = Some(m);
        self
    }
}

impl<'a, M: Clone + 'a> From<Item<'a, M>> for Element<'a, M> {
    fn from(it: Item<'a, M>) -> Self {
        let disabled = it.disabled;
        let dimmed = it.dimmed || it.disabled;
        let selected = it.selected;
        let mut r = row![].spacing(8).align_y(iced::Center);
        match it.leading {
            Some(Leading::Checkbox(c)) => r = r.push(check_box(c, disabled)),
            Some(Leading::CheckboxDot(c, color)) => {
                r = r.push(check_box(c, disabled)).push(
                    container(space())
                        .width(10)
                        .height(10)
                        .style(move |theme: &Theme| container::Style {
                            background: Some(Background::Color(mark_color(color, tokens(theme)))),
                            border: Border {
                                radius: 5.0.into(),
                                ..Border::default()
                            },
                            ..container::Style::default()
                        }),
                )
            }
            Some(Leading::Dot(color)) => {
                r = r.push(
                    container(space())
                        .width(10)
                        .height(10)
                        .style(move |theme: &Theme| container::Style {
                            background: Some(Background::Color(mark_color(color, tokens(theme)))),
                            border: Border {
                                radius: 5.0.into(),
                                ..Border::default()
                            },
                            ..container::Style::default()
                        }),
                )
            }
            Some(Leading::Icon(i)) => {
                r = r.push(icon(i, 16.0, Color::BLACK).style(move |theme: &Theme, _| {
                    iced::widget::svg::Style {
                        color: Some(if disabled {
                            tokens(theme).fg_disabled
                        } else {
                            tokens(theme).fg_muted
                        }),
                    }
                }))
            }
            Some(Leading::Blank) => r = r.push(space().width(16)),
            None => {}
        }
        r = r.push(
            body(it.label)
                .width(Length::Fill)
                .style(move |theme: &Theme| iced::widget::text::Style {
                    color: Some(if dimmed {
                        tokens(theme).fg_disabled
                    } else {
                        tokens(theme).fg_default
                    }),
                }),
        );
        if selected {
            r = r.push(
                icon(Icon::Check, 16.0, Color::BLACK).style(|theme: &Theme, _| {
                    iced::widget::svg::Style {
                        color: Some(tokens(theme).fg_default),
                    }
                }),
            );
        }
        if let Some(t) = it.trailing {
            r = r.push(t);
        }
        let b = button(container(r).center_y(Length::Fill))
            .width(Length::Fill)
            .height(CONTROL_MEDIUM)
            .padding(Padding::from([0.0, 8.0]))
            .style(|theme: &Theme, status| {
                let t = tokens(theme);
                button::Style {
                    background: match status {
                        button::Status::Hovered => Some(Background::Color(t.control_bg_hover)),
                        button::Status::Pressed => Some(Background::Color(t.control_bg_active)),
                        _ => None,
                    },
                    text_color: t.fg_default,
                    border: Border {
                        radius: RADIUS_MEDIUM.into(),
                        ..Border::default()
                    },
                    ..button::Style::default()
                }
            })
            .on_press_maybe(if disabled { None } else { it.on_press });
        ring(b, it.focused, RADIUS_MEDIUM)
    }
}

/// A column of items. Use [`separator`] between groups.
pub fn action_list<'a, M: Clone + 'a>(items: Vec<Element<'a, M>>) -> Element<'a, M> {
    Column::with_children(items).into()
}

pub fn separator<'a, M: 'a>() -> Element<'a, M> {
    container(column![])
        .width(Length::Fill)
        .height(1)
        .style(|theme: &Theme| container::Style {
            background: Some(Background::Color(tokens(theme).border_muted)),
            ..container::Style::default()
        })
        .into()
}
