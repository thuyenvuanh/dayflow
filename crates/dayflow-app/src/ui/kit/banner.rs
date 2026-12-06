//! Banner (inline) and Notice (floating, self-dismissing) .

use iced::widget::{column, container, row, space};
use iced::{Background, Border, Color, Element, Length, Padding, Theme};

use super::button::{button_with, icon_button};
use super::icon::{Icon, icon};
use super::metrics::{NOTICE_WIDTH, RADIUS_MEDIUM, alpha};
use super::theme::tokens;
use super::tokens::Tokens;
use super::typography::{BODY_MEDIUM, body};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Info,
    Warning,
    Critical,
}

impl Severity {
    fn icon(self) -> Icon {
        match self {
            Severity::Info => Icon::Check,
            Severity::Warning | Severity::Critical => Icon::Alert,
        }
    }

    /// (background, border, icon/title accent)
    fn colors(self, t: &Tokens) -> (Color, Color, Color) {
        match self {
            Severity::Info => (
                t.bg_accent_muted,
                alpha(t.border_accent_emphasis, 0.4),
                t.fg_accent,
            ),
            Severity::Warning => (
                t.bg_attention_muted,
                alpha(t.border_attention_emphasis, 0.4),
                t.fg_attention,
            ),
            Severity::Critical => (
                t.bg_danger_muted,
                alpha(t.border_danger_emphasis, 0.4),
                t.fg_danger,
            ),
        }
    }
}

pub struct Banner<'a, M> {
    severity: Severity,
    title: String,
    description: Option<String>,
    action: Option<(String, M)>,
    dismiss: Option<M>,
    floating: bool,
    _p: std::marker::PhantomData<&'a ()>,
}

pub fn banner<'a, M>(severity: Severity, title: impl Into<String>) -> Banner<'a, M> {
    Banner {
        severity,
        title: title.into(),
        description: None,
        action: None,
        dismiss: None,
        floating: false,
        _p: std::marker::PhantomData,
    }
}

impl<'a, M> Banner<'a, M> {
    pub fn description(mut self, d: impl Into<String>) -> Self {
        self.description = Some(d.into());
        self
    }
    pub fn action(mut self, label: impl Into<String>, message: M) -> Self {
        self.action = Some((label.into(), message));
        self
    }
    pub fn dismiss(mut self, message: M) -> Self {
        self.dismiss = Some(message);
        self
    }
    /// Floating variant used by `Notice`: fixed width, shadow, opaque background.
    pub(crate) fn floating(mut self) -> Self {
        self.floating = true;
        self
    }
}

impl<'a, M: Clone + 'a> From<Banner<'a, M>> for Element<'a, M> {
    fn from(b: Banner<'a, M>) -> Self {
        let sev = b.severity;
        let glyph = icon(sev.icon(), 16.0, Color::BLACK).style(move |theme: &Theme, _| {
            iced::widget::svg::Style {
                color: Some(sev.colors(tokens(theme)).2),
            }
        });
        let mut text_col = column![BODY_MEDIUM.semibold().text(b.title)].spacing(2);
        if let Some(d) = b.description {
            text_col = text_col.push(body(d).style(|theme: &Theme| iced::widget::text::Style {
                color: Some(tokens(theme).fg_muted),
            }));
        }
        let mut r = row![
            container(glyph).padding(Padding {
                top: 2.0,
                ..Padding::ZERO
            }),
            text_col.width(Length::Fill)
        ]
        .spacing(12);
        if let Some((label, m)) = b.action {
            r = r.push(button_with::<M>(label).small().on_press(m));
        }
        if let Some(m) = b.dismiss {
            r = r.push(icon_button(Icon::X, "Đóng", m, false));
        }
        let floating = b.floating;
        let mut c = container(r.align_y(iced::Alignment::Start))
            .padding(12)
            .style(move |theme: &Theme| {
                let t = tokens(theme);
                let (bg, border, _) = sev.colors(t);
                let base = container::Style {
                    background: Some(Background::Color(if floating {
                        // Opaque: tinted banner colors are translucent in dark mode.
                        super::calendar::composite(bg, t.overlay)
                    } else {
                        bg
                    })),
                    border: Border {
                        color: border,
                        width: 1.0,
                        radius: RADIUS_MEDIUM.into(),
                    },
                    ..container::Style::default()
                };
                if floating {
                    container::Style {
                        shadow: super::dialog::shadow(t),
                        ..base
                    }
                } else {
                    base
                }
            });
        if floating {
            c = c.width(NOTICE_WIDTH);
        }
        let _ = space::horizontal;
        c.into()
    }
}
