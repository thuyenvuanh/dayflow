//! `VTIMEZONE` generated from `chrono-tz` (ICS-5).
//!
//! Only transitions in `[year - 1, year + 10]` are written, each as its own
//! `STANDARD` / `DAYLIGHT` observance without `RRULE` (valid per RFC 5545 and
//! simple to verify). A zone without transitions in that window (for example
//! `Asia/Ho_Chi_Minh`) gets a single `STANDARD` observance from 1970. A zone
//! with transitions also starts with such an observance (offset in effect
//! before the first transition), so times before the window still resolve.

use chrono::{DateTime, Datelike, NaiveDate, NaiveDateTime, TimeDelta, TimeZone, Utc};
use chrono_tz::{OffsetComponents, OffsetName, Tz};

use crate::document::{Component, LineEnding, Property};

/// `VTIMEZONE` for `tz`, valid around `now`.
pub fn vtimezone(tz: Tz, now: DateTime<Utc>, le: LineEnding) -> Component {
    let year = now.year();
    let from =
        NaiveDate::from_ymd_opt(year - 1, 1, 1).map_or(now, |d| d.and_time(midnight()).and_utc());
    let to = NaiveDate::from_ymd_opt(year + 10, 12, 31)
        .map_or(now, |d| d.and_time(midnight()).and_utc());

    let mut vtz = Component::build("VTIMEZONE", le);
    vtz.push_property(Property::new("TZID", tz.name()));

    let transitions = transitions(tz, from, to);
    if transitions.is_empty() {
        let at = tz.offset_from_utc_datetime(&from.naive_utc());
        let off = total_offset(&at);
        vtz.push_component(observance(
            "STANDARD",
            "19700101T000000",
            off,
            off,
            at.abbreviation().unwrap_or_else(|| tz.name()),
            le,
        ));
    } else {
        let first = &transitions[0];
        let at = tz.offset_from_utc_datetime(&from.naive_utc());
        vtz.push_component(observance(
            "STANDARD",
            "19700101T000000",
            first.from,
            first.from,
            at.abbreviation().unwrap_or_else(|| tz.name()),
            le,
        ));
        for t in transitions {
            let kind = if t.dst { "DAYLIGHT" } else { "STANDARD" };
            vtz.push_component(observance(
                kind,
                &fmt_local(t.local_from),
                t.from,
                t.to,
                &t.name,
                le,
            ));
        }
    }
    vtz
}

fn midnight() -> chrono::NaiveTime {
    chrono::NaiveTime::MIN
}

struct Transition {
    /// Wall time in the offset *before* the change.
    local_from: NaiveDateTime,
    from: TimeDelta,
    to: TimeDelta,
    dst: bool,
    name: String,
}

fn total_offset<O: OffsetComponents>(o: &O) -> TimeDelta {
    o.base_utc_offset() + o.dst_offset()
}

