//! Which alarms (`VALARM`) are due: the pure part of P1-NOTIF.
//!
//! The clock is a parameter, so everything here is testable. The app ticks,
//! asks [`due_alarms`] for `(after, upto]`, remembers the [`AlarmKey`]s it
//! already showed and shows the rest (PRP `notifications`).

use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use chrono_tz::Tz;

use crate::model::{Alarm, AlarmTrigger, EventData, EventResource, EventTime, OccKey, Occurrence};
use crate::recur::expand;

/// Identity of one alarm of one occurrence. Moving the event changes
/// `occurrence_start`, so the alarm rings again at the new time; renaming it
/// does not.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AlarmKey {
    pub uid: String,
    /// Start of the occurrence, `YYYYMMDD` or `YYYYMMDDTHHMMSSZ` (UTC).
    pub occurrence_start: String,
    pub alarm_index: u8,
}

/// Everything the toast needs, resolved to UTC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DueAlarm {
    pub key: AlarmKey,
    pub fire_at: DateTime<Utc>,
    pub occ: OccKey,
    pub summary: String,
    pub location: Option<String>,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub all_day: bool,
    pub travel_time: Option<TimeDelta>,
}

/// Midnight of `date` in `tz` (DST gaps resolve forward).
fn midnight_utc(date: NaiveDate, tz: &Tz) -> Option<DateTime<Utc>> {
    EventTime::Floating(date.and_time(chrono::NaiveTime::MIN)).to_utc(tz)
}

fn resolve(t: &EventTime, tz: &Tz) -> Option<DateTime<Utc>> {
    match t {
        EventTime::Date(d) => midnight_utc(*d, tz),
        other => other.to_utc(tz),
    }
}

fn key_start(t: &EventTime, tz: &Tz) -> String {
    match t {
        EventTime::Date(d) => d.format("%Y%m%d").to_string(),
        other => other
            .to_utc(tz)
            .map(|u| u.format("%Y%m%dT%H%M%SZ").to_string())
            .unwrap_or_default(),
    }
}

fn relative_offsets(data: &EventData) -> impl Iterator<Item = TimeDelta> + '_ {
    data.alarms
        .iter()
        .filter(|a| a.is_user_visible())
        .filter_map(|a| match a.trigger {
            AlarmTrigger::Relative { offset, .. } => Some(offset),
            AlarmTrigger::Absolute(_) => None,
        })
}

/// Alarms of `resources` that fire in `(after, upto]` and whose event has not
/// ended by `upto`. Cancelled events, `ACTION:NONE` alarms and unreadable
/// alarms (`broken_alarms`) never fire. An `Absolute` trigger fires only for a
/// non-recurring event (on a series its meaning is ambiguous).
pub fn due_alarms<'a>(
    resources: impl IntoIterator<Item = &'a EventResource>,
    after: DateTime<Utc>,
    upto: DateTime<Utc>,
    tz: &Tz,
) -> Vec<DueAlarm> {
    let mut out = alarm_schedule(resources, after, upto, tz);
    out.retain(|d| d.end > upto);
    out
}

