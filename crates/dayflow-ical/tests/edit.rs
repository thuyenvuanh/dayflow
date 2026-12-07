//! ICS-3 / REC-2 / REC-3: the patch writer changes exactly the expected lines.

use std::collections::BTreeSet;

use chrono::{DateTime, NaiveDate, NaiveDateTime, TimeDelta, Utc};
use chrono_tz::Asia::Ho_Chi_Minh;
use dayflow_core::change::{EventChange, Target, Timing};
use dayflow_core::{EventTime, TzRef};
use dayflow_ical::{
    DeleteOutcome, Document, EditError, WriteCtx, apply_change, delete_occurrence, parse_resource,
};
use url::Url;

const ALL: &[&str] = &[
    "all-day",
    "alarm-related-end",
    "apple-allday-alarm",
    "apple-full",
    "apple-recurring",
    "apple-simple",
    "berlin-tzid",
    "broken-alarm",
    "duration",
    "floating",
    "lf-only",
    "mozilla-tzid",
    "multi-alarm",
    "no-end",
    "quoted-param",
    "range-future",
    "utf8-fold",
];

fn fixture(name: &str) -> Vec<u8> {
    let path = format!("{}/tests/fixtures/{name}.ics", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("read {path}: {e}"))
}

fn ctx() -> WriteCtx {
    WriteCtx {
        now: ndt(2026, 12, 7, 3, 0).and_utc(),
        local_tz: Ho_Chi_Minh,
    }
}

fn ndt(y: i32, m: u32, d: u32, h: u32, mi: u32) -> NaiveDateTime {
    NaiveDate::from_ymd_opt(y, m, d)
        .and_then(|d| d.and_hms_opt(h, mi, 0))
        .expect("datetime")
}

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).expect("date")
}

/// Instant for a wall time in Ho Chi Minh (UTC+7).
fn hcm(y: i32, m: u32, d: u32, h: u32, mi: u32) -> DateTime<Utc> {
    (ndt(y, m, d, h, mi) - TimeDelta::hours(7)).and_utc()
}

fn parse(name: &str) -> Document {
    Document::parse(&fixture(name)).expect("parses")
}

/// Unfolded content lines.
fn lines(bytes: &[u8]) -> Vec<String> {
    let text = String::from_utf8(bytes.to_vec()).expect("utf8");
    let mut out: Vec<String> = Vec::new();
    for l in text.split('\n') {
        let l = l.strip_suffix('\r').unwrap_or(l);
        if let Some(cont) = l.strip_prefix(' ').or_else(|| l.strip_prefix('\t'))
            && let Some(last) = out.last_mut()
        {
            last.push_str(cont);
            continue;
        }
        if !l.is_empty() {
            out.push(l.to_owned());
        }
    }
    out
}

fn name_of(line: &str) -> String {
    line.split([':', ';']).next().unwrap_or("").to_owned()
}

/// Property names of lines that were removed or added (multiset difference).
struct Diff {
    removed: Vec<String>,
    added: Vec<String>,
}

fn diff(before: &[u8], after: &[u8]) -> Diff {
    let (b, a) = (lines(before), lines(after));
    let minus = |x: &[String], y: &[String]| {
        let mut rest = y.to_vec();
        let mut out = Vec::new();
        for l in x {
            match rest.iter().position(|r| r == l) {
                Some(i) => {
                    rest.remove(i);
                }
                None => out.push(l.clone()),
            }
        }
        out
    };
    Diff {
        removed: minus(&b, &a),
        added: minus(&a, &b),
    }
}

impl Diff {
    /// Distinct property names touched (removed or added).
    fn names(&self) -> BTreeSet<String> {
        self.removed
            .iter()
            .chain(&self.added)
            .map(|l| name_of(l))
            .collect()
    }
}

const COMMON: [&str; 3] = ["SEQUENCE", "DTSTAMP", "LAST-MODIFIED"];

fn with_common(extra: &[&str]) -> BTreeSet<String> {
    COMMON
        .iter()
        .chain(extra)
        .map(|s| (*s).to_owned())
        .collect()
}

fn edit(
    name: &str,
    target: &Target,
    change: &EventChange,
) -> Result<(Vec<u8>, Vec<u8>), EditError> {
    let before = fixture(name);
    let mut doc = Document::parse(&before).expect("parses");
    apply_change(&mut doc, target, change, &ctx())?;
    Ok((before, doc.to_bytes()))
}

