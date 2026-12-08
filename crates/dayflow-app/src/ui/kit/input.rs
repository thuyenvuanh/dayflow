//! TextInput, Textarea, FormControl.

use iced::widget::{column, container, row, stack, text_editor, text_input};
use iced::{Background, Border, Color, Element, Length, Padding, Theme};

use super::button::{Variant, icon_button_with};
use super::icon::{Icon, icon};
use super::metrics::{CONTROL_MEDIUM, RADIUS_MEDIUM};
use super::theme::tokens;
use super::typography::{self, BODY_MEDIUM, CAPTION};

fn input_style(theme: &Theme, status: text_input::Status, error: bool) -> text_input::Style {
    let t = tokens(theme);
    let disabled = matches!(status, text_input::Status::Disabled);
    let focused = matches!(status, text_input::Status::Focused { .. });
    let (color, width) = match (error, focused) {
        (true, _) => (t.border_danger_emphasis, if focused { 2.0 } else { 1.0 }),
        (false, true) => (t.border_accent_emphasis, 2.0),
        (false, false) => (t.control_border_rest, 1.0),
    };
    text_input::Style {
        background: Background::Color(if disabled {
            t.control_bg_disabled
        } else {
            t.bg_default
        }),
        border: Border {
            color,
            width,
            radius: RADIUS_MEDIUM.into(),
        },
        icon: t.fg_muted,
        placeholder: t.control_fg_placeholder,
        value: if disabled {
            t.fg_disabled
        } else {
            t.fg_default
        },
        selection: super::metrics::alpha(t.bg_accent_emphasis, 0.3),
    }
}

/// Single-line input. `secure` adds the show/hide button inside the field.
pub struct TextInput<'a, M> {
    placeholder: &'a str,
    value: &'a str,
    on_input: Option<Box<dyn Fn(String) -> M + 'a>>,
    on_submit: Option<M>,
    error: bool,
    secure: Option<SecureToggle<M>>,
    id: Option<iced::widget::Id>,
    leading: Option<Icon>,
}

pub struct SecureToggle<M> {
    pub hidden: bool,
    pub on_toggle: M,
}

pub fn text_field<'a, M>(placeholder: &'a str, value: &'a str) -> TextInput<'a, M> {
    TextInput {
        placeholder,
        value,
        on_input: None,
        on_submit: None,
        error: false,
        secure: None,
        id: None,
        leading: None,
    }
}

impl<'a, M: Clone + 'a> TextInput<'a, M> {
    pub fn on_input(mut self, f: impl Fn(String) -> M + 'a) -> Self {
        self.on_input = Some(Box::new(f));
        self
    }
    pub fn on_submit(mut self, m: M) -> Self {
        self.on_submit = Some(m);
        self
    }
    pub fn error(mut self, error: bool) -> Self {
        self.error = error;
        self
    }
    pub fn secure(mut self, toggle: SecureToggle<M>) -> Self {
        self.secure = Some(toggle);
        self
    }
    pub fn id(mut self, id: impl Into<iced::widget::Id>) -> Self {
        self.id = Some(id.into());
        self
    }
    /// A 16px glyph inside the field on the left (the date field's calendar).
    pub fn leading(mut self, icon: Icon) -> Self {
        self.leading = Some(icon);
        self
    }
}

impl<'a, M: Clone + 'a> From<TextInput<'a, M>> for Element<'a, M> {
    fn from(f: TextInput<'a, M>) -> Self {
        let error = f.error;
        let has_toggle = f.secure.is_some();
        let leading = f.leading;
        let mut input = text_input(f.placeholder, f.value)
            .size(BODY_MEDIUM.size)
            .line_height(iced::widget::text::LineHeight::Absolute(
                BODY_MEDIUM.line_height.into(),
            ))
            .font(typography::default_font())
            .padding(Padding {
                top: 5.0,
                bottom: 5.0,
                left: if leading.is_some() { 36.0 } else { 12.0 },
                right: if has_toggle { 36.0 } else { 12.0 },
            })
            .width(Length::Fill)
            .style(move |theme, status| input_style(theme, status, error));
        if let Some(on_input) = f.on_input {
            input = input.on_input(on_input);
        }
        if let Some(m) = f.on_submit {
            input = input.on_submit(m);
        }
        if let Some(id) = f.id {
            input = input.id(id);
        }
        if let Some(sec) = &f.secure {
            input = input.secure(sec.hidden);
        }
        if let Some(i) = leading {
            let glyph =
                icon(i, 16.0, Color::BLACK).style(|theme: &Theme, _| iced::widget::svg::Style {
                    color: Some(tokens(theme).fg_muted),
                });
            return stack![
                input,
                container(glyph).center_y(CONTROL_MEDIUM).padding(Padding {
                    left: 12.0,
                    ..Padding::ZERO
                })
            ]
            .into();
        }
        match f.secure {
            None => input.into(),
            Some(sec) => {
                let eye = icon_button_with(
                    if sec.hidden {
                        Icon::Eye
                    } else {
                        Icon::EyeClosed
                    },
                    if sec.hidden {
                        "Hiện mật khẩu"
                    } else {
                        "Ẩn mật khẩu"
                    },
                    Some(sec.on_toggle),
                    false,
                    Variant::Invisible,
                    None,
                );
                stack![
                    input,
                    container(container(eye).width(28).height(28))
                        .align_right(Length::Fill)
                        .center_y(CONTROL_MEDIUM)
                        .padding(Padding {
                            right: 2.0,
                            ..Padding::ZERO
                        })
                ]
                .into()
            }
        }
    }
}

