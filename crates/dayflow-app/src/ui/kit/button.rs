//! Button, IconButton, ButtonGroup.

use iced::widget::{button, container, row, text};
use iced::{Background, Border, Color, Element, Length, Padding, Theme, border};

use super::focus::ring;
use super::icon::{Icon, icon};
use super::metrics::{CONTROL_MEDIUM, CONTROL_SMALL, RADIUS_MEDIUM};
use super::spinner::spinner;
use super::theme::tokens;
use super::tokens::Tokens;
use super::typography::{self, BODY_MEDIUM};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Variant {
    #[default]
    Default,
    Primary,
    Danger,
    Invisible,
    /// Invisible with danger text ("Xoá" in a form footer or popover).
    InvisibleDanger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Size {
    Small,
    #[default]
    Medium,
}

/// Fixed visual state for the dev gallery (real UI never sets this).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Force {
    Hover,
    Pressed,
}

pub struct Button<'a, M> {
    label: Option<String>,
    icon: Option<Icon>,
    variant: Variant,
    size: Size,
    on_press: Option<M>,
    focused: bool,
    loading: Option<f32>,
    force: Option<Force>,
    width: Length,
    _p: std::marker::PhantomData<&'a ()>,
}

pub fn button_with<'a, M>(label: impl Into<String>) -> Button<'a, M> {
    Button {
        label: Some(label.into()),
        icon: None,
        variant: Variant::Default,
        size: Size::Medium,
        on_press: None,
        focused: false,
        loading: None,
        force: None,
        width: Length::Shrink,
        _p: std::marker::PhantomData,
    }
}

impl<'a, M> Button<'a, M> {
    pub fn primary(mut self) -> Self {
        self.variant = Variant::Primary;
        self
    }
    pub fn danger(mut self) -> Self {
        self.variant = Variant::Danger;
        self
    }
    pub fn invisible(mut self) -> Self {
        self.variant = Variant::Invisible;
        self
    }
    pub fn invisible_danger(mut self) -> Self {
        self.variant = Variant::InvisibleDanger;
        self
    }
    pub fn small(mut self) -> Self {
        self.size = Size::Small;
        self
    }
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
    pub fn on_press(mut self, message: M) -> Self {
        self.on_press = Some(message);
        self
    }
    pub fn on_press_maybe(mut self, message: Option<M>) -> Self {
        self.on_press = message;
        self
    }
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }
    /// Spinner replaces the icon, width is kept, the button is not clickable.
    /// `angle` comes from the app's spinner clock.
    pub fn loading(mut self, angle: Option<f32>) -> Self {
        self.loading = angle;
        self
    }
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }
    pub fn force(mut self, force: Option<Force>) -> Self {
        self.force = force;
        self
    }
}

/// Colors of a button in one state: (background, border, foreground/icon).
fn palette(
    t: &Tokens,
    variant: Variant,
    status: button::Status,
    force: Option<Force>,
) -> (Option<Color>, Color, Color) {
    let status = match (force, status) {
        (Some(Force::Hover), _) => button::Status::Hovered,
        (Some(Force::Pressed), _) => button::Status::Pressed,
        (None, s) => s,
    };
    use button::Status::*;
    match variant {
        Variant::Default => {
            let bg = match status {
                Active => t.control_bg_rest,
                Hovered => t.control_bg_hover,
                Pressed => t.control_bg_active,
                Disabled => t.control_bg_disabled,
            };
            let fg = if status == Disabled {
                t.fg_disabled
            } else {
                t.fg_default
            };
            (Some(bg), t.control_border_rest, fg)
        }
        Variant::Primary => {
            let (bg, fg) = match status {
                Active => (t.primary_bg_rest, t.primary_fg),
                Hovered => (t.primary_bg_hover, t.primary_fg),
                Pressed => (t.primary_bg_active, t.primary_fg),
                Disabled => (t.primary_bg_disabled, t.primary_fg_disabled),
            };
            (Some(bg), t.primary_border, fg)
        }
        Variant::Danger => match status {
            Active => (
                Some(t.control_bg_rest),
                t.control_border_rest,
                t.danger_fg_rest,
            ),
            Hovered => (Some(t.danger_bg_hover), t.danger_border_hover, t.primary_fg),
            Pressed => (
                Some(t.danger_bg_active),
                t.danger_border_hover,
                t.primary_fg,
            ),
            Disabled => (
                Some(t.control_bg_disabled),
                t.control_border_rest,
                t.danger_fg_disabled,
            ),
        },
        Variant::Invisible => {
            let bg = match status {
                Active => None,
                Hovered => Some(t.control_bg_hover),
                Pressed => Some(t.control_bg_active),
                Disabled => None,
            };
            let fg = if status == Disabled {
                t.fg_disabled
            } else {
                t.fg_default
            };
            (bg, Color::TRANSPARENT, fg)
        }
        Variant::InvisibleDanger => {
            let bg = match status {
                Active | Disabled => None,
                Hovered => Some(t.bg_danger_muted),
                Pressed => Some(t.danger_bg_active),
            };
            let fg = match status {
                Disabled => t.danger_fg_disabled,
                Pressed => t.primary_fg,
                _ => t.danger_fg_rest,
            };
            (bg, Color::TRANSPARENT, fg)
        }
    }
}