fn ok(name: &str, target: &Target, change: &EventChange) -> (Vec<u8>, Vec<u8>) {
    edit(name, target, change).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn summary(s: &str) -> EventChange {
    EventChange {
        summary: Some(s.into()),
        ..Default::default()
    }
}

fn timing(start: DateTime<Utc>, end: DateTime<Utc>) -> EventChange {
    EventChange {
        timing: Some(Timing::Timed { start, end }),
        ..Default::default()
    }
}

/// The result still parses and maps.
fn remap(bytes: &[u8]) -> dayflow_core::EventResource {
    let raw = String::from_utf8(bytes.to_vec()).expect("utf8");
    let cal = Url::parse("https://example.invalid/cal/").expect("url");
    parse_resource(&raw, cal.clone(), cal, None)
        .expect("maps")
        .expect("has event")
}

// ---------------------------------------------------------------- every fixture

#[test]
fn empty_change_is_byte_identical_for_every_fixture() {
    for name in ALL {
        let (before, after) = ok(name, &Target::Master, &EventChange::default());
        assert_eq!(before, after, "{name}");
    }
}

#[test]
fn unmodified_document_round_trips_for_every_fixture() {
    for name in ALL {
        assert_eq!(parse(name).to_bytes(), fixture(name), "{name}");
    }
}

#[test]
fn title_change_touches_only_title_and_bookkeeping() {
    for name in ALL
        .iter()
        .filter(|n| **n != "range-future" && **n != "apple-recurring")
    {
        let (b, a) = ok(name, &Target::Master, &summary("Đổi tiêu đề"));
        assert_eq!(diff(&b, &a).names(), with_common(&["SUMMARY"]), "{name}");
        let r = remap(&a);
        assert_eq!(
            r.master.as_ref().map(|m| m.summary.as_str()),
            Some("Đổi tiêu đề"),
            "{name}"
        );
    }
}

#[test]
fn title_change_keeps_line_endings() {
    let (_, a) = ok("lf-only", &Target::Master, &summary("x"));
    assert!(!a.contains(&b'\r'), "LF file must stay LF");
    let (_, a) = ok("apple-simple", &Target::Master, &summary("x"));
    assert!(a.windows(2).filter(|w| *w == b"\r\n").count() > 5);
    assert!(!a.windows(2).any(|w| w[0] != b'\r' && w[1] == b'\n'));
}

#[test]
fn bookkeeping_values() {
    let (_, a) = ok("apple-full", &Target::Master, &summary("x"));
    let l = lines(&a);
    assert!(l.contains(&"SEQUENCE:3".to_owned()));
    assert!(l.contains(&"DTSTAMP:20261207T030000Z".to_owned()));
    assert!(l.contains(&"LAST-MODIFIED:20261207T030000Z".to_owned()));
}

#[test]
fn missing_sequence_and_stamps_are_added() {
    let (_, a) = ok("all-day", &Target::Master, &summary("x"));
    let l = lines(&a);
    assert!(l.contains(&"SEQUENCE:1".to_owned()));
    assert!(l.contains(&"LAST-MODIFIED:20261207T030000Z".to_owned()));
}

// ---------------------------------------------------------------- text fields

#[test]
fn location_change_drops_the_map_pin_only_when_location_changes() {
    let change = EventChange {
        location: Some(Some("New Place, Floor 2".into())),
        ..Default::default()
    };
    let (b, a) = ok("apple-full", &Target::Master, &change);
    assert_eq!(
        diff(&b, &a).names(),
        with_common(&["LOCATION", "X-APPLE-STRUCTURED-LOCATION"])
    );
    assert!(lines(&a).contains(&"LOCATION:New Place\\, Floor 2".to_owned()));

    // Title change leaves the pin byte-for-byte.
    let (b, a) = ok("apple-full", &Target::Master, &summary("x"));
    assert!(!diff(&b, &a).names().contains("X-APPLE-STRUCTURED-LOCATION"));
    let pin = |bytes: &[u8]| {
        let s = String::from_utf8(bytes.to_vec()).expect("utf8");
        let i = s.find("X-APPLE-STRUCTURED-LOCATION").expect("pin");
        let j = s.find("X-APPLE-TRAVEL-DURATION").expect("travel");
        s[i..j].to_owned()
    };
    assert_eq!(pin(&b), pin(&a));
}

#[test]
fn clearing_location_and_description_removes_lines() {
    let change = EventChange {
        location: Some(None),
        description: Some(None),
        ..Default::default()
    };
    let (b, a) = ok("apple-full", &Target::Master, &change);
    assert_eq!(
        diff(&b, &a).names(),
        with_common(&["LOCATION", "DESCRIPTION", "X-APPLE-STRUCTURED-LOCATION"])
    );
    let r = remap(&a);
    let m = r.master.expect("master");
    assert_eq!((m.location, m.description), (None, None));
}

#[test]
fn adding_a_missing_text_line() {
    let change = EventChange {
        description: Some(Some("Ghi chú".into())),
        ..Default::default()
    };
    let (b, a) = ok("apple-simple", &Target::Master, &change);
    assert_eq!(diff(&b, &a).names(), with_common(&["DESCRIPTION"]));
    // New properties land before the VALARMs.
    let s = String::from_utf8(a).expect("utf8");
    assert!(s.find("DESCRIPTION:Ghi").expect("desc") < s.find("BEGIN:VALARM").expect("alarm"));
}

#[test]
fn text_is_escaped_and_folded_on_utf8_boundaries() {
    let long = "Tiếng Việt, dòng một;\nDòng hai với dấu phẩy, chấm phẩy; và rất nhiều chữ \
                để buộc phải gập dòng ở nhiều chỗ khác nhau trong đoạn ghi chú dài này."
        .repeat(3);
    let change = EventChange {
        description: Some(Some(long.clone())),
        ..Default::default()
    };
    let (_, a) = ok("utf8-fold", &Target::Master, &change);
    for raw in String::from_utf8(a.clone()).expect("utf8").split("\r\n") {
        assert!(raw.len() <= 75, "too long: {raw:?}");
    }
    let r = remap(&a);
    assert_eq!(r.master.expect("master").description, Some(long));
}

// ---------------------------------------------------------------- timing

#[test]
fn moving_a_tzid_event_keeps_tzid_and_writes_local_time() {
    let change = timing(hcm(2026, 12, 10, 10, 0), hcm(2026, 12, 10, 11, 30));
    let (b, a) = ok("apple-full", &Target::Master, &change);
    assert_eq!(diff(&b, &a).names(), with_common(&["DTSTART", "DTEND"]));
    let l = lines(&a);
    assert!(l.contains(&"DTSTART;TZID=Asia/Ho_Chi_Minh:20261210T100000".to_owned()));
    assert!(l.contains(&"DTEND;TZID=Asia/Ho_Chi_Minh:20261210T113000".to_owned()));
}

#[test]
fn resizing_only_touches_dtend() {
    let change = timing(hcm(2026, 12, 10, 14, 0), hcm(2026, 12, 10, 16, 0));
    let (b, a) = ok("apple-full", &Target::Master, &change);
    assert_eq!(diff(&b, &a).names(), with_common(&["DTEND"]));
}

#[test]
fn mozilla_prefixed_tzid_is_kept_verbatim() {
    let change = timing(hcm(2026, 10, 6, 10, 0), hcm(2026, 10, 6, 11, 0));
    let (_, a) = ok("mozilla-tzid", &Target::Master, &change);
    assert!(lines(&a).contains(
        &"DTSTART;TZID=/mozilla.org/20070129_1/Asia/Ho_Chi_Minh:20261006T100000".to_owned()
    ));
}

#[test]
fn berlin_event_is_written_in_berlin_wall_time() {
    // 10:00 Berlin (CET, +1) = 16:00 Ho Chi Minh. Move to 11:00 Berlin = 17:00 HCM.
    let change = timing(hcm(2026, 12, 15, 17, 0), hcm(2026, 12, 15, 18, 0));
    let (_, a) = ok("berlin-tzid", &Target::Master, &change);
    let l = lines(&a);
    assert!(l.contains(&"DTSTART;TZID=Europe/Berlin:20261215T110000".to_owned()));
    assert!(l.contains(&"DTEND;TZID=Europe/Berlin:20261215T120000".to_owned()));
}

#[test]
fn duration_event_move_touches_only_dtstart_and_resize_only_duration() {
    // duration.ics: 2026-10-02 03:00Z + PT1H30M
    let start = DateTime::parse_from_rfc3339("2026-10-02T05:00:00Z")
        .expect("t")
        .to_utc();
    let (b, a) = ok(
        "duration",
        &Target::Master,
        &timing(start, start + TimeDelta::minutes(90)),
    );
    assert_eq!(diff(&b, &a).names(), with_common(&["DTSTART"]));
    assert!(lines(&a).contains(&"DTSTART:20261002T050000Z".to_owned()));

    let start = DateTime::parse_from_rfc3339("2026-10-02T03:00:00Z")
        .expect("t")
        .to_utc();
    let (b, a) = ok(
        "duration",
        &Target::Master,
        &timing(start, start + TimeDelta::hours(2)),
    );
    assert_eq!(diff(&b, &a).names(), with_common(&["DURATION"]));
    assert!(lines(&a).contains(&"DURATION:PT2H".to_owned()));
}

#[test]
fn utc_and_floating_keep_their_form() {
    let (_, a) = ok(
        "apple-simple",
        &Target::Master,
        &timing(
            DateTime::parse_from_rfc3339("2026-10-01T10:00:00Z")
                .expect("t")
                .to_utc(),
            DateTime::parse_from_rfc3339("2026-10-01T11:00:00Z")
                .expect("t")
                .to_utc(),
        ),
    );
    assert!(lines(&a).contains(&"DTSTART:20261001T100000Z".to_owned()));

    // Floating is read in the PC zone (UTC+7): 14:00 HCM = 14:00 floating.
    let (_, a) = ok(
        "floating",
        &Target::Master,
        &timing(hcm(2026, 10, 3, 14, 0), hcm(2026, 10, 3, 15, 0)),
    );
    let l = lines(&a);
    assert!(l.contains(&"DTSTART:20261003T140000".to_owned()));
    assert!(l.contains(&"DTEND:20261003T150000".to_owned()));
}

#[test]
fn implicit_end_gets_a_dtend_spelled_like_dtstart() {
    let (b, a) = ok(
        "no-end",
        &Target::Master,
        &timing(hcm(2026, 12, 16, 9, 0), hcm(2026, 12, 16, 10, 0)),
    );
    assert_eq!(diff(&b, &a).names(), with_common(&["DTEND"]));
    assert!(lines(&a).contains(&"DTEND;TZID=Asia/Ho_Chi_Minh:20261216T100000".to_owned()));
}

#[test]
fn all_day_range_edit() {
    let change = EventChange {
        timing: Some(Timing::AllDay {
            first: date(2026, 12, 25),
            last: date(2026, 12, 26),
        }),
        ..Default::default()
    };
    let (b, a) = ok("all-day", &Target::Master, &change);
    // The first day is unchanged, so DTSTART keeps its bytes; only DTEND is added.
    assert_eq!(diff(&b, &a).names(), with_common(&["DTEND"]));
    let l = lines(&a);
    assert!(l.contains(&"DTSTART;VALUE=DATE:20261225".to_owned()));
    assert!(l.contains(&"DTEND;VALUE=DATE:20261227".to_owned()));
}

#[test]
fn timed_to_all_day_switches_params() {
    let change = EventChange {
        timing: Some(Timing::AllDay {
            first: date(2026, 12, 10),
            last: date(2026, 12, 10),
        }),
        ..Default::default()
    };
    let (b, a) = ok("apple-full", &Target::Master, &change);
    assert_eq!(diff(&b, &a).names(), with_common(&["DTSTART", "DTEND"]));
    let l = lines(&a);
    assert!(l.contains(&"DTSTART;VALUE=DATE:20261210".to_owned()));
    assert!(l.contains(&"DTEND;VALUE=DATE:20261211".to_owned()));
    let m = remap(&a).master.expect("master");
    assert!(m.start.is_all_day());
}

#[test]
fn all_day_to_timed_adds_vtimezone_when_missing() {
    let change = timing(hcm(2026, 12, 25, 9, 0), hcm(2026, 12, 25, 10, 0));
    let (b, a) = ok("all-day", &Target::Master, &change);
    let l = lines(&a);
    assert!(l.contains(&"DTSTART;TZID=Asia/Ho_Chi_Minh:20261225T090000".to_owned()));
    assert!(l.contains(&"DTEND;TZID=Asia/Ho_Chi_Minh:20261225T100000".to_owned()));
    assert!(l.contains(&"TZID:Asia/Ho_Chi_Minh".to_owned()));
    // VTIMEZONE comes before the VEVENT.
    let s = String::from_utf8(a.clone()).expect("utf8");
    assert!(s.find("BEGIN:VTIMEZONE").expect("tz") < s.find("BEGIN:VEVENT").expect("ev"));
    assert!(diff(&b, &a).names().contains("BEGIN"));
    let m = remap(&a).master.expect("master");
    assert!(matches!(&m.start, EventTime::Zoned { tz: TzRef::Iana(z), .. } if *z == Ho_Chi_Minh));
}

#[test]
fn all_day_to_timed_reuses_an_existing_vtimezone() {
    // `range-future` already carries Asia/Ho_Chi_Minh; switch its master, not the override.
    let doc_bytes = fixture("apple-allday-alarm");
    let mut doc = Document::parse(&doc_bytes).expect("parses");
    let change = timing(hcm(2026, 12, 10, 9, 0), hcm(2026, 12, 10, 10, 0));
    apply_change(&mut doc, &Target::Master, &change, &ctx()).expect("ok");
    // Second switch back and forth must not add a second VTIMEZONE.
    let s = String::from_utf8(doc.to_bytes()).expect("utf8");
    assert_eq!(s.matches("BEGIN:VTIMEZONE").count(), 1);
    let all_day = EventChange {
        timing: Some(Timing::AllDay {
            first: date(2026, 12, 10),
            last: date(2026, 12, 10),
        }),
        ..Default::default()
    };
    apply_change(&mut doc, &Target::Master, &all_day, &ctx()).expect("ok");
    apply_change(&mut doc, &Target::Master, &change, &ctx()).expect("ok");
    let s = String::from_utf8(doc.to_bytes()).expect("utf8");
    assert_eq!(s.matches("BEGIN:VTIMEZONE").count(), 1);
}

// ---------------------------------------------------------------- travel

#[test]
fn travel_add_edit_remove() {
    let set_travel = |d: Option<TimeDelta>| EventChange {
        travel: Some(d),
        ..Default::default()
    };
    // Add (apple-simple has none).
    let (b, a) = ok(
        "apple-simple",
        &Target::Master,
        &set_travel(Some(TimeDelta::minutes(90))),
    );
    assert_eq!(
        diff(&b, &a).names(),
        with_common(&[
            "X-APPLE-TRAVEL-DURATION",
            "X-APPLE-TRAVEL-ADVISORY-BEHAVIOR"
        ])
    );
    let l = lines(&a);
    assert!(l.contains(&"X-APPLE-TRAVEL-DURATION;VALUE=DURATION:PT1H30M".to_owned()));
    assert!(l.contains(&"X-APPLE-TRAVEL-ADVISORY-BEHAVIOR:DISABLED".to_owned()));

    // Edit (apple-full has PT1H + DISABLED): only the duration line changes.
    let (b, a) = ok(
        "apple-full",
        &Target::Master,
        &set_travel(Some(TimeDelta::minutes(30))),
    );
    assert_eq!(
        diff(&b, &a).names(),
        with_common(&["X-APPLE-TRAVEL-DURATION"])
    );
    assert!(lines(&a).contains(&"X-APPLE-TRAVEL-DURATION;VALUE=DURATION:PT30M".to_owned()));

    // Remove.
    let (b, a) = ok("apple-full", &Target::Master, &set_travel(None));
    assert_eq!(
        diff(&b, &a).names(),
        with_common(&[
            "X-APPLE-TRAVEL-DURATION",
            "X-APPLE-TRAVEL-ADVISORY-BEHAVIOR"
        ])
    );
    assert_eq!(remap(&a).master.expect("master").travel_time, None);
}

#[test]
fn travel_advisory_behavior_is_set_to_disabled() {
    let change = EventChange {
        travel: Some(Some(TimeDelta::hours(1))),
        ..Default::default()
    };
    let (_, a) = ok("apple-allday-alarm", &Target::Master, &change);
    assert!(lines(&a).contains(&"X-APPLE-TRAVEL-ADVISORY-BEHAVIOR:DISABLED".to_owned()));
    assert!(!lines(&a).contains(&"X-APPLE-TRAVEL-ADVISORY-BEHAVIOR:AUTOMATIC".to_owned()));
}

// ---------------------------------------------------------------- reminder

fn set_reminder(r: Option<TimeDelta>) -> EventChange {
    EventChange {
        reminder: Some(r),
        ..Default::default()
    }
}

#[test]
fn reminder_edit_touches_only_the_visible_alarm_trigger() {
    let (b, a) = ok(
        "apple-full",
        &Target::Master,
        &set_reminder(Some(TimeDelta::minutes(30))),
    );
    let d = diff(&b, &a);
    assert_eq!(d.names(), with_common(&["TRIGGER"]));
    assert_eq!(
        d.removed
            .iter()
            .filter(|l| l.starts_with("TRIGGER"))
            .count(),
        1
    );
    assert!(d.removed.contains(&"TRIGGER:-PT15M".to_owned()));
    assert!(lines(&a).contains(&"TRIGGER:-PT30M".to_owned()));
    // The Apple placeholder alarm is untouched.
    assert!(lines(&a).contains(&"TRIGGER;VALUE=DATE-TIME:19760401T005545Z".to_owned()));
    assert!(lines(&a).contains(&"ACTION:NONE".to_owned()));
}

#[test]
fn reminder_added_when_none_and_removed_on_none() {
    let (b, a) = ok(
        "no-end",
        &Target::Master,
        &set_reminder(Some(TimeDelta::minutes(10))),
    );
    let l = lines(&a);
    assert!(l.contains(&"ACTION:DISPLAY".to_owned()));
    assert!(l.contains(&"TRIGGER:-PT10M".to_owned()));
    assert!(l.contains(&"DESCRIPTION:Reminder".to_owned()));
    assert!(
        l.iter()
            .any(|x| x.starts_with("UID:") && x != "UID:88888888-9999-4aaa-8bbb-cccccccccccc")
    );
    assert_eq!(remap(&a).master.expect("m").alarms.len(), 1);
    assert!(diff(&b, &a).names().contains("BEGIN"));

    let (_, a2) = ok("apple-full", &Target::Master, &set_reminder(None));
    let m = remap(&a2).master.expect("m");
    // Only the Apple placeholder is left.
    assert_eq!(m.alarms.len(), 1);
    assert!(!m.alarms[0].is_user_visible());
}

#[test]
fn reminder_at_start_is_pt0s() {
    let (_, a) = ok(
        "apple-full",
        &Target::Master,
        &set_reminder(Some(TimeDelta::zero())),
    );
    assert!(lines(&a).contains(&"TRIGGER:PT0S".to_owned()));
}

#[test]
fn unsupported_or_multiple_alarms_are_refused_and_leave_the_file_alone() {
    for (name, want) in [
        ("apple-allday-alarm", EditError::UnsupportedAlarm),
        ("alarm-related-end", EditError::UnsupportedAlarm),
        ("multi-alarm", EditError::MultipleAlarms),
    ] {
        let before = fixture(name);
        let mut doc = Document::parse(&before).expect("parses");
        // A title change in the same change set must not be half-applied.
        let change = EventChange {
            summary: Some("x".into()),
            reminder: Some(Some(TimeDelta::minutes(5))),
            ..Default::default()
        };
        let err = apply_change(&mut doc, &Target::Master, &change, &ctx()).expect_err(name);
        assert_eq!(err, want, "{name}");
        assert_eq!(doc.to_bytes(), before, "{name}: file changed on error");
    }
}

#[test]
fn broken_alarm_is_counted_and_locks_the_reminder() {
    let r = remap(&fixture("broken-alarm"));
    let m = r.master.expect("master");
    // The DISPLAY alarm without TRIGGER and the one with a garbled TRIGGER;
    // the ACTION:NONE placeholder without TRIGGER does not count.
    assert_eq!(m.broken_alarms, 2);
    assert!(m.alarms.is_empty());

    let before = fixture("broken-alarm");
    let mut doc = Document::parse(&before).expect("parses");
    let err = apply_change(
        &mut doc,
        &Target::Master,
        &set_reminder(Some(TimeDelta::minutes(5))),
        &ctx(),
    )
    .expect_err("refused");
    assert_eq!(err, EditError::MultipleAlarms);
    assert_eq!(doc.to_bytes(), before);
    // Other fields still edit fine.
    let (b, a) = ok("broken-alarm", &Target::Master, &summary("x"));
    assert_eq!(diff(&b, &a).names(), with_common(&["SUMMARY"]));
}

#[test]
fn one_broken_alarm_is_unsupported() {
    let text = String::from_utf8(fixture("broken-alarm")).expect("utf8");
    // Drop the second broken alarm: one unreadable alarm left.
    let start = text
        .find("BEGIN:VALARM\r\nACTION:AUDIO")
        .expect("audio alarm");
    let end = start + text[start..].find("END:VALARM\r\n").expect("end") + "END:VALARM\r\n".len();
    let one = format!("{}{}", &text[..start], &text[end..]);
    let mut doc = Document::parse(one.as_bytes()).expect("parses");
    let err =
        apply_change(&mut doc, &Target::Master, &set_reminder(None), &ctx()).expect_err("refused");
    assert_eq!(err, EditError::UnsupportedAlarm);
}

#[test]
fn locked_reminder_does_not_block_other_edits() {
    let (b, a) = ok("apple-allday-alarm", &Target::Master, &summary("x"));
    assert_eq!(diff(&b, &a).names(), with_common(&["SUMMARY"]));
}

// ---------------------------------------------------------------- REC-2

fn rid_hcm(y: i32, m: u32, d: u32, h: u32) -> EventTime {
    EventTime::Zoned {
        local: ndt(y, m, d, h, 0),
        tzid: "Asia/Ho_Chi_Minh".into(),
        tz: TzRef::Iana(Ho_Chi_Minh),
    }
}

#[test]
fn editing_an_occurrence_creates_an_override_and_leaves_the_master_alone() {
    // Master: weekdays 09:00 from 2026-09-07, UNTIL 2026-11-27; EXDATE on 8-11 and 14 Sep.
    let rid = rid_hcm(2026, 9, 16, 9);
    let change = timing(hcm(2026, 9, 16, 14, 0), hcm(2026, 9, 16, 14, 30));
    let target = Target::Occurrence(rid.clone());
    let (b, a) = ok("apple-recurring", &target, &change);

    let (b_s, a_s) = (
        String::from_utf8(b.clone()).expect("utf8"),
        String::from_utf8(a.clone()).expect("utf8"),
    );
    // The master VEVENT text is a byte-for-byte prefix of the result.
    let master_end = b_s.find("BEGIN:VEVENT").and_then(|i| {
        b_s[i + 1..]
            .find("END:VEVENT")
            .map(|j| i + 1 + j + "END:VEVENT\r\n".len())
    });
    let master_end = master_end.expect("master end");
    assert!(a_s.starts_with(&b_s[..master_end]), "master changed");

    let r = remap(&a);
    assert_eq!(r.overrides.len(), 2);
    let ov = r
        .overrides
        .iter()
        .find(|o| o.summary == "Team standup")
        .expect("new override");
    assert_eq!(ov.recurrence_id, Some(rid));
    assert_eq!(ov.rrule, None);
    assert!(ov.exdates.is_empty());
    assert_eq!(ov.alarms.len(), 1, "VALARM copied");
    let after = a_s.split("BEGIN:VEVENT").last().expect("override text");
    assert!(after.contains("RECURRENCE-ID;TZID=Asia/Ho_Chi_Minh:20260916T090000"));
    assert!(after.contains("DTSTART;TZID=Asia/Ho_Chi_Minh:20260916T140000"));
    assert!(after.contains("DTEND;TZID=Asia/Ho_Chi_Minh:20260916T143000"));
    assert!(after.contains("X-MOZ-GENERATION:2"), "X-* copied");
    assert!(!after.contains("RRULE") && !after.contains("EXDATE"));
}

#[test]
fn creating_an_override_for_the_title_only_keeps_its_own_slot_time() {
    let rid = rid_hcm(2026, 9, 17, 9);
    let (_, a) = ok(
        "apple-recurring",
        &Target::Occurrence(rid),
        &summary("Một lần"),
    );
    let r = remap(&a);
    let ov = r
        .overrides
        .iter()
        .find(|o| o.summary == "Một lần")
        .expect("override");
    assert_eq!(
        ov.start,
        EventTime::Zoned {
            local: ndt(2026, 9, 17, 9, 0),
            tzid: "Asia/Ho_Chi_Minh".into(),
            tz: TzRef::Iana(Ho_Chi_Minh)
        }
    );
    assert_eq!(
        ov.end,
        EventTime::Zoned {
            local: ndt(2026, 9, 17, 9, 30),
            tzid: "Asia/Ho_Chi_Minh".into(),
            tz: TzRef::Iana(Ho_Chi_Minh)
        }
    );
}

#[test]
fn editing_an_existing_override_changes_only_its_lines() {
    let rid = rid_hcm(2026, 9, 15, 9);
    let (b, a) = ok(
        "apple-recurring",
        &Target::Occurrence(rid),
        &summary("Moved again"),
    );
    assert_eq!(diff(&b, &a).names(), with_common(&["SUMMARY"]));
    // The master's SEQUENCE:3 is untouched; the override's 5 became 6.
    let l = lines(&a);
    assert!(l.contains(&"SEQUENCE:3".to_owned()));
    assert!(l.contains(&"SEQUENCE:6".to_owned()));
    assert!(l.contains(&"SUMMARY:Team standup".to_owned()));
    // The Apple extras of that override stay byte-for-byte.
    assert!(
        String::from_utf8(a)
            .expect("utf8")
            .contains("X-APPLE-MAPKIT-HANDLE=CzB\r\n Vep/E6Q4")
    );
}

#[test]
fn override_found_by_instant_not_by_text() {
    // Same instant, spelled in UTC: 2026-09-15 02:00Z = 09:00 Ho Chi Minh.
    let rid = EventTime::Utc(
        DateTime::parse_from_rfc3339("2026-09-15T02:00:00Z")
            .expect("t")
            .to_utc(),
    );
    let (b, a) = ok("apple-recurring", &Target::Occurrence(rid), &summary("x"));
    assert_eq!(diff(&b, &a).names(), with_common(&["SUMMARY"]));
}

#[test]
fn occurrence_that_is_not_in_the_series_is_gone() {
    for rid in [
        rid_hcm(2026, 9, 8, 9),   // EXDATE'd
        rid_hcm(2026, 9, 19, 9),  // Saturday
        rid_hcm(2026, 9, 16, 10), // wrong time of day
        rid_hcm(2026, 12, 1, 9),  // after UNTIL
    ] {
        let err = edit(
            "apple-recurring",
            &Target::Occurrence(rid.clone()),
            &summary("x"),
        )
        .expect_err("gone");
        assert_eq!(err, EditError::OccurrenceGone, "{rid:?}");
    }
}

#[test]
fn occurrence_of_a_single_event_is_gone() {
    let rid = rid_hcm(2026, 12, 10, 14);
    let err = edit("apple-full", &Target::Occurrence(rid), &summary("x")).expect_err("gone");
    assert_eq!(err, EditError::OccurrenceGone);
}

#[test]
fn this_and_following_series_are_read_only() {
    let rid = rid_hcm(2026, 12, 14, 18);
    let err = edit(
        "range-future",
        &Target::Occurrence(rid.clone()),
        &summary("x"),
    )
    .expect_err("range");
    assert_eq!(err, EditError::UnsupportedRange);

    let mut doc = parse("range-future");
    let before = doc.to_bytes();
    let err = delete_occurrence(&mut doc, &rid, &ctx()).expect_err("range");
    assert_eq!(err, EditError::UnsupportedRange);
    assert_eq!(doc.to_bytes(), before);
}

#[test]
fn all_day_series_override() {
    let mut raw = String::from_utf8(fixture("all-day")).expect("utf8");
    raw = raw.replace(
        "DTSTART;VALUE=DATE:20261225\r\n",
        "DTSTART;VALUE=DATE:20261225\r\nRRULE:FREQ=DAILY;COUNT=5\r\n",
    );
    let mut doc = Document::parse(raw.as_bytes()).expect("parses");
    let rid = EventTime::Date(date(2026, 12, 27));
    let change = EventChange {
        timing: Some(Timing::AllDay {
            first: date(2026, 12, 28),
            last: date(2026, 12, 28),
        }),
        ..Default::default()
    };
    apply_change(&mut doc, &Target::Occurrence(rid.clone()), &change, &ctx()).expect("ok");
    let s = String::from_utf8(doc.to_bytes()).expect("utf8");
    let ov = s.split("BEGIN:VEVENT").last().expect("override");
    assert!(ov.contains("RECURRENCE-ID;VALUE=DATE:20261227"), "{ov}");
    assert!(ov.contains("DTSTART;VALUE=DATE:20261228"));
    assert!(!ov.contains("RRULE"));
}

// ---------------------------------------------------------------- REC-3

#[test]
fn deleting_an_occurrence_adds_one_exdate_line() {
    let mut doc = parse("apple-recurring");
    let before = doc.to_bytes();
    let rid = rid_hcm(2026, 9, 16, 9);
    let out = delete_occurrence(&mut doc, &rid, &ctx()).expect("ok");
    assert_eq!(out, DeleteOutcome::Patched);
    let after = doc.to_bytes();
    let d = diff(&before, &after);
    assert_eq!(d.names(), with_common(&["EXDATE"]));
    assert!(
        d.added
            .contains(&"EXDATE;TZID=Asia/Ho_Chi_Minh:20260916T090000".to_owned())
    );
    // The five old EXDATE lines are untouched.
    assert!(d.removed.iter().all(|l| !l.starts_with("EXDATE")));
    let r = remap(&after);
    assert_eq!(r.master.expect("master").exdates.len(), 6);
}

#[test]
fn deleting_an_overridden_occurrence_removes_the_override_too() {
    let mut doc = parse("apple-recurring");
    let rid = rid_hcm(2026, 9, 15, 9);
    delete_occurrence(&mut doc, &rid, &ctx()).expect("ok");
    let r = remap(&doc.to_bytes());
    assert!(r.overrides.is_empty());
    assert_eq!(r.master.expect("master").exdates.len(), 6);
}

#[test]
fn deleting_a_missing_occurrence_is_gone() {
    let mut doc = parse("apple-recurring");
    let before = doc.to_bytes();
    let err = delete_occurrence(&mut doc, &rid_hcm(2026, 9, 8, 9), &ctx()).expect_err("gone");
    assert_eq!(err, EditError::OccurrenceGone);
    assert_eq!(doc.to_bytes(), before);
}

#[test]
fn deleting_the_last_override_without_master_deletes_the_resource() {
    let raw = String::from_utf8(fixture("apple-recurring")).expect("utf8");
    // Keep only the override VEVENT.
    let first = raw.find("BEGIN:VEVENT").expect("first");
    let second = raw[first + 1..].find("BEGIN:VEVENT").expect("second") + first + 1;
    let master_end = raw[first..second].len();
    let trimmed = format!("{}{}", &raw[..first], &raw[first + master_end..]);
    let mut doc = Document::parse(trimmed.as_bytes()).expect("parses");
    let out = delete_occurrence(&mut doc, &rid_hcm(2026, 9, 15, 9), &ctx()).expect("ok");
    assert_eq!(out, DeleteOutcome::DeleteResource);
}

// ---------------------------------------------------------------- misc

#[test]
fn nothing_but_property_changes_apply_to_the_master_target_of_a_single_event() {
    // A change on a document with no VEVENT at all is an error, not a panic.
    let mut doc = Document::parse(&fixture("vtodo-only")).expect("parses");
    let err = apply_change(&mut doc, &Target::Master, &summary("x"), &ctx()).expect_err("none");
    assert_eq!(err, EditError::NoEvent);
}

#[test]
fn result_always_maps_again() {
    let changes = [
        summary("a"),
        timing(hcm(2026, 12, 1, 8, 0), hcm(2026, 12, 1, 9, 0)),
        set_reminder(Some(TimeDelta::minutes(5))),
        EventChange {
            travel: Some(Some(TimeDelta::minutes(45))),
            location: Some(Some("x".into())),
            description: Some(Some("y\nz".into())),
            ..Default::default()
        },
    ];
    for name in [
        "apple-simple",
        "apple-full",
        "no-end",
        "floating",
        "duration",
        "mozilla-tzid",
    ] {
        for c in &changes {
            let mut doc = parse(name);
            if apply_change(&mut doc, &Target::Master, c, &ctx()).is_err() {
                continue; // e.g. multiple alarms; covered above
            }
            let bytes = doc.to_bytes();
            let r = remap(&bytes);
            assert!(r.master.is_some(), "{name}");
            // Re-parse is stable.
            assert_eq!(Document::parse(&bytes).expect("re-parse").to_bytes(), bytes);
        }
    }
}

// ---------------------------------------------------------------- proptest

mod random {
    use super::*;
    use proptest::prelude::*;

    fn text() -> impl Strategy<Value = String> {
        // Includes the characters that need escaping and non-ASCII.
        "[a-zA-Z0-9 ,;\\\\\n.ạếữ-]{0,120}"
    }

    fn change() -> impl Strategy<Value = EventChange> {
        (
            proptest::option::of(text()),
            proptest::option::of(proptest::option::of(text())),
            proptest::option::of(proptest::option::of(text())),
            proptest::option::of((0i64..2000, 1i64..600)),
            proptest::option::of(proptest::option::of(0i64..300)),
        )
            .prop_map(
                |(summary, location, description, timing, travel)| EventChange {
                    summary: summary.map(|s| s.trim().to_owned()),
                    location: location
                        .map(|o| o.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())),
                    description: description
                        .map(|o| o.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())),
                    timing: timing.map(|(from_now, len)| {
                        let start = hcm(2026, 1, 1, 0, 0) + TimeDelta::minutes(from_now * 30);
                        Timing::Timed {
                            start,
                            end: start + TimeDelta::minutes(len),
                        }
                    }),
                    travel: travel.map(|o| o.map(TimeDelta::minutes)),
                    reminder: None,
                },
            )
    }

    /// Property names a change is allowed to touch.
    fn allowed(c: &EventChange) -> BTreeSet<String> {
        let mut s = with_common(&[]);
        if c.summary.is_some() {
            s.insert("SUMMARY".into());
        }
        if c.location.is_some() {
            s.insert("LOCATION".into());
            s.insert("X-APPLE-STRUCTURED-LOCATION".into());
        }
        if c.description.is_some() {
            s.insert("DESCRIPTION".into());
        }
        if c.timing.is_some() {
            s.extend(["DTSTART", "DTEND", "DURATION"].map(String::from));
        }
        if c.travel.is_some() {
            s.extend(
                [
                    "X-APPLE-TRAVEL-DURATION",
                    "X-APPLE-TRAVEL-ADVISORY-BEHAVIOR",
                ]
                .map(String::from),
            );
        }
        s
    }

    proptest! {
        #[test]
        fn random_change_parses_and_touches_only_its_lines(
            c in change(),
            fixture_idx in 0usize..6,
        ) {
            let name = ["apple-simple", "apple-full", "duration", "mozilla-tzid", "floating", "no-end"][fixture_idx];
            let before = fixture(name);
            let mut doc = Document::parse(&before).expect("parses");
            if apply_change(&mut doc, &Target::Master, &c, &ctx()).is_err() {
                return Ok(());
            }
            let after = doc.to_bytes();
            let _ = remap(&after);
            prop_assert_eq!(Document::parse(&after).expect("re-parse").to_bytes(), after.clone());
            let touched = diff(&before, &after).names();
            let ok = allowed(&c);
            prop_assert!(touched.is_subset(&ok), "{name}: touched {touched:?}, allowed {ok:?}");
        }
    }
}

