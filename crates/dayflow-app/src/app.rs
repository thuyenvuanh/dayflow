//! Application state and the Elm-style update loop.

use chrono::{Datelike, Local, NaiveDate};
use dayflow_core::AppConfig;
use iced::keyboard::{self, Key, key::Named};
use iced::widget::{column, container, row};
use iced::{Element, Fill, Subscription, Task, Theme};

use crate::ui;
use crate::ui::kit::focus::FocusChain;
use crate::ui::kit::{self, Mode};

/// Tab stops of the skeleton screen, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusStop {
    Prev,
    Today,
    Next,
}

impl FocusStop {
    const ALL: [FocusStop; 3] = [FocusStop::Prev, FocusStop::Today, FocusStop::Next];

    fn id(self) -> &'static str {
        match self {
            FocusStop::Prev => "prev",
            FocusStop::Today => "today",
            FocusStop::Next => "next",
        }
    }

    fn message(self) -> Message {
        match self {
            FocusStop::Prev => Message::PrevMonth,
            FocusStop::Today => Message::Today,
            FocusStop::Next => Message::NextMonth,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    PrevMonth,
    NextMonth,
    Today,
    /// Tab (`false`) or Shift+Tab (`true`).
    Tab(bool),
    /// Enter or Space: activate the focused control.
    Activate,
    Escape,
}

pub struct Dayflow {
    config: AppConfig,
    today: NaiveDate,
    /// First day of the month shown in the grid.
    visible_month: NaiveDate,
    mode: Mode,
    focus: FocusChain,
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
            mode: Mode::Light,
            focus: FocusChain::new(&FocusStop::ALL.map(FocusStop::id)),
        };
        (state, Task::none())
    }

    pub fn title(&self) -> String {
        "Dayflow".into()
    }

    pub fn theme(&self) -> Theme {
        kit::theme(self.mode)
    }

    pub fn subscription(&self) -> Subscription<Message> {
        keyboard::listen().filter_map(|event| match event {
            keyboard::Event::KeyPressed { key, modifiers, .. } => match key.as_ref() {
                Key::Named(Named::Tab) => Some(Message::Tab(modifiers.shift())),
                Key::Named(Named::Enter | Named::Space) => Some(Message::Activate),
                Key::Named(Named::Escape) => Some(Message::Escape),
                _ => None,
            },
            _ => None,
        })
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::PrevMonth => {
                self.focus.set(FocusStop::Prev.id());
                self.visible_month = shift_month(self.visible_month, -1);
            }
            Message::NextMonth => {
                self.focus.set(FocusStop::Next.id());
                self.visible_month = shift_month(self.visible_month, 1);
            }
            Message::Today => {
                self.focus.set(FocusStop::Today.id());
                self.today = Local::now().date_naive();
                self.visible_month = first_of_month(self.today);
            }
            Message::Tab(back) => {
                if back {
                    self.focus.prev();
                } else {
                    self.focus.next();
                }
            }
            Message::Activate => {
                // Only when the ring is visible: after a click, Enter/Space must not
                // re-trigger the clicked control.
                let focused = FocusStop::ALL.into_iter().find(|s| self.focus.ring(s.id()));
                if let Some(stop) = focused {
                    // Same message as a click (which hides the ring); restore the ring
                    // because this came from the keyboard.
                    let task = self.update(stop.message());
                    self.focus.refocus_visible(stop.id());
                    return task;
                }
            }
            Message::Escape => self.focus.clear(),
        }
        Task::none()
    }

    pub fn view(&self) -> Element<'_, Message> {
        let sidebar = ui::sidebar(self.config.server.as_ref());
        let ring = FocusStop::ALL.into_iter().find(|s| self.focus.ring(s.id()));
        let main = column![
            ui::header(self.visible_month, ring),
            ui::month_grid(self.visible_month, self.today),
        ]
        .spacing(kit::metrics::SPACE_4)
        .padding(kit::metrics::SPACE_6);

        container(row![sidebar, main].height(Fill))
            .style(kit::surface::page)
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
