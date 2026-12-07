//! ICS -> domain mapping against the fixtures.

use chrono::{NaiveDate, TimeDelta};
use dayflow_core::{AlarmAction, AlarmTrigger, EndSource, EventResource, EventTime, TzRef};
use dayflow_ical::{IcalError, MapError, ParseError, parse_resource};
use url::Url;

fn load(name: &str) -> Result<Option<EventResource>, IcalError> {
    let path = format!("{}/tests/fixtures/{name}.ics", env!("CARGO_MANIFEST_DIR"));
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    let cal = Url::parse("https://example.invalid/dav/cal/").expect("url");
    let href = cal.join(&format!("{name}.ics")).expect("url");
    parse_resource(&raw, cal, href, Some("\"etag\"".into()))
}

fn must(name: &str) -> EventResource {
    load(name)
        .unwrap_or_else(|e| panic!("{name}: {e}"))
        .unwrap_or_else(|| panic!("{name}: no VEVENT"))
}

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).expect("date")
}

#[test]
fn apple_recurring_master_and_override() {
    let r = must("apple-recurring");
    assert_eq!(r.uid, "11111111-2222-4333-8444-555555555555");
    assert_eq!(r.etag.as_deref(), Some("\"etag\""));
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    assert!(r.is_recurring());
    assert_eq!(r.single_occurrence(), None);

    let m = r.master.as_ref().expect("master");
    assert_eq!(m.summary, "Team standup");
    assert_eq!(
        m.rrule.as_deref(),
        Some("FREQ=WEEKLY;UNTIL=20261127T165959Z;BYDAY=MO,TU,WE,TH,FR")
    );
    assert_eq!(m.exdates.len(), 5);
    assert_eq!(m.travel_time, None);
    assert_eq!(m.sequence, 3);
    assert_eq!(m.end_source, EndSource::DtEnd);
    assert!(
        matches!(&m.start, EventTime::Zoned { tzid, tz: TzRef::Iana(_), .. } if tzid == "Asia/Ho_Chi_Minh")
    );
    assert_eq!(m.alarms.len(), 1);

    assert_eq!(r.overrides.len(), 1);
    let o = &r.overrides[0];
    assert!(o.recurrence_id.is_some());
    assert_eq!(o.summary, "Team standup (moved)");
    assert_eq!(o.travel_time, Some(TimeDelta::hours(1)));
    assert_eq!(o.alarms.len(), 2);
    assert_eq!(o.alarms.iter().filter(|a| a.is_user_visible()).count(), 1);
    let dummy = o
        .alarms
        .iter()
        .find(|a| !a.is_user_visible())
        .expect("dummy");
    assert_eq!(dummy.action, AlarmAction::None);
    assert!(matches!(dummy.trigger, AlarmTrigger::Absolute(_)));
    assert_eq!(
        o.location.as_deref(),
        Some("Example Office\n1 Example Street, Sample City")
    );
    // Overrides inherit nothing from the master.
    assert_eq!(o.rrule, None);
    assert_eq!(o.sequence, 5);
}

#[test]
fn simple_event_alarms_and_occurrence() {
    let r = must("apple-simple");
    assert!(!r.is_recurring());
    let m = r.master.as_ref().expect("master");
    let offsets: Vec<_> = m
        .alarms
        .iter()
        .map(|a| match a.trigger {
            AlarmTrigger::Relative { offset, from_end } => (offset, from_end),
            _ => panic!("expected relative"),
        })
        .collect();
    assert_eq!(
        offsets,
        vec![(TimeDelta::zero(), false), (TimeDelta::days(-1), false)]
    );
    let occ = r.single_occurrence().expect("occurrence");
    assert_eq!(occ.start, m.start);
    assert_eq!(occ.href, r.href);
}

#[test]
fn all_day_end_is_next_day() {
    let m = must("all-day").master.expect("master");
    assert_eq!(m.start, EventTime::Date(date(2026, 12, 25)));
    assert_eq!(m.end, EventTime::Date(date(2026, 12, 26)));
    assert_eq!(m.end_source, EndSource::Implicit);
}

#[test]
fn duration_event() {
    let m = must("duration").master.expect("master");
    assert_eq!(m.end_source, EndSource::Duration);
    let (EventTime::Utc(s), EventTime::Utc(e)) = (&m.start, &m.end) else {
        panic!("expected UTC times: {:?} {:?}", m.start, m.end);
    };
    assert_eq!(*e - *s, TimeDelta::minutes(90));
}

#[test]
fn floating_event() {
    let m = must("floating").master.expect("master");
    assert!(matches!(m.start, EventTime::Floating(_)));
    assert!(matches!(m.end, EventTime::Floating(_)));
    assert_eq!(m.end_source, EndSource::DtEnd);
}

#[test]
fn exdate_with_commas_and_period_rdate() {
    let r = must("exdate-comma");
    let m = r.master.as_ref().expect("master");
    assert_eq!(m.exdates.len(), 3);
    assert!(m.rdates.is_empty());
    assert!(
        r.warnings.iter().any(|w| w.contains("PERIOD")),
        "{:?}",
        r.warnings
    );
}

#[test]
fn mozilla_tzid_resolves_but_is_kept_verbatim() {
    let r = must("mozilla-tzid");
    let m = r.master.as_ref().expect("master");
    let EventTime::Zoned { tzid, tz, .. } = &m.start else {
        panic!("expected zoned");
    };
    assert_eq!(tzid, "/mozilla.org/20070129_1/Asia/Ho_Chi_Minh");
    assert_eq!(*tz, TzRef::Iana(chrono_tz::Asia::Ho_Chi_Minh));
    assert!(r.warnings.is_empty());
}