fn transitions(tz: Tz, from: DateTime<Utc>, to: DateTime<Utc>) -> Vec<Transition> {
    let at = |t: DateTime<Utc>| tz.offset_from_utc_datetime(&t.naive_utc());
    let mut out = Vec::new();
    let mut prev = from;
    let mut prev_off = total_offset(&at(prev));
    let step = TimeDelta::days(1);
    while prev < to {
        let next = prev + step;
        let off = total_offset(&at(next));
        if off != prev_off {
            // Bisect (prev, next] on whole minutes (transitions never fall between them).
            let (mut lo, mut hi) = (0_i64, 24 * 60);
            while hi - lo > 1 {
                let mid = (lo + hi) / 2;
                if total_offset(&at(prev + TimeDelta::minutes(mid))) == prev_off {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let hi = prev + TimeDelta::minutes(hi);
            let after = at(hi);
            out.push(Transition {
                local_from: (hi.naive_utc()) + prev_off,
                from: prev_off,
                to: off,
                dst: after.dst_offset() != TimeDelta::zero(),
                name: after.abbreviation().unwrap_or_else(|| tz.name()).to_owned(),
            });
            prev_off = off;
        }
        prev = next;
    }
    out
}

fn observance(
    kind: &str,
    dtstart: &str,
    from: TimeDelta,
    to: TimeDelta,
    name: &str,
    le: LineEnding,
) -> Component {
    let mut c = Component::build(kind, le);
    c.push_property(Property::new("DTSTART", dtstart));
    c.push_property(Property::new("TZNAME", name));
    c.push_property(Property::new("TZOFFSETFROM", &fmt_offset(from)));
    c.push_property(Property::new("TZOFFSETTO", &fmt_offset(to)));
    c
}

fn fmt_local(t: NaiveDateTime) -> String {
    t.format("%Y%m%dT%H%M%S").to_string()
}

/// `+0700`, `-0830`.
fn fmt_offset(d: TimeDelta) -> String {
    let secs = d.num_seconds();
    let sign = if secs < 0 { '-' } else { '+' };
    let secs = secs.abs();
    let (h, m, s) = (secs / 3600, secs % 3600 / 60, secs % 60);
    if s == 0 {
        format!("{sign}{h:02}{m:02}")
    } else {
        format!("{sign}{h:02}{m:02}{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Document;
    use crate::tz::resolve_tzid;
    use chrono_tz::{Asia::Bangkok, Asia::Ho_Chi_Minh, Europe::Berlin};
    use dayflow_core::TzRef;

    fn now() -> DateTime<Utc> {
        NaiveDate::from_ymd_opt(2026, 12, 7)
            .and_then(|d| d.and_hms_opt(3, 0, 0))
            .expect("time")
            .and_utc()
    }

    fn render(c: Component) -> String {
        let mut cal = Component::build("VCALENDAR", LineEnding::CrLf);
        cal.push_component(c);
        let doc = Document {
            prefix: vec![],
            root: cal,
            suffix: vec![],
            line_ending: LineEnding::CrLf,
        };
        String::from_utf8(doc.to_bytes()).expect("utf8")
    }

    #[test]
    fn no_dst_zone_is_one_standard() {
        let s = render(vtimezone(Ho_Chi_Minh, now(), LineEnding::CrLf));
        assert_eq!(s.matches("BEGIN:STANDARD").count(), 1, "{s}");
        assert!(!s.contains("DAYLIGHT"));
        assert!(s.contains("TZID:Asia/Ho_Chi_Minh\r\n"));
        assert!(s.contains("TZOFFSETFROM:+0700\r\nTZOFFSETTO:+0700\r\n"));
        assert!(s.contains("DTSTART:19700101T000000\r\n"));
    }

    #[test]
    fn bangkok_has_the_same_offset() {
        let s = render(vtimezone(Bangkok, now(), LineEnding::CrLf));
        assert!(s.contains("TZID:Asia/Bangkok\r\n"));
        assert!(s.contains("TZOFFSETTO:+0700\r\n"));
    }

    #[test]
    fn berlin_has_both_sides_of_each_dst_change() {
        let s = render(vtimezone(Berlin, now(), LineEnding::CrLf));
        // 2026 spring forward: last Sunday of March, 02:00 CET -> 03:00 CEST.
        assert!(
            s.contains(
                "BEGIN:DAYLIGHT\r\nDTSTART:20260329T020000\r\nTZNAME:CEST\r\nTZOFFSETFROM:+0100\r\nTZOFFSETTO:+0200\r\nEND:DAYLIGHT"
            ),
            "{s}"
        );
        // 2026 fall back: last Sunday of October, 03:00 CEST -> 02:00 CET.
        assert!(
            s.contains(
                "BEGIN:STANDARD\r\nDTSTART:20261025T030000\r\nTZNAME:CET\r\nTZOFFSETFROM:+0200\r\nTZOFFSETTO:+0100\r\nEND:STANDARD"
            ),
            "{s}"
        );
        // Window is year-1 .. year+10: 12 years x 2 changes.
        assert_eq!(s.matches("BEGIN:DAYLIGHT").count(), 12);
        // + the leading observance from 1970.
        assert_eq!(s.matches("BEGIN:STANDARD").count(), 13);
    }

    #[test]
    fn dst_zone_starts_with_the_offset_before_the_window() {
        let s = render(vtimezone(Berlin, now(), LineEnding::CrLf));
        let lead = "BEGIN:STANDARD\r\nDTSTART:19700101T000000\r\nTZNAME:CET\r\n\
                    TZOFFSETFROM:+0100\r\nTZOFFSETTO:+0100\r\nEND:STANDARD";
        assert!(s.contains(lead), "{s}");
        // It is the first observance.
        let first = s.find("BEGIN:STANDARD").expect("standard");
        assert!(s.find("BEGIN:DAYLIGHT").is_some_and(|d| d > first));
        assert!(s[first..].starts_with(lead));
    }

    #[test]
    fn generated_vtimezone_resolves_back_to_the_same_zone() {
        // A calendar carrying only the VTIMEZONE: no-DST zone resolves to a fixed offset.
        let s = render(vtimezone(Ho_Chi_Minh, now(), LineEnding::CrLf));
        let doc = Document::parse(s.as_bytes()).expect("re-parses");
        assert_eq!(
            resolve_tzid("Asia/Ho_Chi_Minh", &doc.root),
            Some(TzRef::Iana(Ho_Chi_Minh))
        );
        assert_eq!(s.as_bytes(), doc.to_bytes());
    }

    #[test]
    fn offsets_format() {
        assert_eq!(fmt_offset(TimeDelta::hours(7)), "+0700");
        assert_eq!(fmt_offset(-TimeDelta::minutes(570)), "-0930");
        assert_eq!(fmt_offset(TimeDelta::zero()), "+0000");
    }
}
