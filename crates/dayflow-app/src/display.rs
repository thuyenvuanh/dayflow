//! Occurrences of the cached resources, ready to lay out and draw.

use chrono::{NaiveDateTime, NaiveTime, TimeDelta};
use chrono_tz::Tz;
use dayflow_core::layout::LayoutItem;
use dayflow_core::recur::expand;
use dayflow_core::{EndSource, EventData, EventResource, EventTime, OccKey, TodoResource};
use url::Url;

/// One occurrence in the PC's time zone.
#[derive(Debug, Clone)]
pub struct DisplayEvent {
    pub key: OccKey,
    pub calendar: Url,
    pub data: EventData,
    pub recurring: bool,
    pub all_day: bool,
    /// Local wall-clock. All-day: midnight of the first day / of the day after the last.
    pub start: NaiveDateTime,
    pub end: NaiveDateTime,
    /// `Some`: this is a task (VTODO) drawn like a one-line row (TODO-3).
    pub todo: Option<TodoInfo>,
}

/// What the grid needs to draw a task row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TodoInfo {
    pub done: bool,
    pub overdue: bool,
    /// Repeats: shown, never written (Q5).
    pub locked: bool,
}

/// A task occupies this much of the column from its due time (RemSpec).
pub const TODO_SLOT_MINUTES: i64 = 30;

impl DisplayEvent {
    pub fn layout_item(&self, index: usize) -> LayoutItem<usize> {
        LayoutItem {
            key: index,
            start: self.start,
            end: self.end,
            all_day: self.all_day,
            travel: self.data.travel_time.filter(|_| !self.all_day),
        }
    }
}

fn local(t: &EventTime, tz: &Tz) -> Option<NaiveDateTime> {
    match t {
        EventTime::Date(d) => Some(d.and_time(NaiveTime::MIN)),
        other => other.to_utc(tz).map(|u| u.with_timezone(tz).naive_local()),
    }
}

/// Expands every visible resource inside `range`; sorted by start.
pub fn build<'a>(
    resources: impl Iterator<Item = &'a EventResource>,
    hidden: &[Url],
    range: (chrono::DateTime<chrono::Utc>, chrono::DateTime<chrono::Utc>),
    tz: &Tz,
) -> Vec<DisplayEvent> {
    let mut out = Vec::new();
    for res in resources.filter(|r| !hidden.contains(&r.calendar)) {
        let exp = expand(res, range, tz);
        for w in &exp.warnings {
            tracing::debug!("{}: {w}", res.uid);
        }
        let recurring = res.is_recurring();
        for occ in exp.occurrences {
            let Some(data) = res.data_of(&occ) else {
                continue;
            };
            let (Some(start), Some(end)) = (local(&occ.start, tz), local(&occ.end, tz)) else {
                continue;
            };
            let all_day = occ.start.is_all_day();
            // An all-day event is at least one day long.
            let end = if all_day && end <= start {
                start + TimeDelta::days(1)
            } else {
                end
            };
            out.push(DisplayEvent {
                key: occ.key(),
                calendar: res.calendar.clone(),
                data: data.clone(),
                recurring: recurring || occ.is_override,
                all_day,
                start,
                end,
                todo: None,
            });
        }
    }
    out.sort_by(|a, b| (a.start, &a.data.summary).cmp(&(b.start, &b.data.summary)));
    out
}

/// Tasks inside `range`, as rows. Undated, cancelled and hidden-calendar
/// tasks are dropped; done ones too unless `show_done` or `keep` lists them.
pub fn build_todos<'a>(
    todos: impl Iterator<Item = &'a TodoResource>,
    hidden: &[Url],
    show_done: bool,
    keep: &dyn Fn(&Url) -> bool,
    range: (chrono::DateTime<chrono::Utc>, chrono::DateTime<chrono::Utc>),
    tz: &Tz,
    now: NaiveDateTime,
) -> Vec<DisplayEvent> {
    use chrono::TimeZone;
    let mut out = Vec::new();
    for t in todos {
        let d = &t.data;
        if hidden.contains(&t.calendar) || d.is_cancelled() {
            continue;
        }
        if d.is_done() && !show_done && !keep(&t.href) {
            continue;
        }
        let Some((start, all_day)) = d.local_when(tz) else {
            continue;
        };
        let Some(utc) = tz.from_local_datetime(&start).earliest() else {
            continue;
        };
        let utc = utc.with_timezone(&chrono::Utc);
        if utc < range.0 || utc >= range.1 {
            continue;
        }
        let end = if all_day {
            start + TimeDelta::days(1)
        } else {
            start + TimeDelta::minutes(TODO_SLOT_MINUTES)
        };
        let moment = if all_day {
            EventTime::Date(start.date())
        } else {
            EventTime::Floating(start)
        };
        out.push(DisplayEvent {
            key: OccKey {
                href: t.href.clone(),
                recurrence_id: None,
            },
            calendar: t.calendar.clone(),
            data: EventData {
                recurrence_id: None,
                range_this_and_future: false,
                summary: d.summary.clone(),
                description: d.description.clone(),
                location: None,
                start: moment.clone(),
                end: moment,
                end_source: EndSource::Implicit,
                travel_time: None,
                alarms: Vec::new(),
                broken_alarms: 0,
                rrule: None,
                rdates: Vec::new(),
                exdates: Vec::new(),
                sequence: d.sequence,
                cancelled: false,
            },
            recurring: false,
            all_day,
            start,
            end,
            todo: Some(TodoInfo {
                done: d.is_done(),
                overdue: d.is_overdue(now, tz),
                locked: d.is_recurring(),
            }),
        });
    }
    out
}