/// OPS-6 / PERF-3: every alarm that fires in `(after, upto]`, sorted by
/// `fire_at`, whether or not its event has ended by `upto`. Computed once
/// for days ahead, it answers any `due_alarms(after', upto')` inside the span
/// by keeping `after' < fire_at <= upto'` and `end > upto'`.
pub fn alarm_schedule<'a>(
    resources: impl IntoIterator<Item = &'a EventResource>,
    after: DateTime<Utc>,
    upto: DateTime<Utc>,
    tz: &Tz,
) -> Vec<DueAlarm> {
    let mut out = Vec::new();
    if upto <= after {
        return out;
    }
    for res in resources {
        let all = res.master.iter().chain(res.overrides.iter());
        let mut offsets: Vec<TimeDelta> = all.flat_map(relative_offsets).collect();
        let has_absolute = res.master.iter().chain(res.overrides.iter()).any(|d| {
            d.alarms
                .iter()
                .any(|a| a.is_user_visible() && matches!(a.trigger, AlarmTrigger::Absolute(_)))
        });
        if offsets.is_empty() && !has_absolute {
            continue;
        }
        if has_absolute {
            offsets.push(TimeDelta::zero());
        }
        // fire = start + offset (or end + offset), so the occurrence overlaps
        // `[after - max(offset), upto - min(offset)]` (end >= start).
        let max_off = offsets.iter().copied().max().unwrap_or_default();
        let min_off = offsets.iter().copied().min().unwrap_or_default();
        let from = after - max_off.max(TimeDelta::zero()) - TimeDelta::minutes(1);
        let to = upto + (-min_off).max(TimeDelta::zero()) + TimeDelta::minutes(1);
        // An absolute trigger is unrelated to the event's own time, so a plain
        // event is taken as is instead of searched in a window.
        let occurrences = match res.single_occurrence() {
            Some(occ) => vec![occ],
            None => expand(res, (from, to), tz).occurrences,
        };
        for occ in occurrences {
            collect(res, &occ, after, upto, tz, &mut out);
        }
    }
    out.sort_by(|a, b| a.fire_at.cmp(&b.fire_at).then_with(|| a.key.cmp(&b.key)));
    out
}

fn collect(
    res: &EventResource,
    occ: &Occurrence,
    after: DateTime<Utc>,
    upto: DateTime<Utc>,
    tz: &Tz,
    out: &mut Vec<DueAlarm>,
) {
    let Some(data) = res.data_of(occ) else { return };
    if data.cancelled {
        return;
    }
    let (Some(start), Some(end)) = (resolve(&occ.start, tz), resolve(&occ.end, tz)) else {
        return;
    };
    for (i, alarm) in data.alarms.iter().enumerate() {
        let Some(fire_at) = fire_time(alarm, start, end, res.is_recurring()) else {
            continue;
        };
        if fire_at <= after || fire_at > upto {
            continue;
        }
        out.push(DueAlarm {
            key: AlarmKey {
                uid: res.uid.clone(),
                occurrence_start: key_start(&occ.start, tz),
                alarm_index: u8::try_from(i).unwrap_or(u8::MAX),
            },
            fire_at,
            occ: occ.key(),
            summary: data.summary.clone(),
            location: data.location.clone().filter(|l| !l.trim().is_empty()),
            start,
            end,
            all_day: occ.start.is_all_day(),
            travel_time: data.travel_time,
        });
    }
}

