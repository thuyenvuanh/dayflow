//! REC-1: recurrence expansion, driven through the real parser.

use chrono::{DateTime, NaiveDate, TimeZone, Utc};
use chrono_tz::{Asia::Ho_Chi_Minh, Europe::Berlin, Tz};
use dayflow_core::recur::{Expansion, expand};
use dayflow_core::{EventResource, EventTime};
use dayflow_ical::parse_resource;
use url::Url;

fn parse(ics: &str) -> EventResource {
    let cal = Url::parse("https://example.invalid/dav/cal/").expect("url");
    let href = cal.join("e.ics").expect("url");
    parse_resource(ics, cal, href, None)
        .expect("parse")
        .expect("has VEVENT")
}

fn wrap(events: &str) -> String {
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Example//Test//EN\r\n{events}END:VCALENDAR\r\n"
    )
    .replace("\n\n", "\n")
}

fn fixture(name: &str) -> EventResource {
    let path = format!("{}/tests/fixtures/{name}.ics", env!("CARGO_MANIFEST_DIR"));
    parse(&std::fs::read_to_string(path).expect("fixture"))
}

fn utc(y: i32, m: u32, d: u32, h: u32, mi: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(y, m, d, h, mi, 0)
        .single()
        .expect("utc")
}

fn day(y: i32, m: u32, d: u32) -> DateTime<Utc> {
    utc(y, m, d, 0, 0)
}

fn run(res: &EventResource, from: DateTime<Utc>, to: DateTime<Utc>, tz: &Tz) -> Expansion {
    expand(res, (from, to), tz)
}

/// Sorted start instants of all occurrences.
fn starts(e: &Expansion, tz: &Tz) -> Vec<DateTime<Utc>> {
    let mut v: Vec<_> = e
        .occurrences
        .iter()
        .map(|o| match &o.start {
            EventTime::Date(d) => tz
                .from_local_datetime(&d.and_hms_opt(0, 0, 0).expect("t"))
                .earliest()
                .expect("midnight")
                .with_timezone(&Utc),
            t => t.to_utc(tz).expect("instant"),
        })
        .collect();
    v.sort();
    v
}

#[test]
fn work_week_gives_five() {
    let r = fixture("apple-recurring");
    // Week of 2026-09-21..28: no exdates or overrides there. Mon-Fri 09:00 +07 = 02:00 UTC.
    let e = run(&r, day(2026, 9, 20), day(2026, 9, 27), &Ho_Chi_Minh);
    let want: Vec<_> = (21..=25).map(|d| utc(2026, 9, d, 2, 0)).collect();
    assert_eq!(starts(&e, &Ho_Chi_Minh), want);
    assert!(e.warnings.is_empty(), "{:?}", e.warnings);
}

#[test]
fn exdates_override_and_until_in_apple_fixture() {
    let r = fixture("apple-recurring");
    // First week: 07 (Mon) kept; 08-11 and 14 excluded.
    let e = run(&r, day(2026, 9, 6), day(2026, 9, 13), &Ho_Chi_Minh);
    assert_eq!(starts(&e, &Ho_Chi_Minh), vec![utc(2026, 9, 7, 2, 0)]);
    // Override moves Tue 15th 09:00 -> 10:00.
    let e = run(&r, day(2026, 9, 14), day(2026, 9, 20), &Ho_Chi_Minh);
    let s = starts(&e, &Ho_Chi_Minh);
    assert_eq!(s.len(), 4, "Tue-Fri; Mon 14th is an EXDATE");
    assert!(s.contains(&utc(2026, 9, 15, 3, 0)), "moved to 10:00");
    assert!(!s.contains(&utc(2026, 9, 15, 2, 0)));
    let moved = e
        .occurrences
        .iter()
        .find(|o| o.is_override)
        .expect("override");
    assert_eq!(
        r.data_of(moved).expect("data").summary,
        "Team standup (moved)"
    );
    // UNTIL=20261127T165959Z = 23:59:59 +07 on the 27th: the 27th is the last.
    let e = run(&r, day(2026, 11, 23), day(2026, 12, 7), &Ho_Chi_Minh);
    assert_eq!(
        starts(&e, &Ho_Chi_Minh).last(),
        Some(&utc(2026, 11, 27, 2, 0))
    );
    assert_eq!(starts(&e, &Ho_Chi_Minh).len(), 5);
}

