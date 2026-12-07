//! CORE-2 / safe-write: what the owner changed on an event.
//!
//! [`EventChange`] holds **only changed fields**, so applying it never touches
//! an unrelated line of the `.ics` (editing the title does not rewrite
//! `DTSTART`). It is pure data: the form and drag & drop build it without
//! knowing iCalendar; `dayflow-ical` applies it to the tree.

use chrono::{DateTime, NaiveDate, NaiveDateTime, TimeDelta, Utc};
use chrono_tz::Tz;

use crate::duration::{format_before_vi, format_duration_vi};
use crate::model::{Alarm, AlarmTrigger, EventData, EventTime, OccKey};

/// New time of an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Timing {
    Timed {
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    },
    /// Both days count (`DTEND` = `last` + 1 day).
    AllDay { first: NaiveDate, last: NaiveDate },
}

/// Which `VEVENT` of a resource a change applies to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// The master (or the only `VEVENT`).
    Master,
    /// One occurrence of a series, identified by its `RECURRENCE-ID`.
    Occurrence(EventTime),
}

impl From<&OccKey> for Target {
    fn from(key: &OccKey) -> Self {
        match &key.recurrence_id {
            None => Self::Master,
            Some(rid) => Self::Occurrence(rid.clone()),
        }
    }
}

/// Changed fields only. `Some(None)` clears an optional field.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EventChange {
    pub summary: Option<String>,
    pub location: Option<Option<String>>,
    pub description: Option<Option<String>>,
    pub timing: Option<Timing>,
    pub travel: Option<Option<TimeDelta>>,
    /// Time before the start; `None` inside = no reminder.
    pub reminder: Option<Option<TimeDelta>>,
}

