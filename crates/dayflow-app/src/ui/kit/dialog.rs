//! Dialog and the single floating shadow.

use iced::widget::{center, column, container, mouse_area, opaque, row, scrollable, stack, text};
use iced::{Background, Border, Element, Length, Padding, Shadow, Theme, Vector};

use super::button::{Variant, icon_button_with};
use super::icon::Icon;
use super::metrics::{DIALOG_MAX_HEIGHT, DIALOG_WIDTH, RADIUS_LARGE};
use super::theme::tokens;
use super::tokens::Tokens;
use super::typography::title_medium;

/// One-layer approximation of `shadow-floating-small` (`0 6px 18px`).
pub fn shadow(t: &Tokens) -> Shadow {
    Shadow {
        color: t.shadow,
        offset: Vector::new(0.0, 6.0),
        blur_radius: 18.0,
    }
}

/// Container style of every floating surface (dialog, popover, menu).
pub fn overlay_style(theme: &Theme) -> container::Style {
    let t = tokens(theme);
    container::Style {
        background: Some(Background::Color(t.overlay)),
        text_color: Some(t.fg_default),
        // The `0 0 0 1px` shadow layer becomes a real border.
        border: Border {
            color: t.border_default,
            width: 1.0,
            radius: RADIUS_LARGE.into(),
        },
        shadow: shadow(t),
        ..container::Style::default()
    }
}

/// Modal dialog (480px) over `base`. Backdrop click and the close button send `on_close`.
pub fn dialog<'a, M: Clone + 'a>(
    base: impl Into<Element<'a, M>>,
    title: &'a str,
    body: impl Into<Element<'a, M>>,
    footer: impl Into<Element<'a, M>>,
    on_close: M,
    close_focused: bool,
) -> Element<'a, M> {
    stack![
        base.into(),
        dialog_layer(
            title,
            body,
            footer,
            Some(on_close),
            close_focused,
            DIALOG_WIDTH
        )
    ]
    .into()
}

/// The dialog alone (backdrop + card), for an app that keeps a fixed number of
/// layers in its root `stack` (changing the tree shape resets scroll offsets).
/// `on_close: None` (while saving) disables the close button and the backdrop.
pub fn dialog_layer<'a, M: Clone + 'a>(
    title: impl text::IntoFragment<'a>,
    body: impl Into<Element<'a, M>>,
    footer: impl Into<Element<'a, M>>,
    on_close: Option<M>,
    close_focused: bool,
    width: f32,
) -> Element<'a, M> {
    let head = container(
        row![
            container(title_medium(title)).width(Length::Fill),
            icon_button_with(
                Icon::X,
                "Đóng",
                on_close.clone(),
                close_focused,
                Variant::Invisible,
                None
            )
        ]
        .spacing(8)
        .align_y(iced::Center),
    )
    .padding(Padding {
        top: 12.0,
        right: 12.0,
        bottom: 12.0,
        left: 16.0,
    });
    let body = scrollable(container(body.into()).padding(16).width(Length::Fill));
    let foot = container(footer.into())
        .padding(Padding::from([12.0, 16.0]))
        .width(Length::Fill);
    let card = container(column![head, rule::<M>(), body, rule::<M>(), foot])
        .width(width)
        .max_height(DIALOG_MAX_HEIGHT)
        .clip(true)
        .style(overlay_style);
    let mut backdrop = mouse_area(
        container("")
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|theme: &Theme| container::Style {
                background: Some(Background::Color(tokens(theme).bg_neutral_muted)),
                ..container::Style::default()
            }),
    );
    if let Some(m) = on_close {
        backdrop = backdrop.on_press(m);
    }
    opaque(stack![backdrop, center(opaque(card)).padding(16)])
}

/// 1px divider in `borderColor-muted`.
fn rule<'a, M: 'a>() -> Element<'a, M> {
    super::action_list::separator()
}
