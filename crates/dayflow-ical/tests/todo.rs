//! TODO-2: map, patch and create `VTODO` resources.

use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use chrono_tz::Asia::Ho_Chi_Minh;
use dayflow_core::{EventTime, NewTodo, TodoChange, TodoDue, TodoResource, TodoStatus};
use dayflow_ical::{
    Document, EditError, WriteCtx, apply_todo_change, new_todo, parse_resource, parse_todo_resource,
};
use url::Url;

fn raw(name: &str) -> String {
    let path = format!("{}/tests/fixtures/{name}.ics", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {path}: {e}"))
}

fn load(name: &str) -> TodoResource {
    let cal = Url::parse("https://example.invalid/dav/cal/").expect("url");
    let href = cal.join(&format!("{name}.ics")).expect("url");
    parse_todo_resource(&raw(name), cal, href, Some("\"e\"".into()))
        .unwrap_or_else(|e| panic!("{name}: {e}"))
        .unwrap_or_else(|| panic!("{name}: no VTODO"))
}

fn ctx() -> WriteCtx {
    WriteCtx {
        now: utc(2026, 12, 7, 3, 0),
        local_tz: Ho_Chi_Minh,
    }
}

fn utc(y: i32, m: u32, d: u32, h: u32, mi: u32) -> DateTime<Utc> {
    NaiveDate::from_ymd_opt(y, m, d)
        .and_then(|d| d.and_hms_opt(h, mi, 0))
        .expect("datetime")
        .and_utc()
}

/// Instant for a wall time in Ho Chi Minh (UTC+7).
fn hcm(y: i32, m: u32, d: u32, h: u32, mi: u32) -> DateTime<Utc> {
    utc(y, m, d, h, mi) - TimeDelta::hours(7)
}

fn patched(name: &str, change: &TodoChange) -> String {
    let mut doc = Document::parse(raw(name).as_bytes()).expect("parse");
    apply_todo_change(&mut doc, change, &ctx()).expect("apply");
    String::from_utf8(doc.to_bytes()).expect("utf8")
}

/// Lines that differ between two bodies (order ignored).
fn changed(before: &str, after: &str) -> (Vec<String>, Vec<String>) {
    let b: Vec<&str> = before.lines().collect();
    let a: Vec<&str> = after.lines().collect();
    let removed = b.iter().filter(|l| !a.contains(l)).map(|l| l.to_string());
    let added = a.iter().filter(|l| !b.contains(l)).map(|l| l.to_string());
    (removed.collect(), added.collect())
}

#[test]
fn every_todo_fixture_round_trips_byte_for_byte() {
    for name in [
        "todo-timed",
        "todo-done",
        "todo-allday",
        "todo-recurring",
        "todo-undated",
        "vtodo-only",
    ] {
        let doc = Document::parse(raw(name).as_bytes()).expect("parse");
        assert_eq!(doc.to_bytes(), raw(name).into_bytes(), "{name}");
    }
}

#[test]
fn maps_a_timed_todo() {
    let t = load("todo-timed");
    assert_eq!(t.uid, "44444444-5555-4666-8777-888888888888");
    assert_eq!(t.data.summary, "Read a book");
    assert_eq!(t.data.status, TodoStatus::NeedsAction);
    assert!(t.warnings.is_empty(), "{:?}", t.warnings);
    assert_eq!(t.data.alarms.len(), 1);
    assert_eq!(
        dayflow_core::todo::reminder_before(&t.data),
        Some(TimeDelta::minutes(15))
    );
    let (local, all_day) = t.data.local_when(&Ho_Chi_Minh).expect("when");
    assert!(!all_day);
    assert_eq!(local.to_string(), "2026-12-09 22:30:00");
}

#[test]
fn maps_done_allday_recurring_and_undated() {
    let d = load("todo-done");
    assert_eq!(d.data.status, TodoStatus::Completed);
    assert_eq!(
        d.data.completed,
        Some(utc(2026, 9, 23, 12, 40) + TimeDelta::seconds(21))
    );
    assert_eq!(d.data.percent, Some(100));

    let a = load("todo-allday");
    assert!(matches!(a.data.due, Some(EventTime::Date(_))));
    assert_eq!(a.data.description.as_deref(), Some("Line one\nline two"));

    assert!(load("todo-recurring").data.is_recurring());
    assert!(load("todo-undated").data.when().is_none());
}

#[test]
fn an_event_file_is_not_a_todo_and_vice_versa() {
    let cal = Url::parse("https://example.invalid/dav/cal/").expect("url");
    let h = cal.join("x.ics").expect("url");
    let ev = std::fs::read_to_string(format!(
        "{}/tests/fixtures/apple-simple.ics",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("read");
    assert!(
        parse_todo_resource(&ev, cal.clone(), h.clone(), None)
            .expect("parse")
            .is_none()
    );
    assert!(
        parse_resource(&raw("todo-timed"), cal, h, None)
            .expect("parse")
            .is_none()
    );
}

#[test]
fn tick_changes_only_status_completed_percent_and_stamps() {
    let before = raw("todo-timed");
    let after = patched(
        "todo-timed",
        &TodoChange {
            done: Some(true),
            ..Default::default()
        },
    );
    let (removed, added) = changed(&before, &after);
    assert_eq!(
        removed,
        [
            "DTSTAMP:20260908T150000Z",
            "LAST-MODIFIED:20260908T150000Z",
            "SEQUENCE:0",
            "STATUS:NEEDS-ACTION"
        ]
    );
    assert!(added.contains(&"STATUS:COMPLETED".to_owned()));
    assert!(added.contains(&"COMPLETED:20261207T030000Z".to_owned()));
    assert!(added.contains(&"PERCENT-COMPLETE:100".to_owned()));
    assert!(added.contains(&"SEQUENCE:1".to_owned()));
    // The Apple extras and the alarm are untouched.
    assert!(after.contains("X-APPLE-SORT-ORDER:1"));
    assert!(after.contains("TRIGGER:-PT15M"));
}

#[test]
fn untick_removes_completed_and_percent() {
    let after = patched(
        "todo-done",
        &TodoChange {
            done: Some(false),
            ..Default::default()
        },
    );
    assert!(after.contains("STATUS:NEEDS-ACTION"));
    assert!(!after.contains("COMPLETED:"));
    assert!(!after.contains("PERCENT-COMPLETE"));
    let t = parse_todo_resource(
        &after,
        Url::parse("https://e.invalid/c/").expect("url"),
        Url::parse("https://e.invalid/c/x.ics").expect("url"),
        None,
    )
    .expect("parse")
    .expect("todo");
    assert_eq!(t.data.status, TodoStatus::NeedsAction);
}

#[test]
fn empty_change_keeps_every_byte() {
    let before = raw("todo-timed");
    assert_eq!(patched("todo-timed", &TodoChange::default()), before);
}

#[test]
fn moving_a_timed_todo_moves_due_and_dtstart_in_the_same_zone() {
    let after = patched(
        "todo-timed",
        &TodoChange {
            due: Some(TodoDue::At(hcm(2026, 12, 10, 9, 0))),
            ..Default::default()
        },
    );
    assert!(after.contains("DUE;TZID=Asia/Ho_Chi_Minh:20261210T090000"));
    assert!(after.contains("DTSTART;TZID=Asia/Ho_Chi_Minh:20261210T090000"));
    assert!(!after.contains("20261209T223000"));
    assert_eq!(after.matches("BEGIN:VTIMEZONE").count(), 1);
}

#[test]
fn all_day_to_timed_adds_a_vtimezone_and_back() {
    let timed = patched(
        "todo-allday",
        &TodoChange {
            due: Some(TodoDue::At(hcm(2026, 12, 10, 14, 30))),
            ..Default::default()
        },
    );
    assert!(timed.contains("DUE;TZID=Asia/Ho_Chi_Minh:20261210T143000"));
    assert!(timed.contains("BEGIN:VTIMEZONE"));
    assert!(!timed.contains("VALUE=DATE"));

    let mut doc = Document::parse(timed.as_bytes()).expect("parse");
    apply_todo_change(
        &mut doc,
        &TodoChange {
            due: Some(TodoDue::Date(
                NaiveDate::from_ymd_opt(2026, 12, 11).expect("d"),
            )),
            ..Default::default()
        },
        &ctx(),
    )
    .expect("apply");
    let back = String::from_utf8(doc.to_bytes()).expect("utf8");
    assert!(back.contains("DUE;VALUE=DATE:20261211"));
    assert!(back.contains("DTSTART;VALUE=DATE:20261211"));
}

#[test]
fn title_notes_and_reminder_edits() {
    let after = patched(
        "todo-timed",
        &TodoChange {
            summary: Some("Read, then sleep".into()),
            description: Some(Some("a\nb".into())),
            reminder: Some(Some(TimeDelta::hours(1))),
            ..Default::default()
        },
    );
    assert!(after.contains("SUMMARY:Read\\, then sleep"));
    assert!(after.contains("DESCRIPTION:a\\nb"));
    assert!(after.contains("TRIGGER:-PT1H"));
    assert_eq!(after.matches("BEGIN:VALARM").count(), 1);

    let none = patched(
        "todo-timed",
        &TodoChange {
            reminder: Some(None),
            ..Default::default()
        },
    );
    assert!(!none.contains("VALARM"));
}

#[test]
fn a_repeating_todo_is_never_written() {
    let mut doc = Document::parse(raw("todo-recurring").as_bytes()).expect("parse");
    let before = doc.to_bytes();
    let err = apply_todo_change(
        &mut doc,
        &TodoChange {
            done: Some(true),
            ..Default::default()
        },
        &ctx(),
    )
    .unwrap_err();
    assert_eq!(err, EditError::WholeSeries);
    assert_eq!(doc.to_bytes(), before);
}

#[test]
fn new_timed_todo_is_written_like_the_iphone_does() {
    let n = new_todo(
        &NewTodo {
            summary: "Call Mom".into(),
            description: None,
            due: TodoDue::At(hcm(2026, 12, 12, 19, 0)),
            reminder: Some(TimeDelta::minutes(30)),
        },
        &ctx(),
    );
    assert!(n.file_name.ends_with(".ics") && n.file_name.starts_with(&n.uid));
    assert!(n.body.contains("BEGIN:VTIMEZONE"));
    assert!(
        n.body
            .contains("DUE;TZID=Asia/Ho_Chi_Minh:20261212T190000\r\n")
    );
    assert!(
        n.body
            .contains("DTSTART;TZID=Asia/Ho_Chi_Minh:20261212T190000\r\n")
    );
    assert!(n.body.contains("STATUS:NEEDS-ACTION\r\n"));
    assert!(n.body.contains("TRIGGER:-PT30M"));
    let t = parse_todo_resource(
        &n.body,
        Url::parse("https://e.invalid/c/").expect("url"),
        Url::parse("https://e.invalid/c/x.ics").expect("url"),
        None,
    )
    .expect("parse")
    .expect("todo");
    assert_eq!(t.uid, n.uid);
    assert_eq!(
        t.data.due.as_ref().and_then(|d| d.to_utc(&Ho_Chi_Minh)),
        Some(hcm(2026, 12, 12, 19, 0))
    );
}

#[test]
fn new_all_day_todo_has_no_timezone_and_no_reminder() {
    let n = new_todo(
        &NewTodo {
            summary: "Pay rent".into(),
            description: Some("note".into()),
            due: TodoDue::Date(NaiveDate::from_ymd_opt(2026, 12, 15).expect("d")),
            reminder: Some(TimeDelta::minutes(30)),
        },
        &ctx(),
    );
    assert!(!n.body.contains("VTIMEZONE"));
    assert!(!n.body.contains("VALARM"));
    assert!(n.body.contains("DUE;VALUE=DATE:20261215\r\n"));
    assert!(n.body.contains("DESCRIPTION:note"));
}
