//! ICS-5: new events and duplicates.

use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use chrono_tz::{Asia::Bangkok, Asia::Ho_Chi_Minh, Europe::Berlin, Tz};
use dayflow_core::change::{Target, Timing};
use dayflow_core::{EventResource, EventTime, TzRef};
use dayflow_ical::{Document, NewEvent, WriteCtx, duplicate, new_event, parse_resource};
use url::Url;

fn ctx(tz: Tz) -> WriteCtx {
    WriteCtx {
        now: DateTime::parse_from_rfc3339("2026-12-07T03:00:00Z")
            .expect("t")
            .to_utc(),
        local_tz: tz,
    }
}

fn utc(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s).expect("t").to_utc()
}

fn parse(body: &str) -> EventResource {
    let cal = Url::parse("https://example.invalid/cal/").expect("url");
    parse_resource(body, cal.clone(), cal, None)
        .expect("parses")
        .expect("event")
}

fn fixture(name: &str) -> Document {
    let path = format!("{}/tests/fixtures/{name}.ics", env!("CARGO_MANIFEST_DIR"));
    Document::parse(&std::fs::read(path).expect("read")).expect("parses")
}

fn input() -> NewEvent {
    NewEvent {
        summary: "Họp, kế hoạch; quý".into(),
        location: Some("Phòng 1".into()),
        description: Some("Dòng 1\nDòng 2".into()),
        timing: Timing::Timed {
            start: utc("2026-12-10T02:00:00Z"),
            end: utc("2026-12-10T03:00:00Z"),
        },
        travel: Some(TimeDelta::minutes(30)),
        reminder: Some(TimeDelta::minutes(15)),
    }
}

#[test]
fn new_timed_event_parses_back() {
    let r = new_event(&input(), &ctx(Ho_Chi_Minh));
    assert_eq!(r.file_name, format!("{}.ics", r.uid));
    assert_eq!(r.uid, r.uid.to_ascii_uppercase());
    assert_eq!(r.uid.len(), 36);

    let res = parse(&r.body);
    assert!(res.warnings.is_empty(), "{:?}", res.warnings);
    assert_eq!(res.uid, r.uid);
    let m = res.master.expect("master");
    assert_eq!(m.summary, "Họp, kế hoạch; quý");
    assert_eq!(m.location.as_deref(), Some("Phòng 1"));
    assert_eq!(m.description.as_deref(), Some("Dòng 1\nDòng 2"));
    assert_eq!(m.travel_time, Some(TimeDelta::minutes(30)));
    assert_eq!(m.sequence, 0);
    assert_eq!(m.start.to_utc(&Berlin), Some(utc("2026-12-10T02:00:00Z")));
    assert_eq!(m.end.to_utc(&Berlin), Some(utc("2026-12-10T03:00:00Z")));
    assert!(matches!(
        &m.start,
        EventTime::Zoned { tzid, tz: TzRef::Iana(z), local, .. }
            if tzid == "Asia/Ho_Chi_Minh" && *z == Ho_Chi_Minh
            && local.to_string() == "2026-12-10 09:00:00"
    ));
    assert_eq!(m.alarms.len(), 1);
    assert!(r.body.contains("PRODID:-//Dayflow//Dayflow "));
    assert!(r.body.contains("BEGIN:VTIMEZONE"));
}

#[test]
fn crlf_and_folding() {
    let mut i = input();
    i.description = Some("Rất dài ".repeat(60));
    let r = new_event(&i, &ctx(Ho_Chi_Minh));
    assert!(r.body.ends_with("END:VCALENDAR\r\n"));
    for line in r.body.split("\r\n") {
        assert!(line.len() <= 75, "too long: {line:?}");
        assert!(!line.contains('\n') && !line.contains('\r'));
    }
    // Text is trimmed on the way in.
    let want = i.description.as_deref().map(str::trim).map(str::to_owned);
    assert_eq!(parse(&r.body).master.expect("m").description, want);
    // Survives a parse/write round trip untouched.
    assert_eq!(
        Document::parse(r.body.as_bytes()).expect("p").to_bytes(),
        r.body.as_bytes()
    );
}

