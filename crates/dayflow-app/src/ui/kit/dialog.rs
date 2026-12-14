//! Dialog and the single floating shadow.

use iced::widget::{center, column, container, mouse_area, opaque, row, scrollable, stack, text};
use iced::{Background, Border, Element, Length, Padding, Shadow, Size, Theme, Vector};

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
            DIALOG_WIDTH,
            DIALOG_MAX_HEIGHT,
        )
    ]
    .into()
}

/// Margin kept around the card (matches the `center(..).padding(16)` below).
const CARD_MARGIN: f32 = 16.0;
/// Room for the fixed head (12 + 32 + 12), foot (12 + 32 + 12) and two rules,
/// with a little slack for a taller close button.
const CHROME_HEIGHT: f32 = 120.0;
/// Never squeeze the scrolling body below this, even in a tiny window.
const MIN_BODY_HEIGHT: f32 = 80.0;

/// Tallest card that fits a window of `window_height` (DE006).
pub fn card_max_height(window_height: f32) -> f32 {
    DIALOG_MAX_HEIGHT.min(window_height - CARD_MARGIN * 2.0)
}

/// Tallest scrolling body for `window_height`: the head and foot stay outside it.
pub fn body_max_height(window_height: f32) -> f32 {
    (card_max_height(window_height) - CHROME_HEIGHT).max(MIN_BODY_HEIGHT)
}

/// The dialog alone (backdrop + card), for an app that keeps a fixed number of
/// layers in its root `stack` (changing the tree shape resets scroll offsets).
/// `on_close: None` (while saving) disables the close button and the backdrop.
/// `window_height` caps the card so that only the body scrolls and the footer
/// stays visible in a low window.
pub fn dialog_layer<'a, M: Clone + 'a>(
    title: impl text::IntoFragment<'a>,
    body: impl Into<Element<'a, M>>,
    footer: impl Into<Element<'a, M>>,
    on_close: Option<M>,
    close_focused: bool,
    width: f32,
    window_height: f32,
) -> Element<'a, M> {
    let head = head(title, on_close.clone(), close_focused);
    let body = container(scrollable(
        container(body.into()).padding(16).width(Length::Fill),
    ))
    .max_height(body_max_height(window_height));
    let foot = container(footer.into())
        .padding(Padding::from([12.0, 16.0]))
        .width(Length::Fill);
    let card = container(column![head, rule::<M>(), body, rule::<M>(), foot])
        .width(width)
        .max_height(card_max_height(window_height).max(MIN_BODY_HEIGHT + CHROME_HEIGHT))
        .clip(true)
        .style(overlay_style);
    let backdrop = backdrop(on_close);
    opaque(stack![backdrop, center(opaque(card)).padding(16)])
}

/// Title row with the close button.
fn head<'a, M: Clone + 'a>(
    title: impl text::IntoFragment<'a>,
    on_close: Option<M>,
    close_focused: bool,
) -> Element<'a, M> {
    container(
        row![
            container(title_medium(title)).width(Length::Fill),
            icon_button_with(
                Icon::X,
                "Đóng",
                on_close,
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
    })
    .into()
}

/// Dimming layer behind a card; a press on it sends `on_close`.
fn backdrop<'a, M: Clone + 'a>(on_close: Option<M>) -> Element<'a, M> {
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
    backdrop.into()
}

/// Size of the Settings card in a window of `window` (UI-11): at most 760x560,
/// kept 32px from the sides and 80px from the top and bottom.
pub fn split_card_size(window: Size) -> Size {
    use super::metrics::settings as s;
    Size::new(
        s::WIDTH.min((window.width - 2.0 * s::MARGIN_X).max(0.0)),
        s::HEIGHT.min((window.height - 2.0 * s::MARGIN_Y).max(0.0)),
    )
}

/// Dialog with a fixed side list (`nav`) and a scrolling `body` (UI-11 Settings).
/// The head and foot stay put; only the body scrolls.
pub fn split_dialog_layer<'a, M: Clone + 'a>(
    title: impl text::IntoFragment<'a>,
    nav: impl Into<Element<'a, M>>,
    body: impl Into<Element<'a, M>>,
    footer: impl Into<Element<'a, M>>,
    on_close: M,
    close_focused: bool,
    window: Size,
) -> Element<'a, M> {
    use super::metrics::settings as s;
    let size = split_card_size(window);
    let nav = container(nav.into())
        .width(s::NAV_WIDTH)
        .height(Length::Fill)
        .padding(8)
        .style(|theme: &Theme| container::Style {
            background: Some(Background::Color(tokens(theme).bg_muted)),
            ..container::Style::default()
        });
    let vrule = container("")
        .width(1)
        .height(Length::Fill)
        .style(|theme: &Theme| container::Style {
            background: Some(Background::Color(tokens(theme).border_muted)),
            ..container::Style::default()
        });
    let content = container(scrollable(
        container(body.into()).padding(24).width(Length::Fill),
    ))
    .width(Length::Fill)
    .height(Length::Fill);
    let foot = container(footer.into())
        .padding(Padding::from([12.0, 16.0]))
        .width(Length::Fill);
    let card = container(column![
        head(title, Some(on_close.clone()), close_focused),
        rule::<M>(),
        row![nav, vrule, content].height(Length::Fill),
        rule::<M>(),
        foot
    ])
    .width(size.width)
    .height(size.height)
    .clip(true)
    .style(overlay_style);
    opaque(stack![
        backdrop(Some(on_close)),
        center(opaque(card)).padding(16)
    ])
}

/// 1px divider in `borderColor-muted`.
fn rule<'a, M: 'a>() -> Element<'a, M> {
    super::action_list::separator()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_follows_a_low_window() {
        assert_eq!(card_max_height(2000.0), DIALOG_MAX_HEIGHT);
        assert_eq!(card_max_height(700.0), 668.0);
        assert_eq!(body_max_height(700.0), 548.0);
    }

    #[test]
    fn settings_card_keeps_its_margins_and_never_exceeds_760_by_560() {
        let big = split_card_size(Size::new(1440.0, 900.0));
        assert_eq!((big.width, big.height), (760.0, 560.0));
        // 960x640 (the smallest window): 80px above and below.
        let small = split_card_size(Size::new(960.0, 640.0));
        assert_eq!((small.width, small.height), (760.0, 480.0));
        let tiny = split_card_size(Size::new(500.0, 300.0));
        assert_eq!((tiny.width, tiny.height), (436.0, 140.0));
    }

    #[test]
    fn body_keeps_a_floor_in_a_tiny_window() {
        assert_eq!(body_max_height(100.0), MIN_BODY_HEIGHT);
    }
}