#[test]
fn wall_clock_survives_dst() {
    let r = parse(&wrap(
        "BEGIN:VEVENT\nUID:a\nDTSTAMP:20260101T000000Z\nSUMMARY:Sync\n\
         DTSTART;TZID=Europe/Berlin:20260323T090000\nDTEND;TZID=Europe/Berlin:20260323T100000\n\
         RRULE:FREQ=WEEKLY;COUNT=40\nEND:VEVENT\n",
    ));
    // Berlin DST starts 2026-03-29, ends 2026-10-25.
    let e = run(&r, day(2026, 3, 22), day(2026, 4, 6), &Berlin);
    assert_eq!(
        starts(&e, &Berlin),
        vec![utc(2026, 3, 23, 8, 0), utc(2026, 3, 30, 7, 0)]
    );
    let e = run(&r, day(2026, 10, 18), day(2026, 10, 29), &Berlin);
    assert_eq!(
        starts(&e, &Berlin),
        vec![utc(2026, 10, 19, 7, 0), utc(2026, 10, 26, 8, 0)]
    );
    // Length stays one hour.
    let o = &e.occurrences[0];
    let (s, en) = (
        o.start.to_utc(&Berlin).expect("s"),
        o.end.to_utc(&Berlin).expect("e"),
    );
    assert_eq!((en - s).num_minutes(), 60);
}

#[test]
fn dst_gap_and_repeat() {
    let r = parse(&wrap(
        "BEGIN:VEVENT\nUID:b\nDTSTAMP:20260101T000000Z\nSUMMARY:Night\n\
         DTSTART;TZID=Europe/Berlin:20260328T023000\nDTEND;TZID=Europe/Berlin:20260328T033000\n\
         RRULE:FREQ=DAILY;COUNT=2\nEND:VEVENT\n",
    ));
    // 29 Mar 02:30 does not exist: uses the offset before the gap (+1) -> 01:30 UTC.
    let e = run(&r, day(2026, 3, 27), day(2026, 3, 31), &Berlin);
    assert_eq!(
        starts(&e, &Berlin),
        vec![utc(2026, 3, 28, 1, 30), utc(2026, 3, 29, 1, 30)]
    );
    let r = parse(&wrap(
        "BEGIN:VEVENT\nUID:c\nDTSTAMP:20260101T000000Z\nSUMMARY:Night\n\
         DTSTART;TZID=Europe/Berlin:20261024T023000\nDTEND;TZID=Europe/Berlin:20261024T033000\n\
         RRULE:FREQ=DAILY;COUNT=2\nEND:VEVENT\n",
    ));
    // 25 Oct 02:30 happens twice: the earlier (CEST, +2) -> 00:30 UTC.
    let e = run(&r, day(2026, 10, 23), day(2026, 10, 27), &Berlin);
    assert_eq!(
        starts(&e, &Berlin),
        vec![utc(2026, 10, 24, 0, 30), utc(2026, 10, 25, 0, 30)]
    );
}