impl EventChange {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Form values, parsed and validated. Times are in the PC zone, as the owner sees them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditableFields {
    pub summary: String,
    /// `""` = none.
    pub location: String,
    pub description: String,
    pub when: FormWhen,
    pub travel: Option<TimeDelta>,
    /// Time before the start. Ignored when the form locks the reminder.
    pub reminder: Option<TimeDelta>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormWhen {
    Timed {
        start: NaiveDateTime,
        end: NaiveDateTime,
    },
    /// Both days count.
    AllDay { first: NaiveDate, last: NaiveDate },
}

/// Whether the owner can edit the reminder of an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReminderState {
    /// At most one user-visible alarm, and it is "n minutes before the start".
    Editable(Option<TimeDelta>),
    Locked(LockReason),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockReason {
    /// More than one user-visible alarm.
    Multiple,
    /// A positive trigger (Apple all-day `PT9H`), `RELATED=END` or an absolute time.
    Unsupported,
}

/// A "supported" alarm triggers at or before the start.
pub fn is_supported_alarm(a: &Alarm) -> bool {
    matches!(
        a.trigger,
        AlarmTrigger::Relative { from_end: false, offset } if offset <= TimeDelta::zero()
    )
}

/// Alarms of `data` that the owner sees (`ACTION:NONE` is Apple's placeholder).
/// An alarm that could not be read counts as an unsupported one (it still
/// rings on the phone, and adding ours would make two).
pub fn reminder_state(data: &EventData) -> ReminderState {
    let mut visible = data.alarms.iter().filter(|a| a.is_user_visible());
    let broken = data.broken_alarms as usize;
    match (visible.next(), visible.next()) {
        (_, Some(_)) => ReminderState::Locked(LockReason::Multiple),
        (Some(_), None) if broken > 0 => ReminderState::Locked(LockReason::Multiple),
        (None, None) if broken > 1 => ReminderState::Locked(LockReason::Multiple),
        (None, None) if broken == 1 => ReminderState::Locked(LockReason::Unsupported),
        (None, _) => ReminderState::Editable(None),
        (Some(a), None) => match &a.trigger {
            AlarmTrigger::Relative {
                from_end: false,
                offset,
            } if *offset <= TimeDelta::zero() => ReminderState::Editable(Some(-*offset)),
            _ => ReminderState::Locked(LockReason::Unsupported),
        },
    }
}

fn local_wall(t: &EventTime, tz: &Tz) -> Option<NaiveDateTime> {
    t.to_utc(tz).map(|u| u.with_timezone(tz).naive_local())
}

impl EditableFields {
    /// What the form shows for `data` (times in `local_tz`).
    pub fn from_data(data: &EventData, local_tz: &Tz) -> Self {
        let when = match (&data.start, &data.end) {
            (EventTime::Date(first), end) => {
                let last = match end {
                    // `DTEND` of an all-day event is exclusive.
                    EventTime::Date(e) => e.pred_opt().filter(|l| l >= first).unwrap_or(*first),
                    _ => *first,
                };
                FormWhen::AllDay {
                    first: *first,
                    last,
                }
            }
            (start, end) => {
                let s = local_wall(start, local_tz).unwrap_or_default();
                let e = local_wall(end, local_tz).unwrap_or(s);
                FormWhen::Timed { start: s, end: e }
            }
        };
        Self {
            summary: data.summary.clone(),
            location: data.location.clone().unwrap_or_default(),
            description: data.description.clone().unwrap_or_default(),
            when,
            travel: data.travel_time,
            reminder: match reminder_state(data) {
                ReminderState::Editable(r) => r,
                ReminderState::Locked(_) => None,
            },
        }
    }
}

fn text_change(before: Option<&str>, after: &str) -> Option<Option<String>> {
    let (b, a) = (before.unwrap_or("").trim(), after.trim());
    if b == a {
        None
    } else if a.is_empty() {
        Some(None)
    } else {
        Some(Some(a.to_owned()))
    }
}

impl EventChange {
    /// Build the change from form values. A field equal to the original stays
    /// `None`, so its line is never touched.
    pub fn diff(before: &EventData, after: &EditableFields, local_tz: &Tz) -> Self {
        let mut c = Self::default();

        let summary = after.summary.trim();
        if summary != before.summary.trim() {
            c.summary = Some(summary.to_owned());
        }
        c.location = text_change(before.location.as_deref(), &after.location);
        c.description = text_change(before.description.as_deref(), &after.description);
        c.timing = timing_change(before, &after.when, local_tz);
        if after.travel != before.travel_time {
            c.travel = Some(after.travel);
        }
        if let ReminderState::Editable(current) = reminder_state(before)
            && after.reminder != current
        {
            c.reminder = Some(after.reminder);
        }
        c
    }

    /// Put this change on top of form values ("Áp lại chỉnh sửa của tôi").
    pub fn apply_to_fields(&self, fields: &mut EditableFields, local_tz: &Tz) {
        if let Some(s) = &self.summary {
            fields.summary.clone_from(s);
        }
        if let Some(l) = &self.location {
            fields.location = l.clone().unwrap_or_default();
        }
        if let Some(d) = &self.description {
            fields.description = d.clone().unwrap_or_default();
        }
        if let Some(t) = &self.timing {
            fields.when = match *t {
                Timing::Timed { start, end } => FormWhen::Timed {
                    start: start.with_timezone(local_tz).naive_local(),
                    end: end.with_timezone(local_tz).naive_local(),
                },
                Timing::AllDay { first, last } => FormWhen::AllDay { first, last },
            };
        }
        if let Some(t) = self.travel {
            fields.travel = t;
        }
        if let Some(r) = self.reminder {
            fields.reminder = r;
        }
    }
}

fn timing_change(before: &EventData, when: &FormWhen, tz: &Tz) -> Option<Timing> {
    match *when {
        FormWhen::AllDay { first, last } => {
            if let (EventTime::Date(bs), end) = (&before.start, &before.end) {
                let b_last = match end {
                    EventTime::Date(e) => e.pred_opt().filter(|l| l >= bs).unwrap_or(*bs),
                    _ => *bs,
                };
                if *bs == first && b_last == last {
                    return None;
                }
            }
            Some(Timing::AllDay { first, last })
        }
        FormWhen::Timed { start, end } => {
            let s = exact_utc(start, tz)?;
            let e = exact_utc(end, tz)?;
            if before.start.to_utc(tz) == Some(s) && before.end.to_utc(tz) == Some(e) {
                return None;
            }
            Some(Timing::Timed { start: s, end: e })
        }
    }
}

/// A field the owner sees in the conflict dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Time,
    Location,
    Title,
    Notes,
    Travel,
    Reminder,
}

impl Field {
    pub fn label_vi(self) -> &'static str {
        match self {
            Self::Time => "Thời gian",
            Self::Location => "Địa điểm",
            Self::Title => "Tiêu đề",
            Self::Notes => "Ghi chú",
            Self::Travel => "Thời gian di chuyển",
            Self::Reminder => "Nhắc nhở",
        }
    }
}