#[test]
fn utf8_and_lf_fixtures_map() {
    let m = must("utf8-fold").master.expect("master");
    assert!(m.summary.starts_with("Họp kế hoạch sản phẩm quý bốn"));
    assert!(m.summary.ends_with("cho nhóm"));
    let m = must("lf-only").master.expect("master");
    assert_eq!(m.summary, "Unix line endings");
}

#[test]
fn multiple_uids_is_an_error() {
    assert_eq!(
        load("multi-uid"),
        Err(IcalError::Map(MapError::MultipleUids))
    );
}

#[test]
fn vtodo_only_is_none() {
    assert_eq!(load("vtodo-only"), Ok(None));
}

fn parse(body: &str) -> Result<Option<EventResource>, IcalError> {
    let cal = Url::parse("https://example.invalid/c/").expect("url");
    let raw = format!("BEGIN:VCALENDAR\r\n{body}END:VCALENDAR\r\n");
    parse_resource(&raw, cal.clone(), cal, None)
}

#[test]
fn error_cases() {
    assert_eq!(
        parse("BEGIN:VEVENT\r\nDTSTART:20260101T000000Z\r\nEND:VEVENT\r\n"),
        Err(IcalError::Map(MapError::MissingUid))
    );
    assert_eq!(
        parse("BEGIN:VEVENT\r\nUID:a\r\nEND:VEVENT\r\n"),
        Err(IcalError::Map(MapError::MissingDtStart))
    );
    assert_eq!(
        parse("BEGIN:VEVENT\r\nUID:a\r\nDTSTART:garbage\r\nEND:VEVENT\r\n"),
        Err(IcalError::Map(MapError::InvalidDtStart("garbage".into())))
    );
    let two_masters = "BEGIN:VEVENT\r\nUID:a\r\nDTSTART:20260101T000000Z\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:a\r\nDTSTART:20260102T000000Z\r\nEND:VEVENT\r\n";
    assert_eq!(
        parse(two_masters),
        Err(IcalError::Map(MapError::DuplicateMaster))
    );
    assert!(matches!(
        parse_resource(
            "nope",
            Url::parse("https://e.invalid/").expect("url"),
            Url::parse("https://e.invalid/x").expect("url"),
            None
        ),
        Err(IcalError::Parse(ParseError::MissingCalendar { .. }))
    ));
}

#[test]
fn lenient_cases_produce_warnings() {
    let r = parse(concat!(
        "BEGIN:VEVENT\r\nUID:a\r\nDTSTART;TZID=Nowhere/Land:20260101T100000\r\n",
        "DTEND:20260101T090000Z\r\nSTATUS:CANCELLED\r\nSEQUENCE:abc\r\n",
        "X-APPLE-TRAVEL-DURATION:bogus\r\n",
        "BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:bogus\r\nEND:VALARM\r\n",
        "BEGIN:VALARM\r\nACTION:DISPLAY\r\nEND:VALARM\r\n",
        "BEGIN:VALARM\r\nTRIGGER:-PT5M\r\nEND:VALARM\r\n",
        "BEGIN:VALARM\r\nACTION:EMAIL\r\nTRIGGER;RELATED=END:PT5M\r\nEND:VALARM\r\n",
        "END:VEVENT\r\n",
    ))
    .expect("maps")
    .expect("event");
    let m = r.master.as_ref().expect("master");
    assert!(m.cancelled);
    assert_eq!(m.sequence, 0);
    assert_eq!(m.travel_time, None);
    assert_eq!(m.end_source, EndSource::Implicit);
    assert!(matches!(
        m.start,
        EventTime::Zoned {
            tz: TzRef::Unknown,
            ..
        }
    ));
    // Only the EMAIL alarm survives.
    assert_eq!(m.alarms.len(), 1);
    assert_eq!(m.alarms[0].action, AlarmAction::Email);
    assert!(matches!(
        m.alarms[0].trigger,
        AlarmTrigger::Relative { from_end: true, .. }
    ));
    // Unknown TZID is reported once, not per use.
    assert_eq!(
        r.warnings
            .iter()
            .filter(|w| w.contains("Nowhere/Land"))
            .count(),
        1
    );
    assert!(r.warnings.len() >= 6, "{:?}", r.warnings);
}

#[test]
fn overrides_only_resource_has_no_master() {
    let r = parse("BEGIN:VEVENT\r\nUID:a\r\nRECURRENCE-ID:20260105T000000Z\r\nDTSTART:20260105T010000Z\r\nEND:VEVENT\r\n")
        .expect("maps")
        .expect("event");
    assert!(r.master.is_none());
    assert_eq!(r.overrides.len(), 1);
    assert_eq!(r.single_occurrence(), None);
}

#[test]
fn range_this_and_future_is_flagged() {
    let r = must("range-future");
    assert!(!r.master.as_ref().expect("master").range_this_and_future);
    assert_eq!(r.overrides.len(), 1);
    assert!(r.overrides[0].range_this_and_future);
    // Other fixtures never set it.
    assert!(
        !must("apple-recurring")
            .overrides
            .iter()
            .any(|o| o.range_this_and_future)
    );
}