#[test]
fn exdate_variants_and_rdate() {
    let r = fixture("exdate-comma");
    // Daily 18:00 +07 from 2026-10-05, COUNT=10; exdates 6th, 7th, 8th; RDATE 20th 10:00Z.
    let e = run(&r, day(2026, 10, 4), day(2026, 10, 31), &Ho_Chi_Minh);
    let want: Vec<_> = [5, 9, 10, 11, 12, 13, 14]
        .iter()
        .map(|d| utc(2026, 10, *d, 11, 0))
        .collect();
    // RDATE;VALUE=PERIOD is ignored by the mapper (with a warning).
    assert_eq!(starts(&e, &Ho_Chi_Minh), want);

    let r = parse(&wrap(
        "BEGIN:VEVENT\nUID:rd\nDTSTAMP:20260101T000000Z\nSUMMARY:X\n\
         DTSTART;TZID=Asia/Ho_Chi_Minh:20261005T180000\nDTEND;TZID=Asia/Ho_Chi_Minh:20261005T190000\n\
         RRULE:FREQ=WEEKLY;COUNT=1\nRDATE;TZID=Asia/Ho_Chi_Minh:20261020T100000\nEND:VEVENT\n",
    ));
    let e = run(&r, day(2026, 10, 4), day(2026, 10, 31), &Ho_Chi_Minh);
    assert_eq!(
        starts(&e, &Ho_Chi_Minh),
        vec![utc(2026, 10, 5, 11, 0), utc(2026, 10, 20, 3, 0)]
    );

    // EXDATE in UTC against a zoned DTSTART (11:00Z == 18:00 +07).
    let r = parse(&wrap(
        "BEGIN:VEVENT\nUID:d\nDTSTAMP:20260101T000000Z\nSUMMARY:X\n\
         DTSTART;TZID=Asia/Ho_Chi_Minh:20261005T180000\nDTEND;TZID=Asia/Ho_Chi_Minh:20261005T190000\n\
         RRULE:FREQ=DAILY;COUNT=3\nEXDATE:20261006T110000Z\nEND:VEVENT\n",
    ));
    let e = run(&r, day(2026, 10, 4), day(2026, 10, 10), &Ho_Chi_Minh);
    assert_eq!(
        starts(&e, &Ho_Chi_Minh),
        vec![utc(2026, 10, 5, 11, 0), utc(2026, 10, 7, 11, 0)]
    );
}

#[test]
fn overrides_moved_in_cancelled_and_dtstart_off_rule() {
    // Slot on 14 Sep (outside week 21-27) moved to 22 Sep; slot on 23 Sep cancelled.
    let r = parse(&wrap(
        "BEGIN:VEVENT\nUID:e\nDTSTAMP:20260101T000000Z\nSUMMARY:M\n\
         DTSTART;TZID=Asia/Ho_Chi_Minh:20260907T090000\nDTEND;TZID=Asia/Ho_Chi_Minh:20260907T100000\n\
         RRULE:FREQ=WEEKLY;COUNT=10\nEND:VEVENT\n\
         BEGIN:VEVENT\nUID:e\nDTSTAMP:20260101T000000Z\nSUMMARY:Moved\n\
         RECURRENCE-ID;TZID=Asia/Ho_Chi_Minh:20260914T090000\n\
         DTSTART;TZID=Asia/Ho_Chi_Minh:20260922T150000\nDTEND;TZID=Asia/Ho_Chi_Minh:20260922T160000\nEND:VEVENT\n\
         BEGIN:VEVENT\nUID:e\nDTSTAMP:20260101T000000Z\nSUMMARY:Gone\nSTATUS:CANCELLED\n\
         RECURRENCE-ID;TZID=Asia/Ho_Chi_Minh:20260928T090000\n\
         DTSTART;TZID=Asia/Ho_Chi_Minh:20260928T090000\nDTEND;TZID=Asia/Ho_Chi_Minh:20260928T100000\nEND:VEVENT\n",
    ));
    let e = run(&r, day(2026, 9, 21), day(2026, 9, 28), &Ho_Chi_Minh);
    assert_eq!(
        starts(&e, &Ho_Chi_Minh),
        vec![utc(2026, 9, 21, 2, 0), utc(2026, 9, 22, 8, 0)]
    );
    let e = run(&r, day(2026, 9, 28), day(2026, 10, 5), &Ho_Chi_Minh);
    assert!(
        e.occurrences.is_empty(),
        "cancelled override removes the slot"
    );

    // DTSTART that does not match BYDAY is still the first occurrence.
    let r = parse(&wrap(
        "BEGIN:VEVENT\nUID:f\nDTSTAMP:20260101T000000Z\nSUMMARY:Off\n\
         DTSTART;TZID=Asia/Ho_Chi_Minh:20260908T090000\nDTEND;TZID=Asia/Ho_Chi_Minh:20260908T100000\n\
         RRULE:FREQ=WEEKLY;BYDAY=MO;COUNT=2\nEND:VEVENT\n",
    ));
    let e = run(&r, day(2026, 9, 1), day(2026, 9, 30), &Ho_Chi_Minh);
    assert_eq!(
        starts(&e, &Ho_Chi_Minh).first(),
        Some(&utc(2026, 9, 8, 2, 0))
    );
}

