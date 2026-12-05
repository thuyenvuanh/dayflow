//! Application state and the Elm-style update loop.

use chrono::{Datelike, Local, NaiveDate};
use dayflow_core::AppConfig;
use iced::widget::{column, container, row};
use iced::{Element, Fill, Task, Theme};

use crate::ui;

#[derive(Debug, Clone)]
pub enum Message {
    PrevMonth,
    NextMonth,
    Today,
}

pub struct Dayflow {
    config: AppConfig,
    today: NaiveDate,
    /// First day of the month shown in the grid.
    visible_month: NaiveDate,
}

impl Dayflow {
    pub fn new() -> (Self, Task<Message>) {
        let config = AppConfig::default_path()
            .and_then(|path| AppConfig::load(&path))
            .unwrap_or_else(|e| {
                tracing::warn!("using default config: {e}");
                AppConfig::default()
            });
        let today = Local::now().date_naive();
        let state = Self {
            config,
            today,
            visible_month: first_of_month(today),
        };
        (state, Task::none())
    }

    pub fn title(&self) -> String {
        "Dayflow".into()
    }

    pub fn theme(&self) -> Theme {
        ui::theme()
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::PrevMonth => {
                self.visible_month = shift_month(self.visible_month, -1);
            }
            Message::NextMonth => {
                self.visible_month = shift_month(self.visible_month, 1);
            }
            Message::Today => {
                self.today = Local::now().date_naive();
                self.visible_month = first_of_month(self.today);
            }
        }
        Task::none()
    }

    pub fn view(&self) -> Element<'_, Message> {
        let sidebar = ui::sidebar(self.config.server.as_ref());
        let main = column![
            ui::header(self.visible_month),
            ui::month_grid(self.visible_month, self.today),
        ]
        .spacing(16)
        .padding(24);

        container(row![sidebar, main].height(Fill))
            .style(ui::app_background)
            .into()
    }
}

fn first_of_month(date: NaiveDate) -> NaiveDate {
    date.with_day(1).expect("day 1 always exists")
}

fn shift_month(first: NaiveDate, delta: i32) -> NaiveDate {
    let months = first.year() * 12 + first.month0() as i32 + delta;
    NaiveDate::from_ymd_opt(months.div_euclid(12), months.rem_euclid(12) as u32 + 1, 1)
        .expect("valid first of month")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shifts_across_years() {
        let jan = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        assert_eq!(
            shift_month(jan, -1),
            NaiveDate::from_ymd_opt(2025, 12, 1).unwrap()
        );
        let dec = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        assert_eq!(
            shift_month(dec, 1),
            NaiveDate::from_ymd_opt(2027, 1, 1).unwrap()
        );
    }
}
