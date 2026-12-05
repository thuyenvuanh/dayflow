//! Month view: header with navigation and a 6x7 day grid (weeks start Monday).

use chrono::{Datelike, Days, NaiveDate};
use iced::widget::{Column, Row, button, column, container, row, space, text};
use iced::{Element, Fill};

use super::style;
use crate::app::Message;

const WEEKDAYS: [&str; 7] = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];

pub fn header<'a>(month: NaiveDate) -> Element<'a, Message> {
    row![
        text(format!("Tháng {} {}", month.month(), month.year())).size(28),
        space::horizontal(),
        button("Hôm nay").on_press(Message::Today),
        button("‹").on_press(Message::PrevMonth),
        button("›").on_press(Message::NextMonth),
    ]
    .spacing(8)
    .align_y(iced::Center)
    .into()
}

pub fn month_grid<'a>(month: NaiveDate, today: NaiveDate) -> Element<'a, Message> {
    let weekday_row = Row::with_children(WEEKDAYS.iter().map(|d| {
        container(text(*d).size(13).color(style::MUTED_TEXT))
            .width(Fill)
            .center_x(Fill)
            .into()
    }))
    .spacing(6);

    let grid_start = month - Days::new(month.weekday().num_days_from_monday() as u64);
    let weeks = (0..6).map(|week| {
        Row::with_children((0..7).map(|weekday| {
            let date = grid_start + Days::new(week * 7 + weekday);
            day_cell(date, date.month() == month.month(), date == today)
        }))
        .spacing(6)
        .height(Fill)
        .into()
    });

    column![weekday_row, Column::with_children(weeks).spacing(6)]
        .spacing(8)
        .height(Fill)
        .into()
}

fn day_cell<'a>(date: NaiveDate, in_month: bool, is_today: bool) -> Element<'a, Message> {
    let label = text(date.day().to_string()).size(14);
    let label = if in_month {
        label
    } else {
        label.color(style::MUTED_TEXT)
    };
    container(label)
        .padding(8)
        .width(Fill)
        .height(Fill)
        .style(style::day_cell(is_today, in_month))
        .into()
}