#[test]
fn count_until_all_day_floating_utc() {
    let tz = Ho_Chi_Minh;
    // UNTIL as a date, all-day daily.
    let r = parse(&wrap(
        "BEGIN:VEVENT\nUID:g\nDTSTAMP:20260101T000000Z\nSUMMARY:Trip\n\
         DTSTART;VALUE=DATE:20261201\nDTEND;VALUE=DATE:20261202\nRRULE:FREQ=DAILY;UNTIL=20261203\nEND:VEVENT\n",
    ));
    let e = run(&r, day(2026, 11, 28), day(2026, 12, 20), &tz);
    let dates: Vec<NaiveDate> = e
        .occurrences
        .iter()
        .filter_map(|o| match o.start {
            EventTime::Date(d) => Some(d),
            _ => None,
        })
        .collect();
    assert_eq!(dates.len(), 3);

    // Floating, read in the PC zone.
    let r = parse(&wrap(
        "BEGIN:VEVENT\nUID:h\nDTSTAMP:20260101T000000Z\nSUMMARY:F\n\
         DTSTART:20261201T080000\nDTEND:20261201T090000\nRRULE:FREQ=DAILY;COUNT=2\nEND:VEVENT\n",
    ));
    let e = run(&r, day(2026, 11, 30), day(2026, 12, 5), &tz);
    assert_eq!(
        starts(&e, &tz),
        vec![utc(2026, 12, 1, 1, 0), utc(2026, 12, 2, 1, 0)]
    );

    // UTC DTSTART with UTC UNTIL.
    let r = parse(&wrap(
        "BEGIN:VEVENT\nUID:i\nDTSTAMP:20260101T000000Z\nSUMMARY:U\n\
         DTSTART:20261201T010000Z\nDTEND:20261201T020000Z\nRRULE:FREQ=DAILY;UNTIL=20261203T010000Z\nEND:VEVENT\n",
    ));
    let e = run(&r, day(2026, 11, 30), day(2026, 12, 10), &tz);
    assert_eq!(e.occurrences.len(), 3);
}

#[test]
fn rule_shapes() {
    let tz = Ho_Chi_Minh;
    // Last Sunday monthly and BYSETPOS.
    let r = parse(&wrap(
        "BEGIN:VEVENT\nUID:j\nDTSTAMP:20260101T000000Z\nSUMMARY:L\n\
         DTSTART;TZID=Asia/Ho_Chi_Minh:20261025T100000\nDTEND;TZID=Asia/Ho_Chi_Minh:20261025T110000\n\
         RRULE:FREQ=MONTHLY;BYDAY=-1SU\nEND:VEVENT\n",
    ));
    let e = run(&r, day(2026, 11, 1), day(2027, 1, 1), &tz);
    assert_eq!(
        starts(&e, &tz),
        vec![utc(2026, 11, 29, 3, 0), utc(2026, 12, 27, 3, 0)]
    );
    let r = parse(&wrap(
        "BEGIN:VEVENT\nUID:k\nDTSTAMP:20260101T000000Z\nSUMMARY:L\n\
         DTSTART;TZID=Asia/Ho_Chi_Minh:20261001T100000\nDTEND;TZID=Asia/Ho_Chi_Minh:20261001T110000\n\
         RRULE:FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1\nEND:VEVENT\n",
    ));
    let e = run(&r, day(2026, 11, 1), day(2026, 12, 5), &tz);
    // Last weekday of Nov = Mon 30th.
    assert_eq!(starts(&e, &tz), vec![utc(2026, 11, 30, 3, 0)]);
}

#[test]
fn broken_rrule_shows_dtstart_with_warning() {
    let r = parse(&wrap(
        "BEGIN:VEVENT\nUID:l\nDTSTAMP:20260101T000000Z\nSUMMARY:B\n\
         DTSTART;TZID=Asia/Ho_Chi_Minh:20261201T100000\nDTEND;TZID=Asia/Ho_Chi_Minh:20261201T110000\n\
         RRULE:FREQ=SOMETIMES\nEND:VEVENT\n",
    ));
    let e = run(&r, day(2026, 11, 30), day(2026, 12, 8), &Ho_Chi_Minh);
    assert_eq!(starts(&e, &Ho_Chi_Minh), vec![utc(2026, 12, 1, 3, 0)]);
    assert_eq!(e.warnings.len(), 1);
}

