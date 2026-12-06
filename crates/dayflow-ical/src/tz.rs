//! TZID -> [`TzRef`].

use chrono::FixedOffset;
use chrono_tz::Tz;
use dayflow_core::TzRef;

use crate::document::Component;

/// Resolve a TZID using, in order: an IANA name, an IANA name behind a
/// `/vendor/version/` prefix, then a fixed-offset `VTIMEZONE` of `calendar`.
/// `None` when nothing matches (the caller treats it as floating and warns).
pub fn resolve_tzid(tzid: &str, calendar: &Component) -> Option<TzRef> {
    if let Ok(tz) = tzid.parse::<Tz>() {
        return Some(TzRef::Iana(tz));
    }
    if tzid.starts_with('/') {
        // "/mozilla.org/20070129_1/Asia/Ho_Chi_Minh": try the tail after each '/'.
        for (i, _) in tzid.match_indices('/') {
            if let Ok(tz) = tzid[i + 1..].parse::<Tz>() {
                return Some(TzRef::Iana(tz));
            }
        }
    }
    fixed_from_vtimezone(tzid, calendar).map(TzRef::Fixed)
}

fn fixed_from_vtimezone(tzid: &str, calendar: &Component) -> Option<FixedOffset> {
    let vtz = calendar
        .components_named("VTIMEZONE")
        .find(|c| c.property("TZID").is_some_and(|p| p.value().trim() == tzid))?;
    let mut offset: Option<FixedOffset> = None;
    for sub in vtz
        .components_named("STANDARD")
        .chain(vtz.components_named("DAYLIGHT"))
    {
        let this = parse_utc_offset(sub.property("TZOFFSETTO")?.value())?;
        match offset {
            Some(o) if o != this => return None,
            _ => offset = Some(this),
        }
    }
    offset
}

/// `+0700`, `-0830`, `+073015`.
fn parse_utc_offset(s: &str) -> Option<FixedOffset> {
    let s = s.trim();
    if !s.is_ascii() || !(s.len() == 5 || s.len() == 7) {
        return None;
    }
    let sign = match s.as_bytes()[0] {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let num = |r: std::ops::Range<usize>| -> Option<i32> {
        let t = &s[r];
        if t.bytes().all(|b| b.is_ascii_digit()) {
            t.parse().ok()
        } else {
            None
        }
    };
    let secs = num(1..3)? * 3600 + num(3..5)? * 60 + if s.len() == 7 { num(5..7)? } else { 0 };
    FixedOffset::east_opt(sign * secs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Document;

    fn cal(vtimezone: &str) -> Document {
        Document::parse(format!("BEGIN:VCALENDAR\r\n{vtimezone}END:VCALENDAR\r\n").as_bytes())
            .expect("parses")
    }

    #[test]
    fn iana_and_mozilla_prefix() {
        let d = cal("");
        let want = Some(TzRef::Iana(chrono_tz::Asia::Ho_Chi_Minh));
        assert_eq!(resolve_tzid("Asia/Ho_Chi_Minh", &d.root), want);
        assert_eq!(
            resolve_tzid("/mozilla.org/20070129_1/Asia/Ho_Chi_Minh", &d.root),
            want
        );
        assert_eq!(
            resolve_tzid("/citadel.org/20190914_1/Europe/Berlin", &d.root),
            Some(TzRef::Iana(chrono_tz::Europe::Berlin))
        );
    }

    #[test]
    fn fixed_vtimezone() {
        let d = cal(
            "BEGIN:VTIMEZONE\r\nTZID:Custom/Zone\r\nBEGIN:STANDARD\r\nTZOFFSETTO:+0530\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\n",
        );
        assert_eq!(
            resolve_tzid("Custom/Zone", &d.root),
            FixedOffset::east_opt(19_800).map(TzRef::Fixed)
        );
    }

    #[test]
    fn varying_vtimezone_is_unknown() {
        let d = cal(
            "BEGIN:VTIMEZONE\r\nTZID:Custom/Dst\r\nBEGIN:STANDARD\r\nTZOFFSETTO:+0100\r\nEND:STANDARD\r\nBEGIN:DAYLIGHT\r\nTZOFFSETTO:+0200\r\nEND:DAYLIGHT\r\nEND:VTIMEZONE\r\n",
        );
        assert_eq!(resolve_tzid("Custom/Dst", &d.root), None);
        assert_eq!(resolve_tzid("SE Asia Standard Time", &d.root), None);
    }

    #[test]
    fn offsets() {
        assert_eq!(parse_utc_offset("-0830"), FixedOffset::east_opt(-30_600));
        assert_eq!(parse_utc_offset("+073015"), FixedOffset::east_opt(27_015));
        assert_eq!(parse_utc_offset("0700"), None);
        assert_eq!(parse_utc_offset("+07"), None);
    }
}
