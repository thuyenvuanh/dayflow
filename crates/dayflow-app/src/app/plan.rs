//! PRP `plan-mode` (PLAN-1..4): "Hôm nay" read-only next to the planned
//! day(s), drag today -> tomorrow copies, per-day totals and a daily reminder.
//!
//! Plan mode reuses the Main screen: it swaps `days` (and the sync range via
//! `after_navigation`), the focus chain and the chrome around the grid.

use chrono::{Days, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta, Utc};
use dayflow_core::layout::{LayoutItem, travel_conflicts};
use dayflow_core::plan::{self as core_plan, DaySummary};
use iced::Task;
use iced::widget::scrollable::AbsoluteOffset;

use super::{Dayflow, FocusStop, MainState, Message, SCROLL_ID, Screen};
use crate::display::DisplayEvent;
use crate::ui::grid::interaction::{Gesture, Preview};
use crate::ui::kit::focus::FocusChain;
use crate::ui::kit::metrics::grid as g;

/// What Plan mode remembers while it is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanState {
    /// Week/day anchor before Plan mode, restored on exit.
    pub saved_anchor: NaiveDate,
    /// Plan mode's "today" (04:00 cutoff, Q2), fixed while it is open.
    pub today: NaiveDate,
}

impl PlanState {
    pub fn tomorrow(&self) -> NaiveDate {
        self.today + Days::new(1)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanMsg {
    /// `P` or "Lên kế hoạch": enter (or leave when already in).
    Toggle,
    /// "Xong".
    Exit,
    /// `1` / `3`, "Ngày mai" / "3 ngày tới".
    Days(u8),
    /// `[` or the chevron: collapse / expand "Hôm nay".
    ToggleToday,
    /// "N cảnh báo di chuyển": scroll to the first conflict of that day.
    JumpWarning(NaiveDate),
    /// Reminder banner "Mở".
    ReminderOpen,
    ReminderDismiss,
}

/// Columns of Plan mode: today (unless collapsed), then `n` planned days.
pub fn plan_days(today: NaiveDate, collapsed: bool, n: usize) -> Vec<NaiveDate> {
    let first = u64::from(collapsed);
    (first..=n as u64).map(|i| today + Days::new(i)).collect()
}

/// PLAN-3 totals of `day` from the visible events, with the drag preview
/// applied (a move replaces its event, a copy adds one).
pub fn summary(events: &[DisplayEvent], gesture: &Gesture, day: NaiveDate) -> DaySummary {
    let mut items: Vec<LayoutItem<usize>> = events
        .iter()
        .enumerate()
        .map(|(i, e)| e.layout_item(i))
        .collect();
    let preview = match gesture.preview() {
        Some(Preview::Move {
            key,
            start,
            end,
            copy,
        }) => Some((key, start, end, copy)),
        Some(Preview::Resize { key, start, end }) => Some((key, start, end, false)),
        _ => None,
    };
    if let Some((key, start, end, copy)) = preview
        && let Some(i) = events.iter().position(|e| &e.key == key)
    {
        let mut moved = items[i].clone();
        moved.start = start;
        moved.end = end;
        if copy {
            moved.key = events.len();
            items.push(moved);
        } else {
            items[i] = moved;
        }
    }
    // Tasks are not busy time.
    items.retain(|it| events.get(it.key).is_none_or(|e| e.todo.is_none()));
    core_plan::day_summary(&items, day)
}

impl MainState {
    /// In Plan mode, events that start before tomorrow belong to "Hôm nay":
    /// no edit or delete, `Ctrl+D` copies them to tomorrow.
    pub fn plan_read_only(&self, key: &dayflow_core::OccKey) -> bool {
        let Some(p) = &self.plan else {
            return false;
        };
        let tomorrow = p.tomorrow().and_time(NaiveTime::MIN);
        self.events
            .iter()
            .find(|e| &e.key == key)
            .is_some_and(|e| e.start < tomorrow)
    }

    /// Ctrl+D / "Nhân bản sang mai": shift of the copy (one day for "Hôm nay").
    pub fn plan_copy_shift(&self, key: &dayflow_core::OccKey) -> TimeDelta {
        if self.plan_read_only(key) {
            TimeDelta::days(1)
        } else {
            TimeDelta::zero()
        }
    }
}

impl Dayflow {
    pub fn plan_collapsed(&self) -> bool {
        self.config.ui.plan_today_collapsed
    }

    fn local_now(&self) -> NaiveDateTime {
        Utc::now().with_timezone(&self.zone.tz).naive_local()
    }

    pub(super) fn update_plan(&mut self, msg: PlanMsg) -> Task<Message> {
        let in_plan = matches!(&self.screen, Screen::Main(m) if m.plan.is_some());
        match msg {
            PlanMsg::Toggle if in_plan => self.exit_plan(),
            PlanMsg::Toggle | PlanMsg::ReminderOpen => self.enter_plan(),
            PlanMsg::Exit => self.exit_plan(),
            PlanMsg::ReminderDismiss => {
                self.reminder = None;
                Task::none()
            }
            PlanMsg::Days(n) if in_plan => {
                let n = if n == 3 { 3 } else { 1 };
                if self.config.ui.plan_days() == usize::from(n) {
                    return Task::none();
                }
                self.config.ui.plan_days = n;
                Task::batch([self.after_navigation(), self.save_config()])
            }
            PlanMsg::ToggleToday if in_plan => {
                self.config.ui.plan_today_collapsed = !self.config.ui.plan_today_collapsed;
                let y = match &self.screen {
                    Screen::Main(m) => m.scroll_y,
                    Screen::Setup(_) => 0.0,
                };
                // The chrome changes shape: put the scroll back where it was.
                Task::batch([self.after_navigation(), self.save_config(), scroll_to(y)])
            }
            PlanMsg::JumpWarning(day) => {
                let Screen::Main(m) = &self.screen else {
                    return Task::none();
                };
                let items: Vec<_> = m
                    .events
                    .iter()
                    .enumerate()
                    .map(|(i, e)| e.layout_item(i))
                    .collect();
                let first = travel_conflicts(&items)
                    .into_iter()
                    .filter_map(|(k, _)| items.get(k))
                    .filter(|it| it.start.date() == day)
                    .map(|it| it.start - it.travel.unwrap_or_default())
                    .min();
                match first {
                    Some(at) => scroll_to(minute_top(at, day)),
                    None => Task::none(),
                }
            }
            PlanMsg::Days(_) | PlanMsg::ToggleToday => Task::none(),
        }
    }

    fn enter_plan(&mut self) -> Task<Message> {
        self.enter_plan_at(core_plan::plan_today(self.local_now()))
    }

    /// Enter Plan mode with `today` as "Hôm nay".
    pub(super) fn enter_plan_at(&mut self, today: NaiveDate) -> Task<Message> {
        self.reminder = None;
        let Screen::Main(m) = &mut self.screen else {
            return Task::none();
        };
        if m.modal_open() || m.plan.is_some() {
            return Task::none();
        }
        m.gesture.cancel();
        m.last_point = None;
        m.plan = Some(PlanState {
            saved_anchor: m.anchor,
            today,
        });
        m.anchor = today;
        m.focus = FocusChain::new(&FocusStop::PLAN.map(FocusStop::id));
        let nav = self.after_navigation();
        Task::batch([nav, self.scroll_to_plan()])
    }

    fn exit_plan(&mut self) -> Task<Message> {
        let mini_collapsed = self.config.ui.mini_month_collapsed;
        let Screen::Main(m) = &mut self.screen else {
            return Task::none();
        };
        let Some(p) = m.plan.take() else {
            return Task::none();
        };
        if m.modal_open() {
            m.plan = Some(p);
            return Task::none();
        }
        m.gesture.cancel();
        m.last_point = None;
        m.anchor = p.saved_anchor;
        m.focus = FocusChain::new(&FocusStop::main_ids(mini_collapsed));
        let nav = self.after_navigation();
        Task::batch([nav, self.scroll_to_default()])
    }

    /// One hour before tomorrow's first timed event, or 08:00 (PLAN-1).
    fn scroll_to_plan(&self) -> Task<Message> {
        let Screen::Main(m) = &self.screen else {
            return Task::none();
        };
        let Some(p) = &m.plan else {
            return Task::none();
        };
        let day = p.tomorrow();
        let first = m
            .events
            .iter()
            .filter(|e| !e.all_day && e.start.date() == day)
            .map(|e| e.start - e.data.travel_time.unwrap_or_default())
            .min();
        let y = match first {
            Some(at) => minute_top(at, day),
            None => 8.0 * g::HOUR_HEIGHT,
        };
        scroll_to(y)
    }

    /// Minute tick: show the reminder once a day after `[plan] reminder`,
    /// hide a stale one after midnight (Q7: it stays until clicked).
    pub(super) fn check_reminder(&mut self) {
        let now = self.local_now();
        if self.reminder.is_some_and(|d| d != now.date()) {
            self.reminder = None;
        }
        let Some(at) = self
            .config
            .plan
            .reminder
            .as_deref()
            .and_then(core_plan::parse_reminder)
        else {
            return;
        };
        let in_plan = matches!(&self.screen, Screen::Main(m) if m.plan.is_some());
        if !matches!(self.screen, Screen::Main(_)) {
            return;
        }
        if core_plan::reminder_due(at, now, self.reminder_day) {
            self.reminder_day = Some(now.date());
            // Already planning: count it as shown.
            if !in_plan {
                self.reminder = Some(now.date());
            }
        }
    }
}

/// Scroll offset that puts `at` one hour below the top (00:00 for earlier days).
fn minute_top(at: NaiveDateTime, day: NaiveDate) -> f32 {
    let midnight = day.and_time(NaiveTime::MIN);
    let minutes = (at - midnight).num_minutes().max(0) as f32;
    (minutes / 60.0 - 1.0).max(0.0) * g::HOUR_HEIGHT
}

fn scroll_to(y: f32) -> Task<Message> {
    iced::widget::operation::scroll_to(
        SCROLL_ID,
        AbsoluteOffset {
            x: None,
            y: Some(y),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).expect("date")
    }

    #[test]
    fn columns_of_plan_mode() {
        assert_eq!(plan_days(d(9), false, 1), vec![d(9), d(10)]);
        assert_eq!(plan_days(d(9), true, 1), vec![d(10)]);
        assert_eq!(plan_days(d(9), false, 3), vec![d(9), d(10), d(11), d(12)]);
        assert_eq!(plan_days(d(31), true, 3).len(), 3);
    }

    #[test]
    fn scroll_target_is_an_hour_early_and_never_negative() {
        let at = d(10).and_hms_opt(9, 30, 0).expect("time");
        assert!((minute_top(at, d(10)) - 8.5 * g::HOUR_HEIGHT).abs() < 0.01);
        let early = d(10).and_hms_opt(0, 15, 0).expect("time");
        assert_eq!(minute_top(early, d(10)), 0.0);
    }
}