#[test]
fn long_daily_series_is_fast_and_under_limit() {
    let r = parse(&wrap(
        "BEGIN:VEVENT\nUID:m\nDTSTAMP:20260101T000000Z\nSUMMARY:D\n\
         DTSTART;TZID=Asia/Ho_Chi_Minh:20150101T100000\nDTEND;TZID=Asia/Ho_Chi_Minh:20150101T110000\n\
         RRULE:FREQ=DAILY\nEND:VEVENT\n",
    ));
    let t = std::time::Instant::now();
    let e = run(&r, day(2026, 12, 7), day(2026, 12, 14), &Ho_Chi_Minh);
    assert_eq!(e.occurrences.len(), 7);
    assert!(e.warnings.is_empty(), "{:?}", e.warnings);
    // Debug builds are slow; the PRP target (10 ms) is for release.
    assert!(t.elapsed().as_millis() < 500, "{:?}", t.elapsed());
}

#[test]
fn non_recurring_and_range_edges() {
    let r = parse(&wrap(
        "BEGIN:VEVENT\nUID:n\nDTSTAMP:20260101T000000Z\nSUMMARY:One\n\
         DTSTART:20261207T100000Z\nDTEND:20261207T110000Z\nEND:VEVENT\n",
    ));
    let tz = Ho_Chi_Minh;
    assert_eq!(
        run(&r, utc(2026, 12, 7, 10, 59), utc(2026, 12, 8, 0, 0), &tz)
            .occurrences
            .len(),
        1
    );
    // End is exclusive on the other side: range starting exactly at event end.
    assert_eq!(
        run(&r, utc(2026, 12, 7, 11, 0), utc(2026, 12, 8, 0, 0), &tz)
            .occurrences
            .len(),
        0
    );
    assert_eq!(
        run(&r, utc(2026, 12, 7, 0, 0), utc(2026, 12, 7, 10, 0), &tz)
            .occurrences
            .len(),
        0
    );
}

#[test]
fn very_old_series_still_shows_this_week() {
    let tz = Ho_Chi_Minh;
    // 5000 daily slots are used up in 13.7 years; this one started 21 years ago.
    let daily = parse(&wrap(
        "BEGIN:VEVENT\nUID:o1\nDTSTAMP:20260101T000000Z\nSUMMARY:D\n\
         DTSTART;TZID=Asia/Ho_Chi_Minh:20050101T100000\nDTEND;TZID=Asia/Ho_Chi_Minh:20050101T110000\n\
         RRULE:FREQ=DAILY\nEND:VEVENT\n",
    ));
    let e = run(&daily, day(2026, 12, 7), day(2026, 12, 14), &tz);
    assert_eq!(e.occurrences.len(), 7);
    assert!(e.warnings.is_empty(), "{:?}", e.warnings);
    // Hourly from 2020: tens of thousands of slots before the window.
    let hourly = parse(&wrap(
        "BEGIN:VEVENT\nUID:o2\nDTSTAMP:20260101T000000Z\nSUMMARY:H\n\
         DTSTART;TZID=Asia/Ho_Chi_Minh:20200101T000000\nDTEND;TZID=Asia/Ho_Chi_Minh:20200101T003000\n\
         RRULE:FREQ=HOURLY\nEND:VEVENT\n",
    ));
    let e = run(&hourly, day(2026, 12, 7), utc(2026, 12, 8, 0, 0), &tz);
    assert_eq!(e.occurrences.len(), 24, "one day of hourly slots");
}

