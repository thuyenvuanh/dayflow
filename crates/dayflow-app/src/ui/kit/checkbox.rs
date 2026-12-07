//! Checkbox: a 16px box drawn by hand (iced's has no focus ring and wrong size).

use iced::widget::{button, container, row, space};
use iced::{Background, Border, Color, Element, Length, Theme};

use super::focus::ring;
use super::icon::{Icon, icon};
use super::metrics::RADIUS_SMALL;
use super::theme::tokens;
use super::typography::body;

/// The box alone, non-interactive (used inside ActionList rows and by [`checkbox`]).
pub fn check_box<'a, M: 'a>(checked: bool, disabled: bool) -> Element<'a, M> {
    let inner: Element<'a, M> = if checked {
        icon(Icon::Check, 12.0, Color::WHITE)
            .style(|theme: &Theme, _| iced::widget::svg::Style {
                color: Some(tokens(theme).fg_on_emphasis),
            })
            .into()
    } else {
        space().into()
    };
    container(inner)
        .width(16)
        .height(16)
        .center(Length::Fixed(16.0))
        .style(move |theme: &Theme| {
            let t = tokens(theme);
            let (bg, border) = match (checked, disabled) {
                (true, false) => (t.bg_accent_emphasis, t.bg_accent_emphasis),
                (true, true) => (t.control_bg_disabled, t.control_border_rest),
                (false, false) => (t.bg_default, t.control_border_emphasis),
                (false, true) => (t.control_bg_disabled, t.control_border_rest),
            };
            container::Style {
                background: Some(Background::Color(bg)),
                border: Border {
                    color: border,
                    width: 1.0,
                    radius: RADIUS_SMALL.into(),
                },
                ..container::Style::default()
            }
        })
        .into()
}

/// Checkbox with optional label; the whole row is the click target.
pub fn checkbox<'a, M: Clone + 'a>(
    checked: bool,
    label: Option<&'a str>,
    on_toggle: Option<M>,
    focused: bool,
) -> Element<'a, M> {
    let disabled = on_toggle.is_none();
    let mut r = row![ring(check_box(checked, disabled), focused, RADIUS_SMALL)]
        .spacing(8)
        .align_y(iced::Center);
    if let Some(l) = label {
        r = r.push(
            body(l).style(move |theme: &Theme| iced::widget::text::Style {
                color: Some(if disabled {
                    tokens(theme).fg_disabled
                } else {
                    tokens(theme).fg_default
                }),
            }),
        );
    }
    button(r)
        .padding(2)
        .style(|_, _| button::Style::default())
        .on_press_maybe(on_toggle)
        .into()
}