fn fire_time(
    alarm: &Alarm,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    recurring: bool,
) -> Option<DateTime<Utc>> {
    if !alarm.is_user_visible() {
        return None;
    }
    match alarm.trigger {
        AlarmTrigger::Relative { offset, from_end } => {
            Some(if from_end { end } else { start } + offset)
        }
        AlarmTrigger::Absolute(at) => (!recurring).then_some(at),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AlarmAction, EndSource, TzRef};
    use chrono::{NaiveDate, TimeZone};
    use chrono_tz::Asia::Ho_Chi_Minh;
    use url::Url;

    fn utc(h: u32, m: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 14, h, m, 0)
            .single()
            .expect("utc")
    }

    fn rel(minutes: i64, from_end: bool, action: AlarmAction) -> Alarm {
        Alarm {
            trigger: AlarmTrigger::Relative {
                offset: TimeDelta::minutes(minutes),
                from_end,
            },
            action,
        }
    }

    fn data(start: EventTime, end: EventTime, alarms: Vec<Alarm>) -> EventData {
        EventData {
            recurrence_id: None,
            range_this_and_future: false,
            summary: "Họp".into(),
            description: None,
            location: Some("Phòng 3".into()),
            start,
            end,
            end_source: EndSource::DtEnd,
            travel_time: None,
            alarms,
            broken_alarms: 0,
            rrule: None,
            rdates: vec![],
            exdates: vec![],
            sequence: 0,
            cancelled: false,
        }
    }

    fn res(master: EventData) -> EventResource {
        let url = Url::parse("https://example.invalid/cal/e.ics").expect("url");
        EventResource {
            calendar: url.clone(),
            href: url,
            etag: None,
            uid: "u1".into(),
            master: Some(master),
            overrides: vec![],
            raw: String::new(),
            warnings: vec![],
        }
    }

    /// 14:30-15:30 at UTC.
    fn meeting(alarms: Vec<Alarm>) -> EventResource {
        res(data(
            EventTime::Utc(utc(14, 30)),
            EventTime::Utc(utc(15, 30)),
            alarms,
        ))
    }

    fn due(r: &EventResource, after: DateTime<Utc>, upto: DateTime<Utc>) -> Vec<DueAlarm> {
        due_alarms([r], after, upto, &Ho_Chi_Minh)
    }

    #[test]
    fn before_start_fires_once_at_the_boundary() {
        let r = meeting(vec![rel(-15, false, AlarmAction::Display)]);
        assert!(due(&r, utc(14, 0), utc(14, 14)).is_empty());
        let hit = due(&r, utc(14, 0), utc(14, 15));
        assert_eq!(hit.len(), 1);
        assert_eq!(hit[0].fire_at, utc(14, 15));
        assert_eq!(hit[0].summary, "Họp");
        assert_eq!(hit[0].location.as_deref(), Some("Phòng 3"));
        // `after` is exclusive: the next window does not repeat it.
        assert!(due(&r, utc(14, 15), utc(14, 20)).is_empty());
    }

    #[test]
    fn at_start_and_after_start() {
        let r = meeting(vec![
            rel(0, false, AlarmAction::Display),
            rel(5, false, AlarmAction::Audio),
        ]);
        let hit = due(&r, utc(14, 29), utc(14, 40));
        assert_eq!(
            hit.iter().map(|d| d.fire_at).collect::<Vec<_>>(),
            vec![utc(14, 30), utc(14, 35)]
        );
        assert_eq!(hit[0].key.alarm_index, 0);
        assert_eq!(hit[1].key.alarm_index, 1);
    }

    #[test]
    fn from_end_and_absolute() {
        let r = meeting(vec![
            rel(-5, true, AlarmAction::Display),
            Alarm {
                trigger: AlarmTrigger::Absolute(utc(10, 0)),
                action: AlarmAction::Display,
            },
        ]);
        assert_eq!(due(&r, utc(15, 0), utc(15, 26))[0].fire_at, utc(15, 25));
        assert_eq!(due(&r, utc(9, 0), utc(10, 30))[0].fire_at, utc(10, 0));
    }

    #[test]
    fn dummy_and_cancelled_never_fire() {
        let r = meeting(vec![rel(-15, false, AlarmAction::None)]);
        assert!(due(&r, utc(0, 0), utc(23, 0)).is_empty());
        let mut m = meeting(vec![rel(-15, false, AlarmAction::Display)]);
        m.master.as_mut().expect("master").cancelled = true;
        assert!(due(&m, utc(0, 0), utc(23, 0)).is_empty());
    }

    #[test]
    fn ended_events_do_not_fire() {
        let r = meeting(vec![rel(60, false, AlarmAction::Display)]); // 15:30 = end
        assert!(due(&r, utc(15, 0), utc(15, 30)).is_empty());
        let r = meeting(vec![rel(-15, false, AlarmAction::Display)]);
        assert!(due(&r, utc(16, 0), utc(17, 0)).is_empty());
    }

    #[test]
    fn long_lead_time_is_found() {
        let r = meeting(vec![rel(-7 * 24 * 60, false, AlarmAction::Display)]);
        let week_before = utc(14, 30) - TimeDelta::days(7);
        let hit = due(&r, week_before - TimeDelta::minutes(1), week_before);
        assert_eq!(hit.len(), 1);
    }

    #[test]
    fn all_day_uses_local_midnight() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 14).expect("date");
        let next = NaiveDate::from_ymd_opt(2026, 12, 15).expect("date");
        // iPhone "9:00 on the day": +9h from the start of the day.
        let r = res(data(
            EventTime::Date(day),
            EventTime::Date(next),
            vec![rel(9 * 60, false, AlarmAction::Display)],
        ));
        // 09:00 in Ho Chi Minh (UTC+7) = 02:00 UTC.
        let hit = due(&r, utc(1, 0), utc(3, 0));
        assert_eq!(hit.len(), 1);
        assert_eq!(hit[0].fire_at, utc(2, 0));
        assert!(hit[0].all_day);
        assert_eq!(hit[0].key.occurrence_start, "20261214");
    }

    #[test]
    fn moving_the_event_changes_the_key() {
        let a = meeting(vec![rel(-15, false, AlarmAction::Display)]);
        let mut b = a.clone();
        let m = b.master.as_mut().expect("master");
        m.start = EventTime::Utc(utc(16, 30));
        m.end = EventTime::Utc(utc(17, 30));
        let ka = &due(&a, utc(14, 0), utc(14, 20))[0].key;
        let kb = &due(&b, utc(16, 0), utc(16, 20))[0].key;
        assert_ne!(ka, kb);
        // Renaming keeps the key.
        let mut c = a.clone();
        c.master.as_mut().expect("master").summary = "Khác".into();
        assert_eq!(*ka, due(&c, utc(14, 0), utc(14, 20))[0].key);
    }

    #[test]
    fn recurring_series_exdate_and_override_alarm() {
        let local = |d: u32, h: u32, m: u32| {
            NaiveDate::from_ymd_opt(2026, 12, d)
                .and_then(|x| x.and_hms_opt(h, m, 0))
                .expect("local")
        };
        let zoned = |d: u32, h: u32, m: u32| EventTime::Zoned {
            local: local(d, h, m),
            tzid: "Asia/Ho_Chi_Minh".into(),
            tz: TzRef::Iana(Ho_Chi_Minh),
        };
        let mut master = data(
            zoned(14, 9, 0),
            zoned(14, 10, 0),
            vec![rel(-10, false, AlarmAction::Display)],
        );
        master.rrule = Some("FREQ=DAILY;COUNT=5".into());
        master.exdates = vec![zoned(15, 9, 0)];
        let mut r = res(master.clone());
        // The 16th is moved to 11:00 and has no alarm of its own.
        let mut ov = data(zoned(16, 11, 0), zoned(16, 12, 0), vec![]);
        ov.recurrence_id = Some(zoned(16, 9, 0));
        r.overrides = vec![ov];
        let at = |d: u32| {
            Utc.with_ymd_and_hms(2026, 12, d, 1, 50, 0)
                .single()
                .expect("utc")
        };
        // One tick window per day, as the app does.
        let fires: Vec<_> = (13..=19)
            .flat_map(|d| due(&r, at(d) - TimeDelta::seconds(15), at(d)))
            .map(|h| h.fire_at)
            .collect();
        // 08:50 local = 01:50 UTC on the 14th, 17th, 18th (15th excluded,
        // 16th overridden without alarm).
        assert_eq!(fires, vec![at(14), at(17), at(18)]);
        // An override with its own alarm rings on its own time.
        r.overrides[0].alarms = vec![rel(-30, false, AlarmAction::Display)];
        let hits = due(
            &r,
            at(16) - TimeDelta::hours(1),
            at(16) + TimeDelta::hours(3),
        );
        assert_eq!(hits.len(), 1);
        assert_eq!(
            hits[0].fire_at,
            Utc.with_ymd_and_hms(2026, 12, 16, 3, 30, 0)
                .single()
                .expect("utc")
        );
    }

    #[test]
    fn empty_or_reversed_window() {
        let r = meeting(vec![rel(-15, false, AlarmAction::Display)]);
        assert!(due(&r, utc(14, 15), utc(14, 15)).is_empty());
        assert!(due(&r, utc(14, 20), utc(14, 10)).is_empty());
    }
}
