//! PLAN-1/3/4: pure helpers of Plan mode (no UI, no IO).

use chrono::{NaiveDate, NaiveDateTime, NaiveTime, TimeDelta};

use crate::duration::format_duration_vi;
use crate::layout::{LayoutItem, travel_conflicts};

/// Before this hour the evening is not over: planning at 00:30 is still
/// "tonight -> tomorrow" (owner Q2).
pub const DAY_CUTOFF_HOUR: u32 = 4;

/// The "today" of Plan mode: the PC's date, except before 04:00 it is the
/// day before.
pub fn plan_today(now: NaiveDateTime) -> NaiveDate {
    let cutoff = TimeDelta::hours(i64::from(DAY_CUTOFF_HOUR));
    (now - cutoff).date()
}

/// Totals of one planned day (PLAN-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DaySummary {
    /// Union of the timed events' `[start, end)` within the day: overlapping
    /// events are not counted twice; all-day events and travel are not counted.
    pub scheduled: TimeDelta,
    /// Travel time of the timed events that start on the day.
    pub travel: TimeDelta,
    /// TRV-3 conflicts whose later event starts on the day.
    pub travel_warnings: usize,
}

impl DaySummary {
    /// `Đã xếp 6 giờ 15 · Di chuyển 1 giờ`, `Đã xếp 45 phút`, `Chưa xếp gì`.
    pub fn label(&self) -> String {
        if self.scheduled <= TimeDelta::zero() && self.travel <= TimeDelta::zero() {
            return "Chưa xếp gì".into();
        }
        let mut s = format!("Đã xếp {}", format_duration_vi(self.scheduled));
        if self.travel > TimeDelta::zero() {
            s.push_str(" · Di chuyển ");
            s.push_str(&format_duration_vi(self.travel));
        }
        s
    }

    /// `1 cảnh báo di chuyển`, or `None` when there is none.
    pub fn warning_label(&self) -> Option<String> {
        (self.travel_warnings > 0).then(|| format!("{} cảnh báo di chuyển", self.travel_warnings))
    }
}

/// PLAN-3 totals of `day`. `items` are the visible events (optimistic copies
/// and the drag preview already applied by the caller).
pub fn day_summary<K: Clone + PartialEq>(items: &[LayoutItem<K>], day: NaiveDate) -> DaySummary {
    let day_start = day.and_time(NaiveTime::MIN);
    let day_end = day_start + TimeDelta::days(1);
    let starts_today = |it: &LayoutItem<K>| it.start >= day_start && it.start < day_end;

    let mut spans: Vec<(NaiveDateTime, NaiveDateTime)> = items
        .iter()
        .filter(|it| !it.all_day)
        .map(|it| (it.start.max(day_start), it.end.min(day_end)))
        .filter(|(s, e)| s < e)
        .collect();
    spans.sort();
    let mut scheduled = TimeDelta::zero();
    let mut cur: Option<(NaiveDateTime, NaiveDateTime)> = None;
    for (s, e) in spans {
        cur = match cur {
            Some((cs, ce)) if s <= ce => Some((cs, ce.max(e))),
            Some((cs, ce)) => {
                scheduled += ce - cs;
                Some((s, e))
            }
            None => Some((s, e)),
        };
    }
    if let Some((cs, ce)) = cur {
        scheduled += ce - cs;
    }

    let travel = items
        .iter()
        .filter(|it| !it.all_day && starts_today(it))
        .filter_map(|it| it.travel.filter(|t| *t > TimeDelta::zero()))
        .fold(TimeDelta::zero(), |a, t| a + t);

    let travel_warnings = travel_conflicts(items)
        .iter()
        .filter(|(k, _)| items.iter().any(|it| &it.key == k && starts_today(it)))
        .count();

    DaySummary {
        scheduled,
        travel,
        travel_warnings,
    }
}

/// `[plan] reminder = "21:00"`: the time, or `None` when empty or malformed.
pub fn parse_reminder(s: &str) -> Option<NaiveTime> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    NaiveTime::parse_from_str(s, "%H:%M").ok()
}