#[test]
fn all_day_has_no_vtimezone_and_inclusive_last_day() {
    let mut i = input();
    i.timing = Timing::AllDay {
        first: NaiveDate::from_ymd_opt(2026, 12, 24).expect("d"),
        last: NaiveDate::from_ymd_opt(2026, 12, 26).expect("d"),
    };
    i.travel = None;
    i.reminder = None;
    let r = new_event(&i, &ctx(Ho_Chi_Minh));
    assert!(!r.body.contains("VTIMEZONE"));
    assert!(r.body.contains("DTSTART;VALUE=DATE:20261224\r\n"));
    assert!(r.body.contains("DTEND;VALUE=DATE:20261227\r\n"));
    assert!(!r.body.contains("VALARM") && !r.body.contains("X-APPLE"));
}

#[test]
fn empty_optional_fields_are_left_out() {
    let mut i = input();
    i.summary = "  ".into();
    i.location = Some(String::new());
    i.description = None;
    i.reminder = None; // the alarm has its own DESCRIPTION
    let r = new_event(&i, &ctx(Ho_Chi_Minh));
    for name in ["SUMMARY", "LOCATION", "DESCRIPTION"] {
        assert!(!r.body.contains(&format!("{name}:")), "{name}");
    }
    assert_eq!(parse(&r.body).master.expect("m").summary, "");
}

#[test]
fn uids_are_unique() {
    let c = ctx(Ho_Chi_Minh);
    assert_ne!(new_event(&input(), &c).uid, new_event(&input(), &c).uid);
}

#[test]
fn vtimezone_for_each_pc_zone_resolves() {
    for tz in [Ho_Chi_Minh, Bangkok, Berlin] {
        let r = new_event(&input(), &ctx(tz));
        let m = parse(&r.body).master.expect("m");
        assert_eq!(
            m.start.to_utc(&Ho_Chi_Minh),
            Some(utc("2026-12-10T02:00:00Z")),
            "{tz}"
        );
        assert!(r.body.contains(&format!("TZID:{}\r\n", tz.name())));
        assert!(matches!(&m.start, EventTime::Zoned { tz: TzRef::Iana(z), .. } if *z == tz));
    }
}

#[test]
fn berlin_event_across_dst_keeps_wall_time() {
    // 2026-03-30 is after the spring change: 10:00 CEST = 08:00Z.
    let mut i = input();
    i.timing = Timing::Timed {
        start: utc("2026-03-30T08:00:00Z"),
        end: utc("2026-03-30T09:00:00Z"),
    };
    let r = new_event(&i, &ctx(Berlin));
    assert!(
        r.body
            .contains("DTSTART;TZID=Europe/Berlin:20260330T100000\r\n"),
        "{}",
        r.body
    );
}

// ---------------------------------------------------------------- duplicate

fn dup(name: &str, from: &Target, timing: Timing) -> (String, EventResource) {
    let r = duplicate(&fixture(name), from, timing, &ctx(Ho_Chi_Minh)).expect("duplicates");
    let res = parse(&r.body);
    assert_eq!(res.uid, r.uid);
    (r.body, res)
}

fn timed(a: &str, b: &str) -> Timing {
    Timing::Timed {
        start: utc(a),
        end: utc(b),
    }
}

