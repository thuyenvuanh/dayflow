//! M4 (`planning-interactions`): pointer gestures on the grid, `Ctrl+D`,
//! Tab through events and auto-scroll while dragging. The gesture itself is
//! the pure state machine in `ui::grid::interaction`; this file turns its
//! outcome into writes (always `Origin::Quick`, optimistic) or a form.

use chrono::TimeDelta;
use dayflow_caldav::SaveOp;
use dayflow_core::change::{EventChange, FormWhen, Target, Timing};
use iced::Task;
use iced::keyboard::Modifiers;
use iced::widget::scrollable::AbsoluteOffset;

use super::edit::delay;
use super::{Dayflow, FocusStop, MainState, Message, SCROLL_ID, Screen, write_blocker};
use crate::ui::grid::GridMsg;
use crate::ui::grid::interaction::{Drop, Gesture, Outcome, PressTarget};
use crate::ui::kit::banner::Severity;
use crate::ui::kit::metrics::grid as g;
use crate::write_driver::Origin;

/// safe-write Q5: without the PC's time zone, times are not changed.
pub const NO_ZONE: &str = "Không xác định được múi giờ của máy";

/// Alt (or Ctrl, PRP Q7) held: a drag copies.
pub fn copy_held(m: Modifiers) -> bool {
    m.alt() || m.control()
}

impl MainState {
    /// -1 / +1 while a drag sits within `AUTOSCROLL_EDGE` of the top / bottom
    /// of the visible body and there is room to scroll; 0 otherwise.
    pub fn autoscroll_dir(&self) -> i8 {
        let Some(p) = self.last_point else {
            return 0;
        };
        if !self.gesture.is_dragging() || self.viewport_h <= 0.0 {
            return 0;
        }
        let max = (g::HOUR_HEIGHT * 24.0 - self.viewport_h).max(0.0);
        let y = p.y - self.scroll_y;
        if y < g::AUTOSCROLL_EDGE && self.scroll_y > 0.0 {
            -1
        } else if y > self.viewport_h - g::AUTOSCROLL_EDGE && self.scroll_y < max {
            1
        } else {
            0
        }
    }
}