/// Multi-line input over an app-owned `text_editor::Content`.
pub fn textarea<'a, M: Clone + 'a>(
    content: &'a text_editor::Content,
    placeholder: &'a str,
    on_action: impl Fn(text_editor::Action) -> M + 'a,
    error: bool,
) -> Element<'a, M> {
    textarea_with(content, placeholder, Some(on_action), error, None, None)
}

/// [`textarea`] that can be read-only (`on_action: None`) and sends `on_submit`
/// on Ctrl+Enter instead of inserting a line break.
pub fn textarea_with<'a, M: Clone + 'a>(
    content: &'a text_editor::Content,
    placeholder: &'a str,
    on_action: Option<impl Fn(text_editor::Action) -> M + 'a>,
    error: bool,
    on_submit: Option<M>,
    id: Option<&'static str>,
) -> Element<'a, M> {
    let mut editor = text_editor(content).placeholder(placeholder);
    if let Some(id) = id {
        editor = editor.id(id);
    }
    if let Some(f) = on_action {
        editor = editor.on_action(f);
    }
    if let Some(submit) = on_submit {
        editor = editor.key_binding(move |press| {
            let enter = matches!(
                press.key.as_ref(),
                iced::keyboard::Key::Named(iced::keyboard::key::Named::Enter)
            );
            if enter && press.modifiers.command() {
                Some(text_editor::Binding::Custom(submit.clone()))
            } else {
                text_editor::Binding::from_key_press(press)
            }
        });
    }
    editor
        .size(BODY_MEDIUM.size)
        .line_height(iced::widget::text::LineHeight::Absolute(
            BODY_MEDIUM.line_height.into(),
        ))
        .font(typography::default_font())
        .padding(Padding::from([6.0, 12.0]))
        .min_height(72)
        .style(move |theme, status| {
            let t = tokens(theme);
            let focused = matches!(status, text_editor::Status::Focused { .. });
            let disabled = matches!(status, text_editor::Status::Disabled);
            let (color, width) = match (error, focused) {
                (true, _) => (t.border_danger_emphasis, if focused { 2.0 } else { 1.0 }),
                (false, true) => (t.border_accent_emphasis, 2.0),
                (false, false) => (t.control_border_rest, 1.0),
            };
            text_editor::Style {
                background: Background::Color(if disabled {
                    t.control_bg_disabled
                } else {
                    t.bg_default
                }),
                border: Border {
                    color,
                    width,
                    radius: RADIUS_MEDIUM.into(),
                },
                placeholder: t.control_fg_placeholder,
                value: if disabled {
                    t.fg_disabled
                } else {
                    t.fg_default
                },
                selection: super::metrics::alpha(t.bg_accent_emphasis, 0.3),
            }
        })
        .into()
}

/// Label + input + caption or error. The error replaces the caption (same slot).
pub fn form_control<'a, M: Clone + 'a>(
    label: &'a str,
    required: bool,
    input: impl Into<Element<'a, M>>,
    caption: Option<&'a str>,
    error: Option<&'a str>,
) -> Element<'a, M> {
    let mut head = row![
        typography::TITLE_SMALL
            .text(label)
            .size(14)
            .line_height(iced::widget::text::LineHeight::Absolute(20.0.into()))
    ]
    .spacing(4);
    if required {
        head = head.push(
            typography::body("*").style(|theme: &Theme| iced::widget::text::Style {
                color: Some(tokens(theme).fg_danger),
            }),
        );
    }
    let mut col = column![head, input.into()].spacing(4);
    if let Some(e) = error {
        col = col.push(field_error(e));
    } else if let Some(c) = caption {
        col = col.push(
            CAPTION
                .text(c)
                .style(|theme: &Theme| iced::widget::text::Style {
                    color: Some(tokens(theme).fg_muted),
                }),
        );
    }
    col.into()
}

/// Red alert glyph + message under a field ("Nhập giờ dạng 09:30").
pub fn field_error<'a, M: 'a>(e: &'a str) -> Element<'a, M> {
    row![
        icon(Icon::Alert, 12.0, Color::BLACK).style(|theme: &Theme, _| {
            iced::widget::svg::Style {
                color: Some(tokens(theme).fg_danger),
            }
        }),
        CAPTION
            .text(e)
            .style(|theme: &Theme| iced::widget::text::Style {
                color: Some(tokens(theme).fg_danger)
            }),
    ]
    .spacing(4)
    .align_y(iced::Center)
    .into()
}

/// Field label alone (a group like "Thời gian"), same style as [`form_control`]'s.
pub fn field_label<'a, M: 'a>(label: &'a str) -> Element<'a, M> {
    typography::TITLE_SMALL
        .text(label)
        .size(14)
        .line_height(iced::widget::text::LineHeight::Absolute(20.0.into()))
        .into()
}

/// Muted caption under a field.
pub fn field_caption<'a, M: 'a>(c: &'a str) -> Element<'a, M> {
    CAPTION
        .text(c)
        .style(|theme: &Theme| iced::widget::text::Style {
            color: Some(tokens(theme).fg_muted),
        })
        .into()
}