pub(crate) fn style_for(
    theme: &Theme,
    status: button::Status,
    variant: Variant,
    force: Option<Force>,
    radius: border::Radius,
    bordered: bool,
) -> button::Style {
    let t = tokens(theme);
    let (bg, border_color, fg) = palette(t, variant, status, force);
    button::Style {
        background: bg.map(Background::Color),
        text_color: fg,
        border: Border {
            color: border_color,
            width: if bordered { 1.0 } else { 0.0 },
            radius,
        },
        ..button::Style::default()
    }
}

impl<'a, M: Clone + 'a> Button<'a, M> {
    fn build(self, radius: border::Radius, bordered: bool) -> Element<'a, M> {
        let Self {
            label,
            icon: ic,
            variant,
            size,
            on_press,
            focused,
            loading,
            force,
            width,
            ..
        } = self;
        let height = match size {
            Size::Small => CONTROL_SMALL,
            Size::Medium => CONTROL_MEDIUM,
        };
        let busy = loading.is_some();
        let disabled = busy || on_press.is_none();
        // Leading slot: spinner while loading, else the icon. The spinner keeps the
        // icon's width so the button does not jump. SVG colors cannot follow the
        // button status, so the glyph is built per status.
        let lead = |status: button::Status| -> Option<Element<'a, M>> {
            let color = move |theme: &Theme| palette(tokens(theme), variant, status, force).2;
            match (loading, ic) {
                (Some(angle), _) => Some(spinner(angle, 16.0).style(color).into()),
                (None, Some(i)) => Some(
                    icon(i, 16.0, Color::BLACK)
                        .style(move |theme: &Theme, _| iced::widget::svg::Style {
                            color: Some(color(theme)),
                        })
                        .into(),
                ),
                _ => None,
            }
        };
        let label_text = |label: String| {
            text(label)
                .size(BODY_MEDIUM.size)
                .line_height(iced::widget::text::LineHeight::Absolute(
                    BODY_MEDIUM.line_height.into(),
                ))
                .font(typography::font(iced::font::Weight::Medium))
        };
        let content_for = |status: button::Status| -> Element<'a, M> {
            let mut r = row![].spacing(8).align_y(iced::Center);
            if let Some(l) = lead(status) {
                r = r.push(l);
            }
            if let Some(label) = label.clone() {
                r = r.push(label_text(label));
            }
            container(r)
                .padding(Padding::from([0.0, 12.0]))
                .center_y(Length::Fill)
                .into()
        };
        let rest = if disabled {
            button::Status::Disabled
        } else {
            button::Status::Active
        };
        let mut content = content_for(rest);
        // Danger turns white on hover: draw a second copy over the first while hovered.
        // The padding lives inside the content so its bounds equal the button's.
        if variant == Variant::Danger && !disabled && force.is_none() && ic.is_some() {
            content = iced::widget::hover(content, content_for(button::Status::Hovered));
        } else if force.is_some() && !disabled {
            content = content_for(button::Status::Hovered);
        }
        let b = button(content)
            .padding(0)
            .height(height)
            .width(width)
            .style(move |theme, status| style_for(theme, status, variant, force, radius, bordered))
            .on_press_maybe(if busy { None } else { on_press });
        let b = container(b).center_y(Length::Shrink);
        ring(b, focused, radius)
    }
}

impl<'a, M: Clone + 'a> From<Button<'a, M>> for Element<'a, M> {
    fn from(b: Button<'a, M>) -> Self {
        b.build(RADIUS_MEDIUM.into(), true)
    }
}

/// Square icon-only button. `label` is required: it is the tooltip and the accessible name.
pub fn icon_button<'a, M: Clone + 'a>(
    icon_: Icon,
    label: &'a str,
    on_press: M,
    focused: bool,
) -> Element<'a, M> {
    icon_button_with(
        icon_,
        label,
        Some(on_press),
        focused,
        Variant::Invisible,
        None,
    )
}