/// Owner-only: `DAYFLOW_REAL_ICS=<dir> cargo test -p dayflow-ical --test edit -- --ignored`.
/// Edits every `.ics` in memory and checks the line diff: the title of a plain
/// event, or the title of the **second** occurrence of a series (a new override;
/// the master and every existing line stay byte-identical).
/// Nothing is sent anywhere and nothing is printed besides file names.
#[test]
#[ignore = "needs DAYFLOW_REAL_ICS"]
fn real_files_only_change_expected_lines() {
    let Ok(dir) = std::env::var("DAYFLOW_REAL_ICS") else {
        panic!("set DAYFLOW_REAL_ICS to a directory of .ics files");
    };
    let (mut plain, mut series) = (0, 0);
    for entry in std::fs::read_dir(&dir).expect("read dir").flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "ics") {
            continue;
        }
        let before = std::fs::read(&path).expect("read");
        let Ok(doc) = Document::parse(&before) else {
            continue;
        };
        assert_eq!(doc.to_bytes(), before, "round trip: {}", path.display());
        let Some(res) = std::str::from_utf8(&before)
            .ok()
            .and_then(|raw| {
                let cal = Url::parse("https://example.invalid/cal/").expect("url");
                parse_resource(raw, cal.clone(), cal, None).ok()
            })
            .flatten()
        else {
            continue; // no VEVENT (VTODO files) etc.
        };
        let mut doc = doc;
        if res.is_recurring() {
            let Some(rid) = second_occurrence(&res) else {
                continue;
            };
            let target = Target::Occurrence(rid.clone());
            if let Err(e) = apply_change(&mut doc, &target, &summary("Retitled"), &ctx()) {
                assert!(
                    matches!(e, EditError::UnsupportedRange),
                    "{}: {e}",
                    path.display()
                );
                continue;
            }
            let after = doc.to_bytes();
            check_new_override(&before, &after, &rid, &path);
            series += 1;
        } else {
            if apply_change(&mut doc, &Target::Master, &summary("Retitled"), &ctx()).is_err() {
                continue;
            }
            let names = diff(&before, &doc.to_bytes()).names();
            assert!(
                names.is_subset(&with_common(&["SUMMARY"])),
                "{}: {names:?}",
                path.display()
            );
            plain += 1;
        }
    }
    eprintln!("checked {plain} plain events, {series} series");
    assert!(plain + series > 0, "no .ics files found in {dir}");
}

