//! UI-6: small month calendar shown under a date field.

use chrono::{Datelike, NaiveDate};
use iced::widget::{Column, button, column, container, row, text};
use iced::{Background, Border, Element, Length, Padding, Theme};

use super::button::icon_button;
use super::dialog::overlay_style;
use super::focus::ring;
use super::icon::Icon;
use super::metrics::{RADIUS_MEDIUM, form::DAY_CELL};
use super::theme::tokens;
use super::typography::{self, BODY_MEDIUM, CAPTION};

const WEEKDAYS: [&str; 7] = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];

pub struct DatePicker<'a, M> {
    /// Any day of the month shown.
    pub month: NaiveDate,
    /// The 42 days of the grid (Monday first), from the caller.
    pub days: Vec<NaiveDate>,
    pub selected: NaiveDate,
    pub today: NaiveDate,
    /// Keyboard cursor (ring).
    pub cursor: NaiveDate,
    pub on_pick: Box<dyn Fn(NaiveDate) -> M + 'a>,
    pub on_prev: M,
    pub on_next: M,
}

impl<'a, M: Clone + 'a> From<DatePicker<'a, M>> for Element<'a, M> {
    fn from(p: DatePicker<'a, M>) -> Self {
        let title = typography::TITLE_SMALL
            .text(format!("Tháng {}, {}", p.month.month(), p.month.year()))
            .width(Length::Fill);
        let head = row![
            title,
            icon_button(Icon::ChevronLeft, "Tháng trước", p.on_prev, false),
            icon_button(Icon::ChevronRight, "Tháng sau", p.on_next, false),
        ]
        .align_y(iced::Center);

        let mut weeks = Column::new().spacing(2);
        weeks = weeks.push(row(WEEKDAYS.iter().map(|w| {
            container(CAPTION.text(*w).style(|theme: &Theme| text::Style {
                color: Some(tokens(theme).fg_muted),
            }))
            .center_x(DAY_CELL)
            .into()
        })));
        for week in p.days.chunks(7) {
            weeks = weeks.push(row(week.iter().map(|d| {
                cell(
                    *d,
                    d.month() == p.month.month(),
                    *d == p.selected,
                    *d == p.today,
                    *d == p.cursor,
                    (p.on_pick)(*d),
                )
            })));
        }
        // Fixed width: the title is `Fill`, so without it the popup would take
        // the whole window.
        container(column![head, weeks].spacing(8).width(7.0 * DAY_CELL))
            .padding(Padding::from(8.0))
            .style(overlay_style)
            .into()
    }
}

fn cell<'a, M: Clone + 'a>(
    d: NaiveDate,
    in_month: bool,
    selected: bool,
    today: bool,
    cursor: bool,
    on_press: M,
) -> Element<'a, M> {
    let label = text(d.day().to_string())
        .size(BODY_MEDIUM.size)
        .font(typography::default_font())
        .style(move |theme: &Theme| {
            let t = tokens(theme);
            text::Style {
                color: Some(if selected {
                    t.fg_on_emphasis
                } else if in_month {
                    t.fg_default
                } else {
                    t.fg_muted
                }),
            }
        });
    let b = button(container(label).center(Length::Fill))
        .width(DAY_CELL)
        .height(DAY_CELL)
        .padding(0)
        .on_press(on_press)
        .style(move |theme: &Theme, status| {
            let t = tokens(theme);
            let bg = if selected {
                Some(t.bg_accent_emphasis)
            } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                Some(t.control_bg_hover)
            } else {
                None
            };
            button::Style {
                background: bg.map(Background::Color),
                border: Border {
                    color: if today && !selected {
                        t.border_accent_emphasis
                    } else {
                        iced::Color::TRANSPARENT
                    },
                    width: 1.0,
                    radius: RADIUS_MEDIUM.into(),
                },
                ..button::Style::default()
            }
        });
    ring(b, cursor, RADIUS_MEDIUM)
}
