//! UI-6: the date field. Typed by hand or picked in a small month calendar.

use chrono::{Datelike, Days, Months, NaiveDate};

use crate::ui::grid::paint::weekday_label;

/// "Th 6, 11/12/2026" ("CN, 13/12/2026" on Sunday).
pub fn format_date(d: NaiveDate) -> String {
    let wd = weekday_label(d);
    let wd = match wd.strip_prefix('T') {
        Some(n) => format!("Th {n}"),
        None => wd.to_owned(),
    };
    format!("{wd}, {}/{}/{}", d.day(), d.month(), d.year())
}

/// `11/12`, `11/12/2026`, `11-12`, `11.12.26`, and what [`format_date`]
/// shows. A missing year is `default_year`; a two-digit one is 20xx.
pub fn parse_date(input: &str, default_year: i32) -> Option<NaiveDate> {
    let s = input.trim();
    // Drop a leading weekday ("Th 6, ", "T6, ", "CN, ").
    let s = s.rsplit_once(',').map_or(s, |(_, rest)| rest).trim();
    let parts: Vec<&str> = s.split(['/', '-', '.']).map(str::trim).collect();
    let num = |x: &str| -> Option<u32> {
        (!x.is_empty() && x.len() <= 4 && x.chars().all(|c| c.is_ascii_digit()))
            .then(|| x.parse().ok())
            .flatten()
    };
    let (day, month, year) = match parts.as_slice() {
        [d, m] => (num(d)?, num(m)?, default_year),
        [d, m, y] => {
            let y = num(y)? as i32;
            let y = match y {
                0..=99 => 2000 + y,
                1000..=9999 => y,
                _ => return None,
            };
            (num(d)?, num(m)?, y)
        }
        _ => return None,
    };
    NaiveDate::from_ymd_opt(year, month, day)
}

/// The 42 days (6 weeks, Monday first) shown for the month of `month`.
pub fn month_grid(month: NaiveDate) -> Vec<NaiveDate> {
    let first = month.with_day(1).unwrap_or(month);
    let start = first - Days::new(u64::from(first.weekday().num_days_from_monday()));
    (0..42).map(|i| start + Days::new(i)).collect()
}

/// First day of the month before / after `month`.
pub fn shift_month(month: NaiveDate, forward: bool) -> NaiveDate {
    let first = month.with_day(1).unwrap_or(month);
    let moved = if forward {
        first.checked_add_months(Months::new(1))
    } else {
        first.checked_sub_months(Months::new(1))
    };
    moved.unwrap_or(first)
}

/// Same day of the month `forward`/back one month, clamped (31/1 -> 28/2).
pub fn shift_day_by_month(d: NaiveDate, forward: bool) -> NaiveDate {
    let moved = if forward {
        d.checked_add_months(Months::new(1))
    } else {
        d.checked_sub_months(Months::new(1))
    };
    moved.unwrap_or(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).expect("date")
    }

    #[test]
    fn format_like_the_design() {
        assert_eq!(format_date(d(2026, 12, 11)), "Th 6, 11/12/2026");
        assert_eq!(format_date(d(2026, 12, 13)), "CN, 13/12/2026");
        assert_eq!(format_date(d(2026, 12, 7)), "Th 2, 7/12/2026");
    }

    #[test]
    fn parses_typed_dates() {
        assert_eq!(parse_date("11/12", 2026), Some(d(2026, 12, 11)));
        assert_eq!(parse_date("11/12/2027", 2026), Some(d(2027, 12, 11)));
        assert_eq!(parse_date("11-12", 2026), Some(d(2026, 12, 11)));
        assert_eq!(parse_date("1.2.27", 2026), Some(d(2027, 2, 1)));
        assert_eq!(parse_date("Th 6, 11/12/2026", 2000), Some(d(2026, 12, 11)));
        assert_eq!(parse_date("CN, 13/12/2026", 2000), Some(d(2026, 12, 13)));
        assert_eq!(parse_date("29/2", 2028), Some(d(2028, 2, 29)));
    }

    #[test]
    fn rejects_bad_dates() {
        for s in [
            "31/2",
            "29/2/2026",
            "",
            "abc",
            "11",
            "1/13",
            "1/1/123",
            "1/1/1/1",
        ] {
            assert_eq!(parse_date(s, 2026), None, "{s}");
        }
    }

    #[test]
    fn month_grid_starts_on_monday() {
        // November 2026 starts on a Sunday: six days of October come first.
        let g = month_grid(d(2026, 11, 17));
        assert_eq!(g.len(), 42);
        assert_eq!(g[0], d(2026, 10, 26));
        assert_eq!(g[6], d(2026, 11, 1));
        assert_eq!(g[41], d(2026, 12, 6));
        // February 2028 (leap year) starts on a Tuesday.
        let g = month_grid(d(2028, 2, 1));
        assert_eq!(g[0], d(2028, 1, 31));
        assert!(g.contains(&d(2028, 2, 29)));
    }

    #[test]
    fn month_steps() {
        assert_eq!(shift_month(d(2026, 12, 31), true), d(2027, 1, 1));
        assert_eq!(shift_month(d(2026, 1, 15), false), d(2025, 12, 1));
        assert_eq!(shift_day_by_month(d(2026, 1, 31), true), d(2026, 2, 28));
    }
}
