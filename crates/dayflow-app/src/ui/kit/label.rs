//! Label: a small rounded badge (e.g. "lặp").

use iced::widget::container;
use iced::{Border, Element, Padding, Theme};

use super::metrics::alpha;
use super::theme::tokens;
use super::typography::small;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tone {
    #[default]
    Default,
    Accent,
    Attention,
}

pub fn label<'a, M: 'a>(text: impl Into<String>, tone: Tone) -> Element<'a, M> {
    container(
        small(text.into()).style(move |theme: &Theme| iced::widget::text::Style {
            color: Some(match tone {
                Tone::Default => tokens(theme).fg_muted,
                Tone::Accent => tokens(theme).fg_accent,
                Tone::Attention => tokens(theme).fg_attention,
            }),
        }),
    )
    .padding(Padding::from([0.0, 7.0]))
    .style(move |theme: &Theme| {
        let t = tokens(theme);
        let color = match tone {
            Tone::Default => t.border_default,
            Tone::Accent => alpha(t.border_accent_emphasis, 0.6),
            Tone::Attention => alpha(t.border_attention_emphasis, 0.6),
        };
        container::Style {
            border: Border {
                color,
                width: 1.0,
                radius: 999.0.into(),
            },
            ..container::Style::default()
        }
    })
    .into()
}