impl Dayflow {
    fn drag_blocker(&self, m: &MainState, key: &dayflow_core::OccKey) -> Option<&'static str> {
        if self.zone.fallback {
            return Some(NO_ZONE);
        }
        m.edit_blocker(key)
    }

    pub(super) fn on_grid(&mut self, msg: GridMsg) -> Task<Message> {
        let lock = match (&self.screen, &msg) {
            (Screen::Main(m), GridMsg::Press { target, .. }) => match target {
                PressTarget::Chip(ev) | PressTarget::BottomEdge(ev) => {
                    self.drag_blocker(m, &ev.key)
                }
                PressTarget::Empty if self.zone.fallback => Some(NO_ZONE),
                PressTarget::Empty => write_blocker(m),
            },
            _ => None,
        };
        let Screen::Main(m) = &mut self.screen else {
            return Task::none();
        };
        let copy = copy_held(m.modifiers);
        match msg {
            GridMsg::Select(Some((i, rect))) => {
                if let Some(e) = m.events.get(i) {
                    m.selected = Some(e.key.clone());
                    m.popover = Some(rect);
                }
            }
            GridMsg::Select(None) => {
                m.selected = None;
                m.popover = None;
            }
            GridMsg::TodoTick(i) => {
                let href = m.events.get(i).map(|e| e.key.href.clone());
                return match href {
                    Some(h) => self.update_todo(super::todo::TodoMsg::Tick(h)),
                    None => Task::none(),
                };
            }
            GridMsg::ExpandAllDay => m.expanded = true,
            GridMsg::CollapseAllDay => m.expanded = false,
            GridMsg::Press {
                target,
                at,
                anchor,
                double,
            } => {
                if m.gesture.is_idle() {
                    m.gesture = Gesture::press(target, at, anchor, lock, double);
                    m.last_point = Some(at);
                    m.focus.set(FocusStop::Grid.id());
                }
            }
            GridMsg::Drag(p) => {
                let was = m.gesture.is_dragging();
                m.gesture.drag(p, copy);
                m.last_point = Some(p);
                if !was && m.gesture.is_dragging() {
                    m.popover = None;
                }
            }
            GridMsg::Release(p) => {
                let out = m.gesture.release(p, copy);
                m.last_point = None;
                return self.on_outcome(out);
            }
        }
        Task::none()
    }

    fn on_outcome(&mut self, out: Outcome) -> Task<Message> {
        let Screen::Main(m) = &mut self.screen else {
            return Task::none();
        };
        match out {
            Outcome::None => Task::none(),
            Outcome::Click {
                target: PressTarget::Chip(ev) | PressTarget::BottomEdge(ev),
                anchor,
            } => {
                m.selected = Some(ev.key);
                m.popover = anchor;
                Task::none()
            }
            Outcome::Click { .. } => {
                m.selected = None;
                m.popover = None;
                Task::none()
            }
            Outcome::QuickCreate { start, end } | Outcome::Create { start, end } => {
                self.open_create_at(Some((start, end)))
            }
            Outcome::Commit(d) => self.commit_drop(d),
        }
    }

    fn notice(&mut self, severity: Severity, text: &str) -> Task<Message> {
        let Screen::Main(m) = &mut self.screen else {
            return Task::none();
        };
        let id = m.notices.push(severity, text, None);
        delay(id)
    }

    /// INT-2/3/5: a move or resize becomes `Edit` (one occurrence of a series:
    /// `Target::Occurrence`, REC-2); a copy becomes `Duplicate`.
    fn commit_drop(&mut self, d: Drop) -> Task<Message> {
        let tz = self.zone.tz;
        let Screen::Main(m) = &mut self.screen else {
            return Task::none();
        };
        if m.is_todo(&d.key) {
            // A task has no length and no copy: any drop (a Plan-mode drag out of
            // "Hôm nay" included) moves its due time.
            let (href, start) = (d.key.href.clone(), d.start);
            return self.move_todo(&href, start, false);
        }
        let Some(current) = m.resource(&d.key.href).cloned() else {
            return Task::none();
        };
        let when = FormWhen::Timed {
            start: d.start,
            end: d.end,
        };
        let Some(timing) = when.to_timing(&tz) else {
            return self.notice(
                Severity::Warning,
                "Giờ này không tồn tại do đổi giờ mùa hè.",
            );
        };
        let target = Target::from(&d.key);
        let one_of_series = d.key.recurrence_id.is_some();
        let op = if d.copy {
            SaveOp::Duplicate {
                calendar: current.calendar.clone(),
                from: target,
                timing,
            }
        } else {
            m.selected = Some(d.key.clone());
            m.popover = None;
            SaveOp::Edit {
                target,
                change: EventChange {
                    timing: Some(timing),
                    ..EventChange::default()
                },
            }
        };
        let write = self.start_write(op, Some(current), Origin::Quick, None);
        if one_of_series && !d.copy {
            let info = self.notice(Severity::Info, "Đã dời lần này. Các lần khác giữ nguyên.");
            return Task::batch([write, info]);
        }
        write
    }

    /// INT-4: a copy of the selected event at the same time, same calendar;
    /// the copy is selected (see `start_write`).
    pub(super) fn duplicate_selected(&mut self) -> Task<Message> {
        let tz = self.zone.tz;
        let blocked = match &self.screen {
            Screen::Main(m) => match &m.selected {
                Some(k) => m.modal_open() || self.drag_blocker(m, k).is_some(),
                None => true,
            },
            Screen::Setup(_) => true,
        };
        if blocked {
            return Task::none();
        }
        let Screen::Main(m) = &mut self.screen else {
            return Task::none();
        };
        let Some(key) = m.selected.clone() else {
            return Task::none();
        };
        let Some(ev) = m.events.iter().find(|e| e.key == key) else {
            return Task::none();
        };
        // Plan mode: a copy of a "Hôm nay" event goes to tomorrow.
        let shift = m.plan_copy_shift(&key);
        let (start, end) = (ev.start + shift, ev.end + shift);
        let timing = if ev.all_day {
            Some(Timing::AllDay {
                first: start.date(),
                last: (end - TimeDelta::days(1)).date().max(start.date()),
            })
        } else {
            FormWhen::Timed { start, end }.to_timing(&tz)
        };
        let (Some(timing), Some(current)) = (timing, m.resource(&key.href).cloned()) else {
            return Task::none();
        };
        m.popover = None;
        let op = SaveOp::Duplicate {
            calendar: current.calendar.clone(),
            from: Target::from(&key),
            timing,
        };
        self.start_write(op, Some(current), Origin::Quick, None)
    }

    /// One animation frame of auto-scroll: scroll the body and keep the
    /// preview under the pointer (the content moved, the pointer did not).
    pub(super) fn auto_scroll(&mut self) -> Task<Message> {
        let Screen::Main(m) = &mut self.screen else {
            return Task::none();
        };
        let dir = m.autoscroll_dir();
        let Some(mut p) = m.last_point.filter(|_| dir != 0) else {
            return Task::none();
        };
        let max = (g::HOUR_HEIGHT * 24.0 - m.viewport_h).max(0.0);
        let to = (m.scroll_y + f32::from(dir) * g::AUTOSCROLL_STEP).clamp(0.0, max);
        let dy = to - m.scroll_y;
        if dy.abs() < f32::EPSILON {
            return Task::none();
        }
        m.scroll_y = to;
        p.y += dy;
        p.minute = (p.y / g::HOUR_HEIGHT * 60.0).clamp(0.0, 1440.0);
        m.last_point = Some(p);
        m.gesture.drag(p, copy_held(m.modifiers));
        iced::widget::operation::scroll_by(SCROLL_ID, AbsoluteOffset { x: 0.0, y: dy })
    }

    /// Tab / Shift+Tab while the grid has focus walk its events by start time;
    /// past the last (first) one focus leaves the grid (no keyboard trap).
    /// `true` = handled here.
    pub(super) fn grid_tab(&mut self, back: bool) -> bool {
        let Screen::Main(m) = &mut self.screen else {
            return false;
        };
        let grid = FocusStop::Grid.id();
        let on_grid = m.focus.current() == Some(grid);
        let n = m.events.len();
        if on_grid {
            let at = m
                .selected
                .as_ref()
                .and_then(|k| m.events.iter().position(|e| &e.key == k));
            let next = match (at, back) {
                (Some(i), false) if i + 1 < n => Some(i + 1),
                (Some(i), true) if i > 0 => Some(i - 1),
                _ => None,
            };
            m.popover = None;
            if let Some(i) = next {
                m.selected = Some(m.events[i].key.clone());
                m.focus.refocus_visible(grid);
                return true;
            }
            m.selected = None;
            return false;
        }
        // Entering the grid from the stop before / after it.
        let (first, before) = if m.plan.is_some() {
            (FocusStop::PlanToday, FocusStop::PlanDone)
        } else {
            (FocusStop::MiniPrev, FocusStop::Refresh)
        };
        let entering = if back {
            m.focus.current().is_none() || m.focus.current() == Some(first.id())
        } else {
            m.focus.current() == Some(before.id())
        };
        if entering && n > 0 {
            let i = if back { n - 1 } else { 0 };
            m.selected = Some(m.events[i].key.clone());
            m.popover = None;
            m.focus.refocus_visible(grid);
            return true;
        }
        false
    }
}
