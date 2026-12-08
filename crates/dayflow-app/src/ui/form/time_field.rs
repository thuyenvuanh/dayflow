//! UI-6: the time field. Typed by hand, ↑/↓ step by 15 minutes.

use chrono::{NaiveTime, Timelike};

/// `9`, `09`, `930`, `0930`, `9:30`, `9.30`, `21h`, `21h30` -> 09:30 etc.
/// No rounding: `09:10` stays `09:10`.
pub fn parse_time(input: &str) -> Option<NaiveTime> {
    let s = input.trim().to_ascii_lowercase();
    if s.is_empty() {
        return None;
    }
    let (h, m) = if let Some((h, m)) = s.split_once([':', '.', 'h']) {
        let m = if m.is_empty() { "0" } else { m };
        (h, m)
    } else {
        if !s.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        match s.len() {
            1 | 2 => (s.as_str(), "0"),
            3 => (&s[..1], &s[1..]),
            4 => (&s[..2], &s[2..]),
            _ => return None,
        }
    };
    let digits = |x: &str| !x.is_empty() && x.len() <= 2 && x.chars().all(|c| c.is_ascii_digit());
    if !digits(h) || !digits(m) {
        return None;
    }
    NaiveTime::from_hms_opt(h.parse().ok()?, m.parse().ok()?, 0)
}

pub fn format_time(t: NaiveTime) -> String {
    t.format("%H:%M").to_string()
}

/// ↑ (`up`) / ↓: to the next / previous quarter hour, wrapping at midnight.
/// 09:10 ↑ 09:15, 09:10 ↓ 09:00, 09:15 ↑ 09:30.
pub fn step_time(t: NaiveTime, up: bool) -> NaiveTime {
    let mins = (t.hour() * 60 + t.minute()) as i32;
    let floor = mins - mins % 15;
    let next = if up {
        floor + 15
    } else if mins % 15 != 0 {
        floor
    } else {
        floor - 15
    };
    let next = next.rem_euclid(24 * 60) as u32;
    NaiveTime::from_hms_opt(next / 60, next % 60, 0).unwrap_or(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).expect("time")
    }

    #[test]
    fn accepted_forms() {
        for (s, want) in [
            ("9", t(9, 0)),
            ("09", t(9, 0)),
            ("930", t(9, 30)),
            ("0930", t(9, 30)),
            ("9:30", t(9, 30)),
            ("9.30", t(9, 30)),
            ("21h", t(21, 0)),
            ("21h30", t(21, 30)),
            ("21H30", t(21, 30)),
            (" 09:10 ", t(9, 10)),
            ("0:05", t(0, 5)),
            ("23:59", t(23, 59)),
        ] {
            assert_eq!(parse_time(s), Some(want), "{s}");
        }
    }

    #[test]
    fn rejected_forms() {
        for s in [
            "", "25:00", "9:75", "abc", "12345", "9:3x", ":30", "1:2:3", "-1",
        ] {
            assert_eq!(parse_time(s), None, "{s}");
        }
    }

    #[test]
    fn steps_by_quarter_hour_and_wraps() {
        assert_eq!(step_time(t(9, 10), true), t(9, 15));
        assert_eq!(step_time(t(9, 10), false), t(9, 0));
        assert_eq!(step_time(t(9, 15), true), t(9, 30));
        assert_eq!(step_time(t(9, 15), false), t(9, 0));
        assert_eq!(step_time(t(23, 45), true), t(0, 0));
        assert_eq!(step_time(t(23, 50), true), t(0, 0));
        assert_eq!(step_time(t(0, 0), false), t(23, 45));
    }

    #[test]
    fn formats_two_digits() {
        assert_eq!(format_time(t(9, 5)), "09:05");
    }
}
