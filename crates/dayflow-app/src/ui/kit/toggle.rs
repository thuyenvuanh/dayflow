//! ToggleSwitch (Primer): 40x22 track, 16px knob, with the word "Bật"/"Tắt"
//! on its left so the state is not carried by color alone (UI-11 design).

use iced::widget::{button, container, row};
use iced::{Background, Border, Element, Length, Theme, alignment};

use super::focus::ring;
use super::metrics::{TOGGLE_HEIGHT, TOGGLE_KNOB, TOGGLE_WIDTH};
use super::theme::tokens;
use super::typography::body;

/// The track and knob alone (also used by the gallery).
pub fn switch<'a, M: 'a>(on: bool, disabled: bool) -> Element<'a, M> {
    let knob = container("")
        .width(TOGGLE_KNOB)
        .height(TOGGLE_KNOB)
        .style(move |theme: &Theme| {
            let t = tokens(theme);
            container::Style {
                background: Some(Background::Color(if disabled {
                    t.fg_disabled
                } else {
                    t.fg_on_emphasis
                })),
                border: Border {
                    radius: (TOGGLE_KNOB / 2.0).into(),
                    ..Border::default()
                },
                ..container::Style::default()
            }
        });
    container(knob)
        .width(TOGGLE_WIDTH)
        .height(TOGGLE_HEIGHT)
        .padding((TOGGLE_HEIGHT - TOGGLE_KNOB) / 2.0)
        .align_x(if on {
            alignment::Horizontal::Right
        } else {
            alignment::Horizontal::Left
        })
        .align_y(alignment::Vertical::Center)
        .style(move |theme: &Theme| {
            let t = tokens(theme);
            container::Style {
                background: Some(Background::Color(match (disabled, on) {
                    (true, _) => t.bg_neutral_muted,
                    (false, true) => t.bg_accent_emphasis,
                    (false, false) => t.bg_neutral_emphasis,
                })),
                border: Border {
                    radius: (TOGGLE_HEIGHT / 2.0).into(),
                    ..Border::default()
                },
                ..container::Style::default()
            }
        })
        .into()
}

/// Switch with its state word. `on_toggle: None` is the greyed-out state.
pub fn toggle<'a, M: Clone + 'a>(on: bool, on_toggle: Option<M>, focused: bool) -> Element<'a, M> {
    let disabled = on_toggle.is_none();
    let word = body(if on { "Bật" } else { "Tắt" }).style(move |theme: &Theme| {
        iced::widget::text::Style {
            color: Some(if disabled {
                tokens(theme).fg_disabled
            } else {
                tokens(theme).fg_default
            }),
        }
    });
    let content = row![
        word,
        ring(switch(on, disabled), focused, TOGGLE_HEIGHT / 2.0)
    ]
    .spacing(8)
    .align_y(iced::Center);
    button(content)
        .padding(0)
        .width(Length::Shrink)
        .on_press_maybe(on_toggle)
        .style(|_, _| button::Style::default())
        .into()
}
