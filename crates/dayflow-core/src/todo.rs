//! TODO-2: tasks (`VTODO`) as the calendar shows them.
//!
//! A task is a separate resource type (ADR D15): it has no duration and no
//! recurrence handling, so none of the event machinery applies to it.

use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta, Utc};
use chrono_tz::Tz;
use url::Url;

use crate::{Alarm, EventTime};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TodoStatus {
    NeedsAction,
    InProcess,
    Completed,
    Cancelled,
}

/// The one `VTODO` of a resource.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TodoData {
    /// Empty when missing.
    pub summary: String,
    /// TEXT-unescaped.
    pub description: Option<String>,
    pub due: Option<EventTime>,
    pub start: Option<EventTime>,
    pub status: TodoStatus,
    /// `COMPLETED` (always UTC on the wire).
    pub completed: Option<DateTime<Utc>>,
    pub percent: Option<u8>,
    pub alarms: Vec<Alarm>,
    /// Visible `VALARM`s that could not be read (the reminder is then locked).
    pub broken_alarms: u32,
    /// Raw `RRULE`: tasks that repeat are shown but never written (owner does not use them).
    pub rrule: Option<String>,
    pub sequence: u32,
}

/// One CalDAV resource holding a `VTODO`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TodoResource {
    pub calendar: Url,
    pub href: Url,
    pub etag: Option<String>,
    pub uid: String,
    pub data: TodoData,
    /// Original body; the writer re-parses it to patch.
    pub raw: String,
    pub warnings: Vec<String>,
}

impl TodoData {
    /// The time the task is shown at: `DUE`, else `DTSTART`. `None` = undated.
    pub fn when(&self) -> Option<&EventTime> {
        self.due.as_ref().or(self.start.as_ref())
    }

    pub fn is_done(&self) -> bool {
        self.status == TodoStatus::Completed
    }

    pub fn is_cancelled(&self) -> bool {
        self.status == TodoStatus::Cancelled
    }

    /// Repeats: read-only here (Q5).
    pub fn is_recurring(&self) -> bool {
        self.rrule.is_some()
    }

    /// Local wall-clock of [`Self::when`], and whether it is a whole day.
    pub fn local_when(&self, tz: &Tz) -> Option<(NaiveDateTime, bool)> {
        match self.when()? {
            EventTime::Date(d) => Some((d.and_time(NaiveTime::MIN), true)),
            other => other
                .to_utc(tz)
                .map(|u| (u.with_timezone(tz).naive_local(), false)),
        }
    }

    /// Not done and the due time has passed (all-day: the whole day has).
    pub fn is_overdue(&self, now: NaiveDateTime, tz: &Tz) -> bool {
        if self.is_done() || self.is_cancelled() {
            return false;
        }
        match self.local_when(tz) {
            Some((t, true)) => now >= t + TimeDelta::days(1),
            Some((t, false)) => now > t,
            None => false,
        }
    }
}

/// A due time for a new or moved task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TodoDue {
    Date(NaiveDate),
    At(DateTime<Utc>),
}

/// What the form or a drag changes. `None` = leave as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TodoChange {
    pub summary: Option<String>,
    pub description: Option<Option<String>>,
    pub due: Option<TodoDue>,
    /// Tick (`true`) or untick (`false`).
    pub done: Option<bool>,
    /// Time before the due time; `Some(None)` removes the reminder.
    pub reminder: Option<Option<TimeDelta>>,
}

impl TodoChange {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }

    /// Only the tick changes.
    pub fn is_tick_only(&self) -> bool {
        self.done.is_some()
            && self.summary.is_none()
            && self.description.is_none()
            && self.due.is_none()
            && self.reminder.is_none()
    }
}

/// Fields of a brand-new task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTodo {
    pub summary: String,
    pub description: Option<String>,
    pub due: TodoDue,
    /// Time before the due time (timed tasks only).
    pub reminder: Option<TimeDelta>,
}

/// Whether the task's reminder can be edited without losing information:
/// at most one visible alarm, of a kind the form can write.
pub fn reminder_editable(data: &TodoData) -> bool {
    let visible: Vec<&Alarm> = data.alarms.iter().filter(|a| a.is_user_visible()).collect();
    data.broken_alarms == 0
        && visible.len() <= 1
        && visible.iter().all(|a| crate::change::is_supported_alarm(a))
}

/// The reminder a form shows: time before the due time.
pub fn reminder_before(data: &TodoData) -> Option<TimeDelta> {
    use crate::AlarmTrigger;
    data.alarms
        .iter()
        .filter(|a| a.is_user_visible())
        .find_map(|a| match &a.trigger {
            AlarmTrigger::Relative {
                offset,
                from_end: false,
            } if *offset <= TimeDelta::zero() => Some(-*offset),
            _ => None,
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use chrono_tz::Asia::Ho_Chi_Minh;

    fn data(due: Option<EventTime>, status: TodoStatus) -> TodoData {
        TodoData {
            summary: "x".into(),
            description: None,
            due,
            start: None,
            status,
            completed: None,
            percent: None,
            alarms: Vec::new(),
            broken_alarms: 0,
            rrule: None,
            sequence: 0,
        }
    }

    fn ndt(d: u32, h: u32, m: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, d)
            .and_then(|x| x.and_hms_opt(h, m, 0))
            .expect("test datetime")
    }

    #[test]
    fn local_when_converts_to_the_display_zone() {
        let due = EventTime::Utc(Utc.with_ymd_and_hms(2026, 12, 9, 15, 30, 0).unwrap());
        let d = data(Some(due), TodoStatus::NeedsAction);
        assert_eq!(d.local_when(&Ho_Chi_Minh), Some((ndt(9, 22, 30), false)));
    }

    #[test]
    fn start_is_used_when_there_is_no_due() {
        let mut d = data(None, TodoStatus::NeedsAction);
        assert!(d.local_when(&Ho_Chi_Minh).is_none());
        d.start = Some(EventTime::Date(
            NaiveDate::from_ymd_opt(2026, 12, 9).expect("date"),
        ));
        assert_eq!(d.local_when(&Ho_Chi_Minh), Some((ndt(9, 0, 0), true)));
    }

    #[test]
    fn overdue_rules() {
        let timed = data(
            Some(EventTime::Floating(ndt(9, 10, 0))),
            TodoStatus::NeedsAction,
        );
        assert!(timed.is_overdue(ndt(9, 10, 1), &Ho_Chi_Minh));
        assert!(!timed.is_overdue(ndt(9, 9, 59), &Ho_Chi_Minh));
        let day = data(
            Some(EventTime::Date(ndt(9, 0, 0).date())),
            TodoStatus::NeedsAction,
        );
        assert!(!day.is_overdue(ndt(9, 23, 59), &Ho_Chi_Minh), "whole day");
        assert!(day.is_overdue(ndt(10, 0, 0), &Ho_Chi_Minh));
        let done = data(
            Some(EventTime::Floating(ndt(9, 10, 0))),
            TodoStatus::Completed,
        );
        assert!(!done.is_overdue(ndt(12, 0, 0), &Ho_Chi_Minh));
        assert!(!data(None, TodoStatus::NeedsAction).is_overdue(ndt(12, 0, 0), &Ho_Chi_Minh));
    }

    #[test]
    fn tick_only_detects_a_lone_done() {
        let c = TodoChange {
            done: Some(true),
            ..Default::default()
        };
        assert!(c.is_tick_only() && !c.is_empty());
        let c = TodoChange {
            done: Some(true),
            summary: Some("a".into()),
            ..Default::default()
        };
        assert!(!c.is_tick_only());
    }
}
