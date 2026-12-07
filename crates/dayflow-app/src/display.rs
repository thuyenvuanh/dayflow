//! Occurrences of the cached resources, ready to lay out and draw.

use chrono::{NaiveDateTime, NaiveTime, TimeDelta};
use chrono_tz::Tz;
use dayflow_core::layout::LayoutItem;
use dayflow_core::recur::expand;
use dayflow_core::{EventData, EventResource, EventTime, OccKey};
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
}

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
            });
        }
    }
    out.sort_by(|a, b| (a.start, &a.data.summary).cmp(&(b.start, &b.data.summary)));
    out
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
}