#[test]
fn rdate_in_another_zone_lands_on_the_right_instant() {
    let r = parse(&wrap(
        "BEGIN:VEVENT\nUID:rz\nDTSTAMP:20260101T000000Z\nSUMMARY:X\n\
         DTSTART;TZID=Europe/Berlin:20261207T090000\nDTEND;TZID=Europe/Berlin:20261207T100000\n\
         RRULE:FREQ=WEEKLY;COUNT=1\nRDATE:20261210T030000Z\nEND:VEVENT\n",
    ));
    let e = run(&r, day(2026, 12, 6), day(2026, 12, 14), &Berlin);
    assert_eq!(
        starts(&e, &Berlin),
        vec![utc(2026, 12, 7, 8, 0), utc(2026, 12, 10, 3, 0)]
    );
}

// ------------------------------------------------------- occurrence_data (V3)

mod occurrence_data {
    use super::*;
    use chrono::NaiveDateTime;
    use dayflow_core::OccKey;
    use dayflow_core::TzRef;
    use dayflow_core::change::{EditableFields, EventChange};

    fn hcm(d: u32, h: u32) -> EventTime {
        let local: NaiveDateTime = NaiveDate::from_ymd_opt(2026, 9, d)
            .and_then(|x| x.and_hms_opt(h, 0, 0))
            .expect("t");
        EventTime::Zoned {
            local,
            tzid: "Asia/Ho_Chi_Minh".into(),
            tz: TzRef::Iana(Ho_Chi_Minh),
        }
    }

    fn key(r: &EventResource, rid: Option<EventTime>) -> OccKey {
        OccKey {
            href: r.href.clone(),
            recurrence_id: rid,
        }
    }

    #[test]
    fn generated_slot_gets_its_own_time() {
        let r = fixture("apple-recurring");
        // Third generated occurrence: 07 kept, 08-11 excluded, 15 overridden: 16, 17.
        let d = r
            .occurrence_data(&key(&r, Some(hcm(17, 9))), &Ho_Chi_Minh)
            .expect("slot");
        assert_eq!(d.recurrence_id, Some(hcm(17, 9)));
        assert_eq!(d.start.to_utc(&Ho_Chi_Minh), Some(utc(2026, 9, 17, 2, 0)));
        assert_eq!(d.end.to_utc(&Ho_Chi_Minh), Some(utc(2026, 9, 17, 2, 30)));
        assert_eq!(d.rrule, None);
        assert!(d.exdates.is_empty());
        assert_eq!(d.summary, "Team standup");
        assert_eq!(d.alarms.len(), 1);
    }

    #[test]
    fn override_is_returned_as_is() {
        let r = fixture("apple-recurring");
        let d = r
            .occurrence_data(&key(&r, Some(hcm(15, 9))), &Ho_Chi_Minh)
            .expect("override");
        assert_eq!(d.summary, "Team standup (moved)");
        assert_eq!(d.start.to_utc(&Ho_Chi_Minh), Some(utc(2026, 9, 15, 3, 0)));
    }

    #[test]
    fn excluded_or_foreign_slots_are_none() {
        let r = fixture("apple-recurring");
        for rid in [hcm(8, 9), hcm(16, 10), hcm(12, 9)] {
            assert_eq!(r.occurrence_data(&key(&r, Some(rid)), &Ho_Chi_Minh), None);
        }
        // The master of a series is not an occurrence.
        assert_eq!(r.occurrence_data(&key(&r, None), &Ho_Chi_Minh), None);
    }

    #[test]
    fn plain_event_returns_its_master() {
        let r = fixture("apple-simple");
        let d = r
            .occurrence_data(&key(&r, None), &Ho_Chi_Minh)
            .expect("master");
        assert_eq!(Some(&d), r.master.as_ref());
    }

    #[test]
    fn title_only_edit_of_an_occurrence_has_no_timing() {
        let r = fixture("apple-recurring");
        let base = r
            .occurrence_data(&key(&r, Some(hcm(17, 9))), &Ho_Chi_Minh)
            .expect("slot");
        let mut f = EditableFields::from_data(&base, &Ho_Chi_Minh);
        f.summary = "Retro".into();
        let c = EventChange::diff(&base, &f, &Ho_Chi_Minh);
        assert_eq!(c.summary.as_deref(), Some("Retro"));
        assert_eq!(c.timing, None);
        assert_eq!(c.reminder, None);
    }
}
