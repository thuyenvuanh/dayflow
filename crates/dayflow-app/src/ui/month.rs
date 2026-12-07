//! Month view: header with navigation and a 6x7 day grid (weeks start Monday).

use chrono::{Datelike, Days, NaiveDate};
use iced::widget::{Column, Row, column, container, row, space};
use iced::{Element, Fill};

use super::kit::button::{GroupItem, button_group};
use super::kit::icon::Icon;
use super::kit::metrics;
use super::kit::{surface, typography as ty};
use crate::app::{FocusStop, Message};

const WEEKDAYS: [&str; 7] = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];

/// `focus` is the stop whose ring is visible (keyboard focus), if any.
pub fn header<'a>(month: NaiveDate, focus: Option<FocusStop>) -> Element<'a, Message> {
    let item = |label: &str, icon: Option<Icon>, on_press, stop| GroupItem {
        label: label.into(),
        icon,
        on_press,
        focused: focus == Some(stop),
    };
    row![
        ty::title_medium(format!("Tháng {} {}", month.month(), month.year())),
        space::horizontal(),
        button_group(vec![
            item(
                "Trước",
                Some(Icon::ChevronLeft),
                Message::PrevMonth,
                FocusStop::Prev
            ),
            item("Hôm nay", None, Message::Today, FocusStop::Today),
            item(
                "Sau",
                Some(Icon::ChevronRight),
                Message::NextMonth,
                FocusStop::Next
            ),
        ]),
    ]
    .spacing(metrics::SPACE_2)
    .align_y(iced::Center)
    .into()
}

pub fn month_grid<'a>(month: NaiveDate, today: NaiveDate) -> Element<'a, Message> {
    let weekday_row = Row::with_children(WEEKDAYS.iter().map(|d| {
        container(ty::small(*d).style(surface::muted))
            .width(Fill)
            .center_x(Fill)
            .into()
    }))
    .spacing(metrics::GRID_GAP);

    let grid_start = month - Days::new(month.weekday().num_days_from_monday() as u64);
    let weeks = (0..6).map(|week| {
        Row::with_children((0..7).map(|weekday| {
            let date = grid_start + Days::new(week * 7 + weekday);
            day_cell(date, date.month() == month.month(), date == today)
        }))
        .spacing(metrics::GRID_GAP)
        .height(Fill)
        .into()
    });

    column![
        weekday_row,
        Column::with_children(weeks).spacing(metrics::GRID_GAP)
    ]
    .spacing(metrics::SPACE_2)
    .height(Fill)
    .into()
}

fn day_cell<'a>(date: NaiveDate, in_month: bool, is_today: bool) -> Element<'a, Message> {
    let label = ty::body(date.day().to_string());
    let label = if in_month {
        label
    } else {
        label.style(surface::muted)
    };
    container(label)
        .padding(metrics::SPACE_2)
        .width(Fill)
        .height(Fill)
        .style(surface::cell(is_today, !in_month))
        .into()
}