/// One row of the conflict dialog: the server's value next to the owner's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictRow {
    pub field: Field,
    pub server: String,
    pub mine: String,
    /// The two values differ (a real conflict).
    pub differs: bool,
    /// The owner changed this field in the form.
    pub mine_changed: bool,
    /// The server's value is not the one the owner started from.
    pub server_changed: bool,
}

/// Rows for every field the owner changed or the server changed since `base`.
/// `mine` is what the owner tried to save, `base` what they started from,
/// `fresh` what the server has now.
pub fn conflict_rows(
    mine: &EventChange,
    base: &EventData,
    fresh: &EventData,
    local_tz: &Tz,
) -> Vec<ConflictRow> {
    let none = || "—".to_owned();
    let text = |v: Option<&str>| match v.map(str::trim) {
        Some(s) if !s.is_empty() => s.to_owned(),
        _ => none(),
    };
    let travel = |v: Option<TimeDelta>| v.map_or_else(none, format_duration_vi);
    let reminder = |v: Option<TimeDelta>| v.map_or_else(|| "Không".to_owned(), format_before_vi);
    let rem_of = |d: &EventData| match reminder_state(d) {
        ReminderState::Editable(r) => r,
        ReminderState::Locked(_) => None,
    };

    let mut rows = Vec::new();
    let mut push = |field, changed_by_me: bool, base_v: String, fresh_v: String, mine_v: String| {
        if changed_by_me || base_v != fresh_v {
            rows.push(ConflictRow {
                field,
                differs: fresh_v != mine_v,
                mine_changed: changed_by_me,
                server_changed: base_v != fresh_v,
                server: fresh_v,
                mine: mine_v,
            });
        }
    };

    let time_of = |d: &EventData| format_when(d, local_tz);
    let mine_time = match mine.timing {
        Some(Timing::Timed { start, end }) => format_span(
            start.with_timezone(local_tz).naive_local(),
            end.with_timezone(local_tz).naive_local(),
        ),
        Some(Timing::AllDay { first, last }) => format_days(first, last),
        None => time_of(base),
    };
    push(
        Field::Time,
        mine.timing.is_some(),
        time_of(base),
        time_of(fresh),
        mine_time,
    );
    push(
        Field::Location,
        mine.location.is_some(),
        text(base.location.as_deref()),
        text(fresh.location.as_deref()),
        match &mine.location {
            Some(l) => text(l.as_deref()),
            None => text(base.location.as_deref()),
        },
    );
    push(
        Field::Title,
        mine.summary.is_some(),
        text(Some(&base.summary)),
        text(Some(&fresh.summary)),
        text(Some(mine.summary.as_deref().unwrap_or(&base.summary))),
    );
    push(
        Field::Notes,
        mine.description.is_some(),
        text(base.description.as_deref()),
        text(fresh.description.as_deref()),
        match &mine.description {
            Some(d) => text(d.as_deref()),
            None => text(base.description.as_deref()),
        },
    );
    push(
        Field::Travel,
        mine.travel.is_some(),
        travel(base.travel_time),
        travel(fresh.travel_time),
        travel(mine.travel.unwrap_or(base.travel_time)),
    );
    push(
        Field::Reminder,
        mine.reminder.is_some(),
        reminder(rem_of(base)),
        reminder(rem_of(fresh)),
        reminder(mine.reminder.unwrap_or_else(|| rem_of(base))),
    );
    rows
}