/// `RECURRENCE-ID` of the second generated (not overridden) occurrence.
fn second_occurrence(res: &dayflow_core::EventResource) -> Option<EventTime> {
    let master = res.master.as_ref()?;
    let start = match &master.start {
        EventTime::Date(d) => EventTime::Floating(d.and_time(chrono::NaiveTime::MIN)),
        other => other.clone(),
    }
    .to_utc(&Ho_Chi_Minh)?;
    let range = (start, start + TimeDelta::days(3 * 366));
    let mut occ = dayflow_core::recur::expand(res, range, &Ho_Chi_Minh).occurrences;
    occ.retain(|o| !o.is_override);
    occ.sort_by_key(|o| o.start.to_utc(&Ho_Chi_Minh).unwrap_or(start));
    occ.get(1).and_then(|o| o.recurrence_id.clone())
}

/// Only lines were added (one `VEVENT`), nothing removed: the master, its
/// `X-*` lines and alarms are untouched; the new override maps back.
fn check_new_override(before: &[u8], after: &[u8], rid: &EventTime, path: &std::path::Path) {
    let d = diff(before, after);
    assert!(
        d.removed.is_empty(),
        "{}: removed {:?}",
        path.display(),
        d.removed.iter().map(|l| name_of(l)).collect::<Vec<_>>()
    );
    let count = |b: &[u8], what: &str| lines(b).iter().filter(|l| *l == what).count();
    assert_eq!(
        count(after, "BEGIN:VEVENT"),
        count(before, "BEGIN:VEVENT") + 1,
        "{}: one override added",
        path.display()
    );
    let r = remap(after);
    let ov = r
        .overrides
        .iter()
        .find(|o| o.summary == "Retitled")
        .unwrap_or_else(|| panic!("{}: override missing", path.display()));
    assert!(
        ov.recurrence_id
            .as_ref()
            .is_some_and(|x| x.to_utc(&Ho_Chi_Minh) == rid.to_utc(&Ho_Chi_Minh)
                || matches!((x, rid), (EventTime::Date(a), EventTime::Date(b)) if a == b)),
        "{}: wrong RECURRENCE-ID",
        path.display()
    );
    assert_eq!(ov.rrule, None, "{}", path.display());
    let master = r.master.as_ref().expect("master");
    assert_eq!(
        ov.alarms.len() + ov.broken_alarms as usize,
        master.alarms.len() + master.broken_alarms as usize,
        "{}: alarms copied",
        path.display()
    );
}

#[test]
fn whole_series_edit_is_refused() {
    let r = edit("apple-recurring", &Target::Master, &summary("x"));
    assert!(matches!(r, Err(EditError::WholeSeries)), "{r:?}");
}
