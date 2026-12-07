//! What the user is looking at: day or week, and the time range it covers.

use chrono::{DateTime, Datelike, Days, NaiveDate, NaiveTime, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};

use crate::model::EventTime;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ViewKind {
    Day,
    #[default]
    Week,
}

/// Monday of the week containing `date` (weeks start on Monday).
pub fn week_start(date: NaiveDate) -> NaiveDate {
    date - Days::new(u64::from(date.weekday().num_days_from_monday()))
}

/// The days shown: one for `Day`, Monday..Sunday for `Week`.
pub fn visible_days(view: ViewKind, anchor: NaiveDate) -> Vec<NaiveDate> {
    match view {
        ViewKind::Day => vec![anchor],
        ViewKind::Week => {
            let monday = week_start(anchor);
            (0..7).map(|i| monday + Days::new(i)).collect()
        }
    }
}

/// Moves the anchor by one page: a day or a week.
pub fn step(view: ViewKind, anchor: NaiveDate, forward: bool) -> NaiveDate {
    let n = match view {
        ViewKind::Day => 1,
        ViewKind::Week => 7,
    };
    if forward {
        anchor + Days::new(n)
    } else {
        anchor - Days::new(n)
    }
}

/// `[00:00 of the first day, 00:00 after the last day)` in `tz`, as UTC.
/// Midnight that does not exist (some zones skip it on DST days) falls
/// forward through [`EventTime::to_utc`]'s gap rule.
pub fn utc_range(days: &[NaiveDate], tz: &Tz) -> Option<(DateTime<Utc>, DateTime<Utc>)> {
    let (first, last) = (days.first()?, days.last()?);
    let at = |d: NaiveDate| EventTime::Floating(d.and_time(NaiveTime::MIN)).to_utc(tz);
    Some((at(*first)?, at(last.checked_add_days(Days::new(1))?)?))
}

/// Wall-clock offset helper for tests and labels: hours of `tz` at `at`.
pub fn utc_offset_label(tz: &Tz, at: DateTime<Utc>) -> String {
    use chrono::Offset;
    let secs = at.with_timezone(tz).offset().fix().local_minus_utc();
    let sign = if secs < 0 { '-' } else { '+' };
    let secs = secs.abs();
    let (h, m) = (secs / 3600, secs % 3600 / 60);
    if m == 0 {
        format!("GMT{sign}{h}")
    } else {
        format!("GMT{sign}{h}:{m:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use chrono_tz::{Asia::Ho_Chi_Minh, Europe::Berlin};

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).expect("date")
    }

    #[test]
    fn week_starts_on_monday() {
        // 2026-12-07 is a Monday.
        assert_eq!(week_start(d(2026, 12, 7)), d(2026, 12, 7));
        assert_eq!(week_start(d(2026, 12, 13)), d(2026, 12, 7)); // Sunday
        assert_eq!(week_start(d(2026, 12, 9)), d(2026, 12, 7));
    }

    #[test]
    fn week_across_year_boundary() {
        let days = visible_days(ViewKind::Week, d(2027, 1, 1));
        assert_eq!(days.first(), Some(&d(2026, 12, 28)));
        assert_eq!(days.last(), Some(&d(2027, 1, 3)));
        assert_eq!(days.len(), 7);
    }

    #[test]
    fn day_view_and_steps() {
        assert_eq!(
            visible_days(ViewKind::Day, d(2026, 12, 9)),
            vec![d(2026, 12, 9)]
        );
        assert_eq!(step(ViewKind::Day, d(2026, 12, 31), true), d(2027, 1, 1));
        assert_eq!(step(ViewKind::Week, d(2026, 12, 9), false), d(2026, 12, 2));
    }

    #[test]
    fn utc_range_for_week() {
        let days = visible_days(ViewKind::Week, d(2026, 12, 9));
        let (s, e) = utc_range(&days, &Ho_Chi_Minh).expect("range");
        assert_eq!(s, Utc.with_ymd_and_hms(2026, 12, 6, 17, 0, 0).unwrap());
        assert_eq!(e, Utc.with_ymd_and_hms(2026, 12, 13, 17, 0, 0).unwrap());
    }

    #[test]
    fn utc_range_spans_dst_change() {
        // Berlin: week of 2026-03-23 contains the 29th (CET -> CEST): 167 hours.
        let days = visible_days(ViewKind::Week, d(2026, 3, 25));
        let (s, e) = utc_range(&days, &Berlin).expect("range");
        assert_eq!((e - s).num_hours(), 167);
    }

    #[test]
    fn offset_label() {
        let now = Utc.with_ymd_and_hms(2026, 12, 7, 0, 0, 0).unwrap();
        assert_eq!(utc_offset_label(&Ho_Chi_Minh, now), "GMT+7");
        assert_eq!(utc_offset_label(&chrono_tz::Asia::Kolkata, now), "GMT+5:30");
    }

    #[test]
    fn view_kind_serde() {
        #[derive(Serialize, Deserialize, PartialEq, Debug)]
        struct W {
            view: ViewKind,
        }
        let s = toml::to_string(&W {
            view: ViewKind::Day,
        })
        .unwrap();
        assert_eq!(s.trim(), "view = \"day\"");
    }
}
