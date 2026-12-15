//! UI-12 (`mini-month`): the sidebar's small month. It only navigates: a click
//! sets the anchor (through `after_navigation`, the path Prev/Next already
//! use), so it never fetches anything of its own.
//!
//! `MiniState` keeps the month on show and the keyboard cursor. The month
//! follows the anchor whenever it changes; the arrows only browse months until
//! then (PRP Q5).

use chrono::{Datelike, Days, NaiveDate};
use dayflow_core::view::shift_day_by_month;
use iced::Task;

use super::{Dayflow, FocusStop, MainState, Message, Screen};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MiniState {
    /// First day of the month on show.
    pub month: NaiveDate,
    /// Day with the keyboard cursor.
    pub cursor: NaiveDate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MiniMsg {
    /// Click on a day, or Enter on the cursor.
    Pick(NaiveDate),
    /// Enter / Space on the grid: pick the cursor.
    Activate,
    /// `‹` `›`, PageUp / PageDown.
    Month(bool),
    /// Arrow keys on the grid (dx, dy in days / weeks).
    Arrow(i64, i64),
    /// Collapse / expand.
    Toggle,
}

pub fn first_of_month(d: NaiveDate) -> NaiveDate {
    d.with_day(1).unwrap_or(d)
}

fn same_month(a: NaiveDate, b: NaiveDate) -> bool {
    a.year() == b.year() && a.month() == b.month()
}

/// Where the cursor starts in `month`: the viewed day if it is in the month,
/// else today, else the 1st.
pub fn default_cursor(month: NaiveDate, anchor: NaiveDate, today: NaiveDate) -> NaiveDate {
    if same_month(month, anchor) {
        anchor
    } else if same_month(month, today) {
        today
    } else {
        first_of_month(month)
    }
}

impl MiniState {
    pub fn new(anchor: NaiveDate, today: NaiveDate) -> Self {
        let mut s = Self {
            month: first_of_month(anchor),
            cursor: anchor,
        };
        s.sync(anchor, today);
        s
    }

    /// The anchor changed: show its month, cursor on it.
    pub fn sync(&mut self, anchor: NaiveDate, today: NaiveDate) {
        self.month = first_of_month(anchor);
        self.cursor = default_cursor(self.month, anchor, today);
    }

    /// `‹` / `›` / Page keys: same day of the next month, clamped (31 -> 30).
    pub fn step_month(&mut self, forward: bool) {
        self.cursor = shift_day_by_month(self.cursor, forward);
        self.month = first_of_month(self.cursor);
    }

    /// Arrow keys: a day left/right, a week up/down; leaving the month shows the next.
    pub fn move_cursor(&mut self, dx: i64, dy: i64) {
        let days = dx + 7 * dy;
        let moved = if days >= 0 {
            self.cursor.checked_add_days(Days::new(days as u64))
        } else {
            self.cursor.checked_sub_days(Days::new(days.unsigned_abs()))
        };
        if let Some(d) = moved {
            self.cursor = d;
            self.month = first_of_month(d);
        }
    }
}

impl MainState {
    /// The mini month answers clicks and keys (not in Plan mode or behind a dialog).
    pub fn mini_active(&self) -> bool {
        self.plan.is_none() && !self.modal_open() && self.settings.is_none()
    }
}

impl Dayflow {
    pub(super) fn update_mini(&mut self, msg: MiniMsg) -> Task<Message> {
        let collapsed = self.config.ui.mini_month_collapsed;
        let Screen::Main(m) = &mut self.screen else {
            return Task::none();
        };
        if !m.mini_active() {
            return Task::none();
        }
        match msg {
            MiniMsg::Activate => {
                let d = m.mini.cursor;
                return self.update_mini(MiniMsg::Pick(d));
            }
            MiniMsg::Pick(d) => {
                m.focus.set(FocusStop::MiniGrid.id());
                m.anchor = d;
                return self.after_navigation();
            }
            MiniMsg::Month(forward) => {
                m.mini.step_month(forward);
                m.focus.set(if forward {
                    FocusStop::MiniNext.id()
                } else {
                    FocusStop::MiniPrev.id()
                });
            }
            MiniMsg::Arrow(dx, dy) => m.mini.move_cursor(dx, dy),
            MiniMsg::Toggle => {
                self.config.ui.mini_month_collapsed = !collapsed;
                if let Screen::Main(m) = &mut self.screen {
                    m.focus.set_items(&FocusStop::main_ids(!collapsed));
                    m.focus.set(FocusStop::MiniToggle.id());
                }
                return self.save_config();
            }
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).expect("date")
    }

    #[test]
    fn cursor_starts_on_the_viewed_day_then_today_then_the_first() {
        let month = d(2026, 12, 1);
        assert_eq!(
            default_cursor(month, d(2026, 12, 10), d(2026, 12, 15)),
            d(2026, 12, 10)
        );
        assert_eq!(
            default_cursor(month, d(2027, 1, 3), d(2026, 12, 15)),
            d(2026, 12, 15)
        );
        assert_eq!(
            default_cursor(month, d(2027, 1, 3), d(2027, 1, 3)),
            d(2026, 12, 1)
        );
    }

    #[test]
    fn page_keys_keep_the_day_and_clamp() {
        let mut s = MiniState::new(d(2026, 1, 31), d(2026, 1, 31));
        s.step_month(true);
        assert_eq!((s.month, s.cursor), (d(2026, 2, 1), d(2026, 2, 28)));
        s.step_month(false);
        assert_eq!((s.month, s.cursor), (d(2026, 1, 1), d(2026, 1, 28)));
    }

    #[test]
    fn arrows_move_by_day_and_week_and_change_month_at_the_edge() {
        let mut s = MiniState::new(d(2026, 12, 31), d(2026, 12, 31));
        s.move_cursor(1, 0);
        assert_eq!((s.month, s.cursor), (d(2027, 1, 1), d(2027, 1, 1)));
        s.move_cursor(0, -1);
        assert_eq!((s.month, s.cursor), (d(2026, 12, 1), d(2026, 12, 25)));
    }
}