/// Events first at the same start, then tasks; stable by title.
pub fn sort(list: &mut [DisplayEvent]) {
    list.sort_by(|a, b| {
        (a.start, a.todo.is_some(), &a.data.summary).cmp(&(
            b.start,
            b.todo.is_some(),
            &b.data.summary,
        ))
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};
    use chrono_tz::Asia::Ho_Chi_Minh;

    const SIMPLE: &str = include_str!("../../dayflow-ical/tests/fixtures/apple-simple.ics");
    const RECURRING: &str = include_str!("../../dayflow-ical/tests/fixtures/apple-recurring.ics");
    const ALL_DAY: &str = include_str!("../../dayflow-ical/tests/fixtures/all-day.ics");

    fn res(raw: &str, cal: &str) -> EventResource {
        let c = Url::parse(&format!("https://example.invalid/{cal}/")).unwrap();
        dayflow_ical::parse_resource(raw, c.clone(), c.join("e.ics").unwrap(), None)
            .unwrap()
            .unwrap()
    }

    fn range() -> (chrono::DateTime<Utc>, chrono::DateTime<Utc>) {
        (
            Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap(),
            Utc.with_ymd_and_hms(2027, 1, 1, 0, 0, 0).unwrap(),
        )
    }

    #[test]
    fn hidden_calendars_are_dropped() {
        let a = res(SIMPLE, "a");
        let b = res(ALL_DAY, "b");
        let all = build([&a, &b].into_iter(), &[], range(), &Ho_Chi_Minh);
        assert_eq!(all.len(), 2);
        let hidden = build(
            [&a, &b].into_iter(),
            std::slice::from_ref(&b.calendar),
            range(),
            &Ho_Chi_Minh,
        );
        assert_eq!(hidden.len(), 1);
        assert_eq!(hidden[0].calendar, a.calendar);
    }

    #[test]
    fn all_day_events_flagged_and_midnight_aligned() {
        let b = res(ALL_DAY, "b");
        let ev = build([&b].into_iter(), &[], range(), &Ho_Chi_Minh);
        assert!(
            ev.iter()
                .all(|e| e.all_day && e.start.time() == NaiveTime::MIN && e.end > e.start)
        );
    }

    #[test]
    fn recurring_override_keeps_its_own_data_and_travel() {
        let r = res(RECURRING, "w");
        let from = Utc.with_ymd_and_hms(2026, 9, 14, 0, 0, 0).unwrap();
        let to = Utc.with_ymd_and_hms(2026, 9, 21, 0, 0, 0).unwrap();
        let ev = build([&r].into_iter(), &[], (from, to), &Ho_Chi_Minh);
        let moved = ev
            .iter()
            .find(|e| e.data.summary.contains("moved"))
            .expect("override");
        assert_eq!(moved.data.travel_time, Some(TimeDelta::hours(1)));
        assert!(moved.recurring);
        assert_eq!(
            moved.start.time(),
            NaiveTime::from_hms_opt(10, 0, 0).unwrap()
        );
    }

    const TODO: &str = include_str!("../../dayflow-ical/tests/fixtures/todo-timed.ics");
    const TODO_DONE: &str = include_str!("../../dayflow-ical/tests/fixtures/todo-done.ics");
    const TODO_ALL_DAY: &str = include_str!("../../dayflow-ical/tests/fixtures/todo-allday.ics");
    const TODO_UNDATED: &str = include_str!("../../dayflow-ical/tests/fixtures/todo-undated.ics");

    fn todo(raw: &str, cal: &str) -> TodoResource {
        let c = Url::parse(&format!("https://example.invalid/{cal}/")).unwrap();
        dayflow_ical::parse_todo_resource(raw, c.clone(), c.join("t.ics").unwrap(), None)
            .unwrap()
            .unwrap()
    }

    fn now() -> NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(2026, 12, 18)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap()
    }

    fn tasks(list: &[&TodoResource], hidden: &[Url], show_done: bool) -> Vec<DisplayEvent> {
        build_todos(
            list.iter().copied(),
            hidden,
            show_done,
            &|_| false,
            range(),
            &Ho_Chi_Minh,
            now(),
        )
    }

    #[test]
    fn tasks_become_rows_and_skip_undated() {
        let timed = todo(TODO, "t");
        let all_day = todo(TODO_ALL_DAY, "t");
        let undated = todo(TODO_UNDATED, "t");
        let rows = tasks(&[&timed, &all_day, &undated], &[], false);
        assert_eq!(rows.len(), 2);
        let t = rows.iter().find(|r| !r.all_day).expect("timed");
        assert_eq!(t.end - t.start, TimeDelta::minutes(TODO_SLOT_MINUTES));
        assert!(t.todo.is_some());
        let a = rows.iter().find(|r| r.all_day).expect("all-day");
        assert_eq!(a.end - a.start, TimeDelta::days(1));
    }

    #[test]
    fn done_tasks_hide_unless_shown_or_kept() {
        let done = todo(TODO_DONE, "t");
        assert!(tasks(&[&done], &[], false).is_empty());
        let shown = tasks(&[&done], &[], true);
        assert_eq!(shown.len(), 1);
        assert!(shown[0].todo.unwrap().done);
        let kept = build_todos(
            [&done].into_iter(),
            &[],
            false,
            &|h| h == &done.href,
            range(),
            &Ho_Chi_Minh,
            now(),
        );
        assert_eq!(kept.len(), 1);
    }

    #[test]
    fn hidden_task_calendars_are_dropped() {
        let t = todo(TODO, "t");
        assert!(tasks(&[&t], std::slice::from_ref(&t.calendar), false).is_empty());
    }

    #[test]
    fn open_task_in_the_past_is_overdue() {
        let t = todo(TODO, "t");
        let rows = tasks(&[&t], &[], false);
        let d = rows[0].todo.expect("task");
        assert_eq!(d.overdue, rows[0].start < now());
    }
}