fn format_span(s: NaiveDateTime, e: NaiveDateTime) -> String {
    if s.date() == e.date() {
        format!(
            "{} {}–{}",
            s.format("%d/%m/%Y"),
            s.format("%H:%M"),
            e.format("%H:%M")
        )
    } else {
        format!(
            "{} – {}",
            s.format("%d/%m/%Y %H:%M"),
            e.format("%d/%m/%Y %H:%M")
        )
    }
}

fn format_days(first: NaiveDate, last: NaiveDate) -> String {
    if first == last {
        format!("{} (cả ngày)", first.format("%d/%m/%Y"))
    } else {
        format!(
            "{} – {} (cả ngày)",
            first.format("%d/%m/%Y"),
            last.format("%d/%m/%Y")
        )
    }
}

fn format_when(d: &EventData, tz: &Tz) -> String {
    match FormWhen::of(d, tz) {
        FormWhen::Timed { start, end } => format_span(start, end),
        FormWhen::AllDay { first, last } => format_days(first, last),
    }
}

impl FormWhen {
    fn of(d: &EventData, tz: &Tz) -> Self {
        EditableFields::from_data(d, tz).when
    }

    /// The instants this form time means in `local_tz`. `None` when a wall
    /// time does not exist there (it falls in a DST gap): the form reports it
    /// instead of silently moving the event.
    pub fn to_timing(&self, local_tz: &Tz) -> Option<Timing> {
        match *self {
            Self::AllDay { first, last } => Some(Timing::AllDay { first, last }),
            Self::Timed { start, end } => Some(Timing::Timed {
                start: exact_utc(start, local_tz)?,
                end: exact_utc(end, local_tz)?,
            }),
        }
    }
}

