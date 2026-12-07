//! Comparison table of the conflict dialog: field | server | mine, with
//! highlighted (attention) cells.

use iced::widget::{Column, column, container, row, text};
use iced::{Background, Border, Element, Length, Padding, Theme};

use super::action_list::separator;
use super::metrics::{RADIUS_MEDIUM, form::FIELD_COLUMN};
use super::theme::tokens;
use super::typography::{self, body, small};

pub struct CompareRow {
    pub field: String,
    pub left: String,
    pub right: String,
    pub left_marked: bool,
    pub right_marked: bool,
}

pub fn compare_table<'a, M: 'a>(
    left_title: &'a str,
    right_title: &'a str,
    rows: Vec<CompareRow>,
) -> Element<'a, M> {
    let muted = |theme: &Theme| text::Style {
        color: Some(tokens(theme).fg_muted),
    };
    let pad = Padding::from([8.0, 12.0]);
    let head = container(
        row![
            container(text("")).width(FIELD_COLUMN),
            container(small(left_title).style(muted)).width(Length::FillPortion(1)),
            container(small(right_title).style(muted)).width(Length::FillPortion(1)),
        ]
        .padding(pad),
    )
    .style(|theme: &Theme| container::Style {
        background: Some(Background::Color(tokens(theme).bg_muted)),
        ..container::Style::default()
    });
    let mut col = Column::new().push(head);
    for r in rows {
        let cell = |s: String, marked: bool| {
            container(body(s))
                .padding(pad)
                .width(Length::FillPortion(1))
                .height(Length::Fill)
                .style(move |theme: &Theme| container::Style {
                    background: marked.then(|| Background::Color(tokens(theme).bg_attention_muted)),
                    ..container::Style::default()
                })
        };
        col = col.push(separator::<M>()).push(
            row![
                container(body(r.field).font(typography::font(iced::font::Weight::Semibold)))
                    .padding(pad)
                    .width(FIELD_COLUMN),
                cell(r.left, r.left_marked),
                cell(r.right, r.right_marked),
            ]
            .height(Length::Shrink),
        );
    }
    container(column![col])
        .clip(true)
        .style(|theme: &Theme| container::Style {
            border: Border {
                color: tokens(theme).border_default,
                width: 1.0,
                radius: RADIUS_MEDIUM.into(),
            },
            ..container::Style::default()
        })
        .into()
}
