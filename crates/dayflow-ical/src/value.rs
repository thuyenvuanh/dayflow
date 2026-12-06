//! Value-level helpers: TEXT escaping, DATE / DATE-TIME and DURATION.

use chrono::{NaiveDate, NaiveDateTime, TimeDelta};

/// Undo RFC 5545 TEXT escaping: `\n` `\N` become a newline, `\\` `\;` `\,`
/// lose the backslash. Unknown escapes are kept as written.
pub fn unescape_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n' | 'N') => out.push('\n'),
            Some(e @ ('\\' | ';' | ',')) => out.push(e),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// Escape for a TEXT value. `\r` is dropped; a newline becomes `\n`.
pub fn escape_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            ';' => out.push_str("\\;"),
            ',' => out.push_str("\\,"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            c => out.push(c),
        }
    }
    out
}

fn digits(s: &str) -> Option<u32> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// `YYYYMMDD`.
pub fn parse_date(s: &str) -> Option<NaiveDate> {
    let s = s.trim();
    if s.len() != 8 || !s.is_ascii() {
        return None;
    }
    NaiveDate::from_ymd_opt(
        i32::try_from(digits(&s[0..4])?).ok()?,
        digits(&s[4..6])?,
        digits(&s[6..8])?,
    )
}

/// `YYYYMMDDTHHMMSS` with an optional trailing `Z`. Returns the local value and
/// whether it was marked UTC.
pub fn parse_datetime(s: &str) -> Option<(NaiveDateTime, bool)> {
    let s = s.trim();
    let (body, utc) = match s.strip_suffix(['Z', 'z']) {
        Some(b) => (b, true),
        None => (s, false),
    };
    if body.len() != 15 || !body.is_ascii() || body.as_bytes()[8] != b'T' {
        return None;
    }
    let date = parse_date(&body[..8])?;
    let t = date.and_hms_opt(
        digits(&body[9..11])?,
        digits(&body[11..13])?,
        digits(&body[13..15])?,
    )?;
    Some((t, utc))
}

/// `[+-]P[nW]` or `[+-]P[nD][T[nH][nM][nS]]`.
pub fn parse_duration(s: &str) -> Option<TimeDelta> {
    let s = s.trim();
    let (neg, s) = match s.as_bytes().first()? {
        b'-' => (true, &s[1..]),
        b'+' => (false, &s[1..]),
        _ => (false, s),
    };
    let s = s.strip_prefix(['P', 'p'])?;
    if !s.is_ascii() || s.is_empty() {
        return None;
    }

    let mut secs: i64 = 0;
    let mut num = String::new();
    let mut in_time = false;
    let mut seen_any = false;
    let mut last_rank = 0; // enforces D < H < M < S order
    for c in s.chars() {
        match c {
            '0'..='9' => num.push(c),
            'T' | 't' if !in_time && num.is_empty() => in_time = true,
            'W' | 'w' | 'D' | 'd' | 'H' | 'h' | 'M' | 'm' | 'S' | 's' => {
                if num.is_empty() || num.len() > 9 {
                    return None;
                }
                let n: i64 = num.parse().ok()?;
                num.clear();
                let (rank, unit) = match (c.to_ascii_uppercase(), in_time) {
                    ('W', false) => (1, 7 * 86_400),
                    ('D', false) => (2, 86_400),
                    ('H', true) => (3, 3_600),
                    ('M', true) => (4, 60),
                    ('S', true) => (5, 1),
                    _ => return None,
                };
                if rank <= last_rank {
                    return None;
                }
                last_rank = rank;
                secs = secs.checked_add(n.checked_mul(unit)?)?;
                seen_any = true;
            }
            _ => return None,
        }
    }
    if !num.is_empty() || !seen_any || s.ends_with(['T', 't']) {
        return None;
    }
    // Weeks may not be combined with other units.
    if s.contains(['W', 'w']) && last_rank != 1 {
        return None;
    }
    TimeDelta::try_seconds(if neg { -secs } else { secs })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_round_trip() {
        for s in [
            "plain",
            "a,b;c",
            "back\\slash",
            "two\nlines",
            "",
            "tiếng Việt, có dấu;",
        ] {
            assert_eq!(unescape_text(&escape_text(s)), s);
        }
    }

    #[test]
    fn text_unescape_forms() {
        assert_eq!(unescape_text("a\\nb\\Nc\\\\d\\;e\\,f"), "a\nb\nc\\d;e,f");
        assert_eq!(unescape_text("odd\\x"), "odd\\x");
        assert_eq!(unescape_text("end\\"), "end\\");
        assert_eq!(escape_text("a\r\nb"), "a\\nb");
    }

    #[test]
    fn dates() {
        assert_eq!(
            parse_date("20261225"),
            NaiveDate::from_ymd_opt(2026, 12, 25)
        );
        assert_eq!(parse_date("2026-12-25"), None);
        assert_eq!(parse_date("20261325"), None);
        assert_eq!(parse_date("2026122é"), None);
    }

    #[test]
    fn datetimes() {
        let (t, utc) = parse_datetime("20260907T090000").expect("local");
        assert_eq!(t.to_string(), "2026-09-07 09:00:00");
        assert!(!utc);
        assert!(parse_datetime("20260907T090000Z").expect("utc").1);
        assert_eq!(parse_datetime("20260907 090000"), None);
        assert_eq!(parse_datetime("20260907T250000"), None);
        assert_eq!(parse_datetime("20260907"), None);
    }

    #[test]
    fn durations_valid() {
        let secs = |s| parse_duration(s).map(|d| d.num_seconds());
        assert_eq!(secs("PT1H"), Some(3600));
        assert_eq!(secs("PT1H30M"), Some(5400));
        assert_eq!(secs("-PT15M"), Some(-900));
        assert_eq!(secs("PT0S"), Some(0));
        assert_eq!(secs("-P1D"), Some(-86_400));
        assert_eq!(secs("P1W"), Some(604_800));
        assert_eq!(secs("P1DT2H"), Some(93_600));
        assert_eq!(secs("+PT30S"), Some(30));
    }

    #[test]
    fn durations_invalid() {
        for s in [
            "",
            "P",
            "PT",
            "1H",
            "PT1",
            "P1H",
            "PT1D",
            "P1W1D",
            "PT1M1H",
            "P1DT",
            "PTH",
            "P-1D",
            "PT99999999999H",
            "PT1Hé",
        ] {
            assert_eq!(parse_duration(s), None, "{s}");
        }
    }
}