/// Whether the reminder should show now: it is past `at` on `today` and it
/// has not been shown (or dismissed) for `today` yet. Once a day.
pub fn reminder_due(at: NaiveTime, now: NaiveDateTime, shown_on: Option<NaiveDate>) -> bool {
    now.time() >= at && shown_on != Some(now.date())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).expect("date")
    }
    fn at(day: u32, h: u32, m: u32) -> NaiveDateTime {
        d(day).and_hms_opt(h, m, 0).expect("time")
    }
    fn ev(key: u32, s: NaiveDateTime, e: NaiveDateTime) -> LayoutItem<u32> {
        LayoutItem {
            key,
            start: s,
            end: e,
            all_day: false,
            travel: None,
        }
    }

    #[test]
    fn today_rolls_over_at_four() {
        assert_eq!(plan_today(at(9, 0, 30)), d(8));
        assert_eq!(plan_today(at(9, 3, 59)), d(8));
        assert_eq!(plan_today(at(9, 4, 0)), d(9));
        assert_eq!(plan_today(at(9, 21, 0)), d(9));
    }

    #[test]
    fn empty_day() {
        let s = day_summary::<u32>(&[], d(10));
        assert_eq!(s, DaySummary::default());
        assert_eq!(s.label(), "Chưa xếp gì");
        assert_eq!(s.warning_label(), None);
    }

    #[test]
    fn disjoint_and_overlapping_events_use_the_union() {
        let items = [
            ev(1, at(10, 9, 0), at(10, 10, 0)),
            ev(2, at(10, 9, 30), at(10, 11, 0)), // overlaps 1
            ev(3, at(10, 14, 0), at(10, 14, 45)),
            ev(4, at(11, 9, 0), at(11, 10, 0)), // other day
        ];
        let s = day_summary(&items, d(10));
        assert_eq!(s.scheduled, TimeDelta::minutes(120 + 45));
        assert_eq!(s.label(), "Đã xếp 2 giờ 45");
    }

    #[test]
    fn midnight_events_are_cut_to_the_day_and_all_day_is_ignored() {
        let mut all_day = ev(2, at(10, 0, 0), at(11, 0, 0));
        all_day.all_day = true;
        let items = [ev(1, at(9, 23, 0), at(10, 1, 30)), all_day];
        assert_eq!(day_summary(&items, d(10)).scheduled, TimeDelta::minutes(90));
        assert_eq!(day_summary(&items, d(9)).scheduled, TimeDelta::minutes(60));
    }

    #[test]
    fn travel_is_summed_separately_and_conflicts_counted() {
        let mut a = ev(1, at(10, 9, 0), at(10, 10, 0));
        a.travel = Some(TimeDelta::minutes(30));
        let mut b = ev(2, at(10, 10, 15), at(10, 11, 0));
        b.travel = Some(TimeDelta::minutes(30)); // runs into a
        let s = day_summary(&[a, b], d(10));
        assert_eq!(s.scheduled, TimeDelta::minutes(105));
        assert_eq!(s.travel, TimeDelta::hours(1));
        assert_eq!(s.travel_warnings, 1);
        assert_eq!(s.label(), "Đã xếp 1 giờ 45 · Di chuyển 1 giờ");
        assert_eq!(s.warning_label().as_deref(), Some("1 cảnh báo di chuyển"));
    }

    #[test]
    fn reminder_parsing_and_once_a_day() {
        assert_eq!(parse_reminder(""), None);
        assert_eq!(parse_reminder("  "), None);
        assert_eq!(parse_reminder("9pm"), None);
        assert_eq!(parse_reminder("25:00"), None);
        let t = parse_reminder("21:00").expect("time");
        assert!(!reminder_due(t, at(9, 20, 59), None));
        assert!(reminder_due(t, at(9, 21, 0), None));
        assert!(!reminder_due(t, at(9, 22, 0), Some(d(9))));
        assert!(reminder_due(t, at(10, 21, 5), Some(d(9))));
    }
}