pub fn icon_button_with<'a, M: Clone + 'a>(
    icon_: Icon,
    label: &'a str,
    on_press: Option<M>,
    focused: bool,
    variant: Variant,
    force: Option<Force>,
) -> Element<'a, M> {
    icon_button_sized(
        icon_,
        label,
        on_press,
        focused,
        variant,
        force,
        CONTROL_MEDIUM,
    )
}

/// [`icon_button_with`] with a custom square size (the mini month uses 28).
pub fn icon_button_sized<'a, M: Clone + 'a>(
    icon_: Icon,
    label: &'a str,
    on_press: Option<M>,
    focused: bool,
    variant: Variant,
    force: Option<Force>,
    size: f32,
) -> Element<'a, M> {
    let b = icon_button_bare(icon_, on_press, focused, variant, force, size);
    super::tooltip::tip(b, label)
}

/// Icon button that opens a menu or popup. `label` is its tooltip, shown only
/// while the menu is closed: an open menu sits where the tooltip would be and
/// the tooltip is drawn over it (DE011).
pub fn menu_icon_button<'a, M: Clone + 'a>(
    icon_: Icon,
    label: &'a str,
    on_press: Option<M>,
    focused: bool,
    variant: Variant,
    open: bool,
) -> Element<'a, M> {
    let b = icon_button_bare(icon_, on_press, focused, variant, None, CONTROL_MEDIUM);
    if open {
        b
    } else {
        super::tooltip::tip(b, label)
    }
}

/// The square icon button with its focus ring, without a tooltip.
fn icon_button_bare<'a, M: Clone + 'a>(
    icon_: Icon,
    on_press: Option<M>,
    focused: bool,
    variant: Variant,
    force: Option<Force>,
    size: f32,
) -> Element<'a, M> {
    let disabled = on_press.is_none();
    let glyph = icon(icon_, 16.0, Color::BLACK).style(move |theme: &Theme, _| {
        let status = if disabled {
            button::Status::Disabled
        } else {
            button::Status::Active
        };
        iced::widget::svg::Style {
            color: Some(palette(tokens(theme), variant, status, force).2),
        }
    });
    let b = button(container(glyph).center(Length::Fill))
        .width(size)
        .height(size)
        .padding(0)
        .style(move |theme, status| {
            style_for(
                theme,
                status,
                variant,
                force,
                RADIUS_MEDIUM.into(),
                variant != Variant::Invisible,
            )
        })
        .on_press_maybe(on_press);
    ring(b, focused, RADIUS_MEDIUM)
}

/// One item of a [`button_group`].
pub struct GroupItem<M> {
    pub label: String,
    pub icon: Option<Icon>,
    pub on_press: M,
    pub focused: bool,
    /// Icon-only item: the label is not drawn and shown as a tooltip instead.
    pub icon_only: bool,
}

/// Joined buttons sharing one 1px outline (Trước / Hôm nay / Sau).
pub fn button_group<'a, M: Clone + 'a>(items: Vec<GroupItem<M>>) -> Element<'a, M> {
    let mut r = row![];
    let n = items.len();
    for (i, item) in items.into_iter().enumerate() {
        let tip = item.icon_only.then(|| item.label.clone());
        let mut b = button_with::<M>(item.label)
            .on_press(item.on_press)
            .focused(item.focused);
        if item.icon_only && item.icon.is_some() {
            b.label = None;
        }
        let b = if let Some(ic) = item.icon {
            b.icon(ic)
        } else {
            b
        };
        // Inner radius = outer radius minus the 1px group border.
        let inner = RADIUS_MEDIUM - 1.0;
        let radius = border::Radius {
            top_left: if i == 0 { inner } else { 0.0 },
            bottom_left: if i == 0 { inner } else { 0.0 },
            top_right: if i + 1 == n { inner } else { 0.0 },
            bottom_right: if i + 1 == n { inner } else { 0.0 },
        };
        let b = b.build(radius, false);
        r = r.push(match tip {
            Some(t) => super::tooltip::tip(b, t),
            None => b,
        });
        if i + 1 < n {
            r = r.push(
                container("")
                    .width(1)
                    .height(Length::Fill)
                    .style(|theme: &Theme| container::Style {
                        background: Some(Background::Color(tokens(theme).control_border_rest)),
                        ..container::Style::default()
                    }),
            );
        }
    }
    container(r)
        .height(CONTROL_MEDIUM)
        .clip(true)
        .style(|theme: &Theme| container::Style {
            border: Border {
                color: tokens(theme).control_border_rest,
                width: 1.0,
                radius: RADIUS_MEDIUM.into(),
            },
            ..container::Style::default()
        })
        .into()
}
