//! Select / ActionMenu: a field-looking button whose menu opens below it.

use iced::widget::{button, container, row, scrollable};
use iced::{Background, Border, Color, Element, Length, Padding, Theme};

use super::action_list::{self, Leading};
use super::anchored::Anchored;
use super::calendar::mark_color;
use super::dialog::overlay_style;
use super::focus::ring;
use super::icon::{Icon, icon};
use super::metrics::{CONTROL_MEDIUM, RADIUS_MEDIUM};
use super::theme::tokens;
use super::typography::body;

pub struct SelectOption<M> {
    pub label: String,
    pub dot: Option<Color>,
    pub on_select: M,
}

pub struct Select<M> {
    pub current: String,
    pub dot: Option<Color>,
    /// Leading glyph (clock, bell) when there is no dot.
    pub icon: Option<Icon>,
    /// Greyed out, does not open.
    pub disabled: bool,
    pub options: Vec<SelectOption<M>>,
    pub selected: Option<usize>,
    pub open: bool,
    pub on_toggle: M,
    pub on_dismiss: M,
    pub focused: bool,
}

struct TriggerSpec<M> {
    current: String,
    dot: Option<Color>,
    icon: Option<Icon>,
    disabled: bool,
    open: bool,
    on_toggle: M,
    focused: bool,
}

/// The field-looking button of a Select (the label, the caret, the focus ring).
fn trigger<'a, M: Clone + 'a>(s: TriggerSpec<M>) -> Element<'a, M> {
    let open = s.open && !s.disabled;
    let disabled = s.disabled;
    let mut label = row![].spacing(8).align_y(iced::Center);
    if let Some(c) = s.dot {
        label = label.push(action_dot(c));
    } else if let Some(i) = s.icon {
        label = label.push(icon(i, 16.0, Color::BLACK).style(|theme: &Theme, _| {
            iced::widget::svg::Style {
                color: Some(tokens(theme).fg_muted),
            }
        }));
    }
    label = label
        .push(
            body(s.current)
                .width(Length::Fill)
                .style(move |theme: &Theme| iced::widget::text::Style {
                    color: Some(if disabled {
                        tokens(theme).fg_disabled
                    } else {
                        tokens(theme).fg_default
                    }),
                }),
        )
        .push(
            icon(Icon::TriangleDown, 16.0, Color::BLACK).style(|theme: &Theme, _| {
                iced::widget::svg::Style {
                    color: Some(tokens(theme).fg_muted),
                }
            }),
        );
    let trigger = button(container(label).center_y(Length::Fill))
        .width(Length::Fill)
        .height(CONTROL_MEDIUM)
        .padding(Padding {
            left: 12.0,
            right: 8.0,
            ..Padding::ZERO
        })
        .on_press_maybe((!disabled).then_some(s.on_toggle))
        .style(move |theme: &Theme, status| {
            let t = tokens(theme);
            button::Style {
                background: Some(Background::Color(match status {
                    button::Status::Disabled => t.control_bg_disabled,
                    button::Status::Hovered => t.control_bg_hover,
                    _ => t.control_bg_rest,
                })),
                text_color: t.fg_default,
                border: Border {
                    color: if open {
                        t.focus_outline
                    } else {
                        t.control_border_rest
                    },
                    width: if open { 2.0 } else { 1.0 },
                    radius: RADIUS_MEDIUM.into(),
                },
                ..button::Style::default()
            }
        });
    ring(trigger, s.focused, RADIUS_MEDIUM)
}

impl<'a, M: Clone + 'a> From<Select<M>> for Element<'a, M> {
    fn from(s: Select<M>) -> Self {
        let open = s.open && !s.disabled;
        let trigger = trigger(TriggerSpec {
            current: s.current,
            dot: s.dot,
            icon: s.icon,
            disabled: s.disabled,
            open,
            on_toggle: s.on_toggle,
            focused: s.focused,
        });

        let items = s
            .options
            .into_iter()
            .enumerate()
            .map(|(i, o)| {
                let it = action_list::item(o.label)
                    .selected(s.selected == Some(i))
                    .on_press(o.on_select);
                match o.dot {
                    Some(c) => it.leading(Leading::Dot(c)),
                    None => it,
                }
                .into()
            })
            .collect();
        let menu = container(scrollable(action_list::action_list(items)))
            .padding(6)
            .width(Length::Fill)
            .style(overlay_style);
        Anchored::new(trigger, menu)
            .open(open)
            .match_width(true)
            .on_dismiss(s.on_dismiss)
            .into()
    }
}

/// A Select whose popup is any element (for example a filter field above a
/// long list). `menu` is placed in the same card as a normal Select menu.
pub fn combo<'a, M: Clone + 'a>(
    current: String,
    open: bool,
    focused: bool,
    on_toggle: M,
    on_dismiss: M,
    menu: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    let t = trigger(TriggerSpec {
        current,
        dot: None,
        icon: None,
        disabled: false,
        open,
        on_toggle,
        focused,
    });
    let menu = container(menu.into())
        .padding(6)
        .width(Length::Fill)
        .style(overlay_style);
    Anchored::new(t, menu)
        .open(open)
        .match_width(true)
        .on_dismiss(on_dismiss)
        .into()
}

fn action_dot<'a, M: 'a>(c: Color) -> Element<'a, M> {
    container("")
        .width(10)
        .height(10)
        .style(move |theme: &Theme| container::Style {
            background: Some(Background::Color(mark_color(c, tokens(theme)))),
            border: Border {
                radius: 5.0.into(),
                ..Border::default()
            },
            ..container::Style::default()
        })
        .into()
}

/// Next/previous enabled index for ↑/↓ inside an open menu (wraps).
pub fn step_menu(current: Option<usize>, len: usize, delta: isize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let start = match (current, delta > 0) {
        (Some(c), _) => c as isize,
        (None, true) => -1,
        (None, false) => len as isize,
    };
    Some((start + delta).rem_euclid(len as isize) as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_stepping_wraps() {
        assert_eq!(step_menu(None, 3, 1), Some(0));
        assert_eq!(step_menu(None, 3, -1), Some(2));
        assert_eq!(step_menu(Some(2), 3, 1), Some(0));
        assert_eq!(step_menu(Some(0), 3, -1), Some(2));
        assert_eq!(step_menu(None, 0, 1), None);
    }
}