#[test]
fn duplicate_keeps_content_lines_and_changes_identity() {
    let src = fixture("apple-full");
    let (body, res) = dup(
        "apple-full",
        &Target::Master,
        timed("2026-12-12T03:00:00Z", "2026-12-12T04:30:00Z"),
    );
    assert_ne!(res.uid, "44444444-5555-4666-8777-888888888888");
    assert!(!body.contains("44444444-5555-4666-8777-888888888888"));
    let m = res.master.expect("m");
    assert_eq!(m.summary, "Client visit");
    assert_eq!(m.sequence, 0);
    assert!(m.rrule.is_none());
    assert_eq!(m.travel_time, Some(TimeDelta::hours(1)));
    assert_eq!(
        m.location.as_deref(),
        Some("Example Office\n1 Example Street, Sample City")
    );
    assert_eq!(
        m.start.to_utc(&Ho_Chi_Minh),
        Some(utc("2026-12-12T03:00:00Z"))
    );
    assert_eq!(
        m.end.to_utc(&Ho_Chi_Minh),
        Some(utc("2026-12-12T04:30:00Z"))
    );

    // The folded map-pin line is byte-for-byte the same, and so is the VTIMEZONE.
    let src_bytes = String::from_utf8(src.to_bytes()).expect("utf8");
    let i = src_bytes.find("X-APPLE-STRUCTURED-LOCATION").expect("pin");
    let j = src_bytes.find("X-APPLE-TRAVEL-DURATION").expect("travel");
    assert!(body.contains(&src_bytes[i..j]));
    assert!(body.contains("BEGIN:VTIMEZONE\r\nTZID:Asia/Ho_Chi_Minh"));

    // Alarm UIDs are regenerated, the original ones are gone.
    assert!(!body.contains("AAAAAAAA-BBBB-4CCC-8DDD-EEEEEEEEEEEE"));
    assert!(!body.contains("BBBBBBBB-BBBB-4CCC-8DDD-EEEEEEEEEEEE"));
    assert_eq!(m.alarms.len(), 2);
}

#[test]
fn duplicate_of_a_series_is_a_single_event() {
    let (body, res) = dup(
        "apple-recurring",
        &Target::Master,
        timed("2026-12-14T02:00:00Z", "2026-12-14T02:30:00Z"),
    );
    for bad in ["RRULE", "EXDATE", "RECURRENCE-ID"] {
        assert!(!body.contains(bad), "{bad}");
    }
    assert!(res.overrides.is_empty());
    assert!(!res.is_recurring());
}

#[test]
fn duplicate_of_an_override_uses_the_override_content() {
    let rid = EventTime::Zoned {
        local: NaiveDate::from_ymd_opt(2026, 9, 15)
            .and_then(|d| d.and_hms_opt(9, 0, 0))
            .expect("t"),
        tzid: "Asia/Ho_Chi_Minh".into(),
        tz: TzRef::Iana(Ho_Chi_Minh),
    };
    let (body, res) = dup(
        "apple-recurring",
        &Target::Occurrence(rid),
        timed("2026-12-14T02:00:00Z", "2026-12-14T02:30:00Z"),
    );
    let m = res.master.expect("m");
    assert_eq!(m.summary, "Team standup (moved)");
    assert_eq!(m.travel_time, Some(TimeDelta::hours(1)));
    assert!(body.contains("X-APPLE-MAPKIT-HANDLE="));
    assert!(!body.contains("RECURRENCE-ID"));
}

#[test]
fn duplicate_drops_organizer_and_attendees() {
    let mut raw = String::from_utf8(fixture("apple-simple").to_bytes()).expect("utf8");
    raw = raw.replace(
        "SUMMARY:Dentist\r\n",
        "SUMMARY:Dentist\r\nORGANIZER;CN=Someone:mailto:a@example.invalid\r\nATTENDEE;CN=Other:mailto:b@example.invalid\r\n",
    );
    let doc = Document::parse(raw.as_bytes()).expect("parses");
    let r = duplicate(
        &doc,
        &Target::Master,
        timed("2026-12-12T03:00:00Z", "2026-12-12T04:00:00Z"),
        &ctx(Ho_Chi_Minh),
    )
    .expect("ok");
    assert!(!r.body.contains("ORGANIZER") && !r.body.contains("ATTENDEE"));
}

#[test]
fn duplicate_can_change_kind() {
    let (body, res) = dup(
        "apple-full",
        &Target::Master,
        Timing::AllDay {
            first: NaiveDate::from_ymd_opt(2026, 12, 20).expect("d"),
            last: NaiveDate::from_ymd_opt(2026, 12, 20).expect("d"),
        },
    );
    assert!(res.master.expect("m").start.is_all_day());
    assert!(body.contains("DTSTART;VALUE=DATE:20261220"));
}

#[test]
fn duplicate_without_event_is_an_error() {
    let doc = fixture("vtodo-only");
    assert!(
        duplicate(
            &doc,
            &Target::Master,
            timed("2026-12-12T03:00:00Z", "2026-12-12T04:00:00Z"),
            &ctx(Ho_Chi_Minh)
        )
        .is_err()
    );
}