/// Like [`EventTime::to_utc`] for a floating time, but `None` in a DST gap.
fn exact_utc(wall: NaiveDateTime, tz: &Tz) -> Option<DateTime<Utc>> {
    use chrono::TimeZone;
    tz.from_local_datetime(&wall)
        .earliest()
        .map(|t| t.with_timezone(&Utc))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AlarmAction, EndSource, TzRef};
    use chrono_tz::{Asia::Ho_Chi_Minh, Europe::Berlin};

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).expect("date")
    }
    fn dt(y: i32, m: u32, day: u32, h: u32, mi: u32) -> NaiveDateTime {
        d(y, m, day).and_hms_opt(h, mi, 0).expect("time")
    }

    fn data(start: EventTime, end: EventTime) -> EventData {
        EventData {
            recurrence_id: None,
            range_this_and_future: false,
            summary: "Standup".into(),
            description: None,
            location: Some("Room 1".into()),
            start,
            end,
            end_source: EndSource::DtEnd,
            travel_time: None,
            alarms: vec![],
            broken_alarms: 0,
            rrule: None,
            rdates: vec![],
            exdates: vec![],
            sequence: 0,
            cancelled: false,
        }
    }

    fn zoned(local: NaiveDateTime, tzid: &str, tz: TzRef) -> EventTime {
        EventTime::Zoned {
            local,
            tzid: tzid.into(),
            tz,
        }
    }

    /// 09:00-09:30 in Ho Chi Minh.
    fn timed() -> EventData {
        let hcm = TzRef::Iana(Ho_Chi_Minh);
        data(
            zoned(dt(2026, 12, 10, 9, 0), "Asia/Ho_Chi_Minh", hcm),
            zoned(dt(2026, 12, 10, 9, 30), "Asia/Ho_Chi_Minh", hcm),
        )
    }

    fn alarm(offset: TimeDelta, from_end: bool, action: AlarmAction) -> Alarm {
        Alarm {
            trigger: AlarmTrigger::Relative { offset, from_end },
            action,
        }
    }

    #[test]
    fn untouched_form_gives_empty_change() {
        let mut ev = timed();
        ev.travel_time = Some(TimeDelta::minutes(30));
        ev.alarms = vec![alarm(TimeDelta::minutes(-15), false, AlarmAction::Display)];
        let f = EditableFields::from_data(&ev, &Ho_Chi_Minh);
        assert_eq!(f.reminder, Some(TimeDelta::minutes(15)));
        assert!(EventChange::diff(&ev, &f, &Ho_Chi_Minh).is_empty());
    }

    #[test]
    fn only_changed_fields_are_set() {
        let ev = timed();
        let mut f = EditableFields::from_data(&ev, &Ho_Chi_Minh);
        f.summary = "  Retro ".into();
        let c = EventChange::diff(&ev, &f, &Ho_Chi_Minh);
        assert_eq!(
            c,
            EventChange {
                summary: Some("Retro".into()),
                ..Default::default()
            }
        );
    }

    #[test]
    fn empty_string_and_missing_are_the_same() {
        let mut ev = timed();
        ev.description = None;
        let mut f = EditableFields::from_data(&ev, &Ho_Chi_Minh);
        f.description = "  ".into();
        assert_eq!(EventChange::diff(&ev, &f, &Ho_Chi_Minh).description, None);
        f.location = String::new();
        assert_eq!(
            EventChange::diff(&ev, &f, &Ho_Chi_Minh).location,
            Some(None)
        );
        f.location = "Room 1 ".into();
        assert_eq!(EventChange::diff(&ev, &f, &Ho_Chi_Minh).location, None);
    }

    #[test]
    fn same_instant_in_another_zone_is_no_change() {
        // 10:00 Berlin (CET, +1) = 16:00 Ho Chi Minh (+7).
        let berlin = TzRef::Iana(Berlin);
        let ev = data(
            zoned(dt(2026, 12, 15, 10, 0), "Europe/Berlin", berlin),
            zoned(dt(2026, 12, 15, 11, 0), "Europe/Berlin", berlin),
        );
        let f = EditableFields::from_data(&ev, &Ho_Chi_Minh);
        assert_eq!(
            f.when,
            FormWhen::Timed {
                start: dt(2026, 12, 15, 16, 0),
                end: dt(2026, 12, 15, 17, 0)
            }
        );
        assert_eq!(EventChange::diff(&ev, &f, &Ho_Chi_Minh).timing, None);
    }

    #[test]
    fn duration_form_event_compares_by_instant() {
        let mut ev = timed();
        ev.end_source = EndSource::Duration;
        let f = EditableFields::from_data(&ev, &Ho_Chi_Minh);
        assert_eq!(EventChange::diff(&ev, &f, &Ho_Chi_Minh).timing, None);
    }

    #[test]
    fn moved_event_gives_utc_timing() {
        let ev = timed();
        let mut f = EditableFields::from_data(&ev, &Ho_Chi_Minh);
        f.when = FormWhen::Timed {
            start: dt(2026, 12, 10, 10, 0),
            end: dt(2026, 12, 10, 10, 30),
        };
        let c = EventChange::diff(&ev, &f, &Ho_Chi_Minh);
        assert_eq!(
            c.timing,
            Some(Timing::Timed {
                start: dt(2026, 12, 10, 3, 0).and_utc(),
                end: dt(2026, 12, 10, 3, 30).and_utc(),
            })
        );
    }

    #[test]
    fn all_day_last_day_counts() {
        let ev = data(
            EventTime::Date(d(2026, 12, 10)),
            EventTime::Date(d(2026, 12, 11)),
        );
        let mut f = EditableFields::from_data(&ev, &Ho_Chi_Minh);
        assert_eq!(
            f.when,
            FormWhen::AllDay {
                first: d(2026, 12, 10),
                last: d(2026, 12, 10)
            }
        );
        assert_eq!(EventChange::diff(&ev, &f, &Ho_Chi_Minh).timing, None);
        f.when = FormWhen::AllDay {
            first: d(2026, 12, 10),
            last: d(2026, 12, 11),
        };
        assert_eq!(
            EventChange::diff(&ev, &f, &Ho_Chi_Minh).timing,
            Some(Timing::AllDay {
                first: d(2026, 12, 10),
                last: d(2026, 12, 11)
            })
        );
    }

    #[test]
    fn switching_kind_is_always_a_change() {
        let ev = timed();
        let mut f = EditableFields::from_data(&ev, &Ho_Chi_Minh);
        f.when = FormWhen::AllDay {
            first: d(2026, 12, 10),
            last: d(2026, 12, 10),
        };
        assert!(EventChange::diff(&ev, &f, &Ho_Chi_Minh).timing.is_some());

        let all_day = data(
            EventTime::Date(d(2026, 12, 10)),
            EventTime::Date(d(2026, 12, 11)),
        );
        f.when = FormWhen::Timed {
            start: dt(2026, 12, 10, 0, 0),
            end: dt(2026, 12, 11, 0, 0),
        };
        assert!(
            EventChange::diff(&all_day, &f, &Ho_Chi_Minh)
                .timing
                .is_some()
        );
    }

    #[test]
    fn reminder_states() {
        let m = TimeDelta::minutes;
        let mut ev = timed();
        assert_eq!(reminder_state(&ev), ReminderState::Editable(None));

        ev.alarms = vec![alarm(m(0), false, AlarmAction::None)];
        assert_eq!(reminder_state(&ev), ReminderState::Editable(None));

        ev.alarms.push(alarm(m(-15), false, AlarmAction::Display));
        assert_eq!(reminder_state(&ev), ReminderState::Editable(Some(m(15))));

        ev.alarms.push(alarm(m(-60), false, AlarmAction::Display));
        assert_eq!(
            reminder_state(&ev),
            ReminderState::Locked(LockReason::Multiple)
        );

        for a in [
            alarm(m(9 * 60), false, AlarmAction::Display),
            alarm(m(-5), true, AlarmAction::Display),
            Alarm {
                trigger: AlarmTrigger::Absolute(Utc::now()),
                action: AlarmAction::Display,
            },
        ] {
            ev.alarms = vec![a];
            assert_eq!(
                reminder_state(&ev),
                ReminderState::Locked(LockReason::Unsupported)
            );
        }
    }

    #[test]
    fn broken_alarm_locks_the_reminder() {
        let mut ev = timed();
        ev.broken_alarms = 1;
        assert_eq!(
            reminder_state(&ev),
            ReminderState::Locked(LockReason::Unsupported)
        );
        ev.alarms = vec![alarm(TimeDelta::minutes(-15), false, AlarmAction::Display)];
        assert_eq!(
            reminder_state(&ev),
            ReminderState::Locked(LockReason::Multiple)
        );
        // A placeholder next to it does not count.
        ev.alarms = vec![alarm(TimeDelta::zero(), false, AlarmAction::None)];
        assert_eq!(
            reminder_state(&ev),
            ReminderState::Locked(LockReason::Unsupported)
        );
    }

    #[test]
    fn locked_reminder_never_produces_a_change() {
        let mut ev = timed();
        ev.alarms = vec![alarm(TimeDelta::hours(9), false, AlarmAction::Display)];
        let mut f = EditableFields::from_data(&ev, &Ho_Chi_Minh);
        f.reminder = Some(TimeDelta::minutes(5));
        assert_eq!(EventChange::diff(&ev, &f, &Ho_Chi_Minh).reminder, None);
    }

    #[test]
    fn reminder_and_travel_changes() {
        let mut ev = timed();
        ev.alarms = vec![alarm(TimeDelta::minutes(-15), false, AlarmAction::Display)];
        let mut f = EditableFields::from_data(&ev, &Ho_Chi_Minh);
        f.reminder = None;
        f.travel = Some(TimeDelta::minutes(30));
        let c = EventChange::diff(&ev, &f, &Ho_Chi_Minh);
        assert_eq!(c.reminder, Some(None));
        assert_eq!(c.travel, Some(Some(TimeDelta::minutes(30))));
    }

    #[test]
    fn to_timing_refuses_a_time_in_the_dst_gap() {
        let gap = FormWhen::Timed {
            start: dt(2026, 3, 29, 2, 30),
            end: dt(2026, 3, 29, 3, 30),
        };
        assert_eq!(gap.to_timing(&Berlin), None);
        let ok = FormWhen::Timed {
            start: dt(2026, 3, 29, 3, 30),
            end: dt(2026, 3, 29, 4, 0),
        };
        assert_eq!(
            ok.to_timing(&Berlin),
            Some(Timing::Timed {
                start: dt(2026, 3, 29, 1, 30).and_utc(),
                end: dt(2026, 3, 29, 2, 0).and_utc(),
            })
        );
        let day = FormWhen::AllDay {
            first: d(2026, 3, 29),
            last: d(2026, 3, 29),
        };
        assert_eq!(
            day.to_timing(&Berlin),
            Some(Timing::AllDay {
                first: d(2026, 3, 29),
                last: d(2026, 3, 29)
            })
        );
    }

    #[test]
    fn target_from_occ_key() {
        let url = url::Url::parse("https://example.invalid/c/e.ics").expect("url");
        let rid = EventTime::Date(d(2026, 12, 10));
        let key = |r| OccKey {
            href: url.clone(),
            recurrence_id: r,
        };
        assert_eq!(Target::from(&key(None)), Target::Master);
        assert_eq!(
            Target::from(&key(Some(rid.clone()))),
            Target::Occurrence(rid)
        );
    }

    #[test]
    fn apply_to_fields_reapplies_my_edit_on_fresh() {
        let base = timed();
        let mut mine_fields = EditableFields::from_data(&base, &Ho_Chi_Minh);
        mine_fields.summary = "Mine".into();
        let mine = EventChange::diff(&base, &mine_fields, &Ho_Chi_Minh);

        let mut fresh = timed();
        fresh.location = Some("Room 2".into());
        let mut f = EditableFields::from_data(&fresh, &Ho_Chi_Minh);
        mine.apply_to_fields(&mut f, &Ho_Chi_Minh);
        assert_eq!(f.summary, "Mine");
        assert_eq!(f.location, "Room 2");
    }

    #[test]
    fn conflict_rows_show_server_vs_mine() {
        let base = timed();
        let mut f = EditableFields::from_data(&base, &Ho_Chi_Minh);
        f.summary = "Mine".into();
        f.location = "Room 9".into();
        let mine = EventChange::diff(&base, &f, &Ho_Chi_Minh);

        let mut fresh = timed();
        fresh.summary = "Theirs".into();
        fresh.travel_time = Some(TimeDelta::hours(1));
        let rows = conflict_rows(&mine, &base, &fresh, &Ho_Chi_Minh);

        let get = |field| rows.iter().find(|r| r.field == field);
        let title = get(Field::Title).expect("title row");
        assert_eq!(
            (title.server.as_str(), title.mine.as_str()),
            ("Theirs", "Mine")
        );
        assert!(title.differs);
        assert!(title.mine_changed && title.server_changed);
        // Only I changed the location; the server still has the old one.
        let loc = get(Field::Location).expect("location row");
        assert_eq!(
            (loc.server.as_str(), loc.mine.as_str()),
            ("Room 1", "Room 9")
        );
        assert!(loc.differs);
        // Only the server changed travel; my side keeps the base value.
        let travel = get(Field::Travel).expect("travel row");
        assert_eq!(travel.server, "1 giờ");
        assert_eq!(travel.mine, "—");
        // Untouched on both sides: no row.
        assert!(get(Field::Time).is_none());
        assert!(get(Field::Notes).is_none());
        assert!(get(Field::Reminder).is_none());
    }

    #[test]
    fn conflict_row_not_differing_when_both_made_same_edit() {
        let base = timed();
        let mut f = EditableFields::from_data(&base, &Ho_Chi_Minh);
        f.summary = "Same".into();
        let mine = EventChange::diff(&base, &f, &Ho_Chi_Minh);
        let mut fresh = timed();
        fresh.summary = "Same".into();
        let rows = conflict_rows(&mine, &base, &fresh, &Ho_Chi_Minh);
        assert_eq!(rows.len(), 1);
        assert!(!rows[0].differs);
    }
}
