//! Integration tests against a local Radicale (OPS-1). All `#[ignore]`d.
//!
//! ```sh
//! eval "$(scripts/radicale-test.sh start)"      # sets DAYFLOW_TEST_RADICALE_URL
//! cargo test -p dayflow-caldav --test radicale -- --ignored --nocapture
//! scripts/radicale-test.sh stop
//! ```

use chrono::{TimeZone, Utc};
use dayflow_caldav::{
    CalDavClient, Credentials, Error, ErrorKind, NewEvent, SaveCtx, SaveError, SaveOp, TimeRange,
};
use dayflow_core::EventResource;
use dayflow_core::change::{EventChange, Target, Timing};
use url::Url;

fn base() -> Url {
    let raw = std::env::var("DAYFLOW_TEST_RADICALE_URL")
        .expect("run scripts/radicale-test.sh start and export DAYFLOW_TEST_RADICALE_URL");
    Url::parse(&raw).unwrap()
}

fn client_with(password: &str) -> CalDavClient {
    CalDavClient::new(
        base(),
        Credentials {
            username: "test".into(),
            password: password.into(),
        },
    )
    .unwrap()
}

fn client() -> CalDavClient {
    client_with("test")
}

fn range(from: (i32, u32, u32), to: (i32, u32, u32)) -> TimeRange {
    let d = |(y, m, d)| Utc.with_ymd_and_hms(y, m, d, 0, 0, 0).unwrap();
    TimeRange::new(d(from), d(to))
}

async fn calendar(name: &str) -> dayflow_core::Calendar {
    client()
        .discover()
        .await
        .unwrap()
        .calendars
        .into_iter()
        .find(|c| c.display_name == name)
        .unwrap_or_else(|| panic!("calendar {name} missing"))
}

#[tokio::test]
#[ignore]
async fn discover_lists_event_and_task_calendars() {
    let d = client().discover().await.unwrap();
    let names: Vec<_> = d
        .calendars
        .iter()
        .map(|c| c.display_name.as_str())
        .collect();
    assert_eq!(
        names,
        ["Personal", "Read only", "Scratch", "Todos", "Work"],
        "the VTODO-only calendar is kept (TODO-1)"
    );
    let todos = d
        .calendars
        .iter()
        .find(|c| c.display_name == "Todos")
        .unwrap();
    assert!(!todos.components.events && todos.components.todos);
    let personal = d
        .calendars
        .iter()
        .find(|c| c.display_name == "Personal")
        .unwrap();
    assert!(personal.components.events && personal.components.todos);
    let work = d
        .calendars
        .iter()
        .find(|c| c.display_name == "Work")
        .unwrap();
    assert_eq!(work.color.as_deref(), Some("#0969DA"));
    assert!(d.calendars.iter().all(|c| c.ctag.is_some()));
}

#[tokio::test]
#[ignore]
async fn recurring_event_from_before_the_range_is_returned() {
    // Master starts 2026-09-07; this week is a month later.
    let work = calendar("Work").await;
    let r = client()
        .fetch_events(&work.url, range((2026, 9, 28), (2026, 10, 5)))
        .await
        .unwrap();
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    assert!(
        r.resources
            .iter()
            .any(|e| e.uid == "11111111-2222-4333-8444-555555555555"),
        "recurring master missing: {:?}",
        r.resources.iter().map(|e| &e.uid).collect::<Vec<_>>()
    );
}

#[tokio::test]
#[ignore]
async fn empty_week_returns_nothing() {
    let work = calendar("Work").await;
    let r = client()
        .fetch_events(&work.url, range((2026, 12, 7), (2026, 12, 14)))
        .await
        .unwrap();
    assert!(r.resources.is_empty() && r.skipped.is_empty());
}

#[tokio::test]
#[ignore]
async fn wrong_password_is_unauthorized() {
    let err = client_with("nope").discover().await.unwrap_err();
    assert!(matches!(err, Error::Unauthorized), "{err}");
}

#[tokio::test]
#[ignore]
async fn put_changes_only_that_calendars_ctag() {
    let (work, personal) = (calendar("Work").await, calendar("Personal").await);
    let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Example//Dayflow Test//EN\r\n\
BEGIN:VEVENT\r\nUID:ctag-probe-0001\r\nDTSTAMP:20260901T010203Z\r\n\
DTSTART:20270101T090000Z\r\nDTEND:20270101T100000Z\r\nSUMMARY:ctag probe\r\n\
END:VEVENT\r\nEND:VCALENDAR\r\n";
    let url = work.url.join("ctag-probe.ics").unwrap();
    let put = reqwest::Client::new()
        .put(url.clone())
        .basic_auth("test", Some("test"))
        .header("Content-Type", "text/calendar; charset=utf-8")
        .body(ics)
        .send()
        .await
        .unwrap();
    assert!(put.status().is_success(), "PUT: {}", put.status());

    let after = client().discover().await.unwrap().calendars;
    let ctag = |name: &str, list: &[dayflow_core::Calendar]| {
        list.iter()
            .find(|c| c.display_name == name)
            .unwrap()
            .ctag
            .clone()
    };
    assert_ne!(ctag("Work", &after), work.ctag, "work ctag must change");
    assert_eq!(
        ctag("Personal", &after),
        personal.ctag,
        "personal ctag must not"
    );

    // Observation for `safe-write` (PRP §OPS-1): does Radicale keep our bytes?
    let got = reqwest::Client::new()
        .get(url.clone())
        .basic_auth("test", Some("test"))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    eprintln!("byte-identical after PUT/GET round trip: {}", got == ics);

    let _ = reqwest::Client::new()
        .delete(url)
        .basic_auth("test", Some("test"))
        .send()
        .await;
}

// ===================================================================
// safe-write (PRP): create / edit / delete / move against a real server.
// Every test works in the `Scratch` calendar with its own UID and cleans up.
// ===================================================================

use std::collections::BTreeSet;

use chrono_tz::Asia::Ho_Chi_Minh;

fn ctx() -> SaveCtx {
    SaveCtx {
        now: Utc::now(),
        local_tz: Ho_Chi_Minh,
    }
}

fn utc(y: i32, m: u32, d: u32, h: u32, mi: u32) -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(y, m, d, h, mi, 0).unwrap()
}

fn new_event(summary: &str) -> NewEvent {
    NewEvent {
        summary: summary.into(),
        location: Some("Room 1".into()),
        description: None,
        timing: Timing::Timed {
            start: utc(2027, 3, 1, 2, 0),
            end: utc(2027, 3, 1, 3, 0),
        },
        travel: None,
        reminder: Some(chrono::TimeDelta::minutes(15)),
    }
}

/// Creates an event through the save flow and returns the server's copy.
async fn create_in(c: &CalDavClient, cal: &Url, summary: &str) -> EventResource {
    c.save_op(
        None,
        &SaveOp::Create {
            calendar: cal.clone(),
            event: new_event(summary),
        },
        &ctx(),
    )
    .await
    .expect("create")
    .fresh
    .expect("read back")
}

async fn cleanup(c: &CalDavClient, r: &EventResource) {
    // Best effort: the resource may already be gone or moved.
    let fresh = c.get(&r.href).await;
    if let Ok(f) = fresh {
        let _ = c.delete(&r.href, f.etag.as_deref()).await;
    }
}

fn retitle(s: &str) -> SaveOp {
    SaveOp::Edit {
        target: Target::Master,
        change: EventChange {
            summary: Some(s.into()),
            ..Default::default()
        },
    }
}

/// Unfolded content lines of an `.ics` body, as a set (Radicale reorders lines).
fn line_set(body: &str) -> BTreeSet<String> {
    let mut out: Vec<String> = Vec::new();
    for l in body.split('\n') {
        let l = l.strip_suffix('\r').unwrap_or(l);
        if let Some(cont) = l.strip_prefix(' ')
            && let Some(last) = out.last_mut()
        {
            last.push_str(cont);
        } else if !l.is_empty() {
            out.push(l.to_owned());
        }
    }
    out.into_iter().collect()
}

#[tokio::test]
#[ignore]
async fn create_reads_back_and_a_second_create_with_the_same_name_conflicts() {
    let c = client();
    let scratch = calendar("Scratch").await;
    let r = create_in(&c, &scratch.url, "created by test").await;
    assert_eq!(r.master.as_ref().unwrap().summary, "created by test");
    assert!(r.etag.is_some());

    let name = r
        .href
        .path_segments()
        .unwrap()
        .next_back()
        .unwrap()
        .to_owned();
    let again = c.create(&scratch.url, &name, &r.raw).await.unwrap_err();
    assert!(matches!(again, Error::Conflict), "{again}");
    cleanup(&c, &r).await;
}

#[tokio::test]
#[ignore]
async fn edit_conflict_and_delete_rules_follow_the_etag() {
    let c = client();
    let scratch = calendar("Scratch").await;
    let v1 = create_in(&c, &scratch.url, "v1").await;

    // Right ETag: written, and the server hands out a new one.
    let v2 = c
        .save_op(Some(&v1), &retitle("v2"), &ctx())
        .await
        .expect("edit")
        .fresh
        .expect("fresh");
    assert_eq!(v2.master.as_ref().unwrap().summary, "v2");
    assert_ne!(v2.etag, v1.etag);

    // Stale ETag (the phone edited meanwhile): conflict with the server's copy, nothing written.
    let err = c
        .save_op(Some(&v1), &retitle("from the old copy"), &ctx())
        .await
        .unwrap_err();
    let SaveError::Conflict { fresh: Some(fresh) } = err else {
        panic!("expected conflict, got {err:?}");
    };
    assert_eq!(fresh.master.as_ref().unwrap().summary, "v2");
    assert_eq!(fresh.etag, v2.etag);

    // Stale delete: conflict too.
    let err = c
        .save_op(Some(&v1), &SaveOp::Delete, &ctx())
        .await
        .unwrap_err();
    assert!(
        matches!(err, SaveError::Conflict { fresh: Some(_) }),
        "{err:?}"
    );
    assert!(c.get(&v1.href).await.is_ok(), "still there");

    // Current ETag deletes; deleting again counts as done.
    c.save_op(Some(&v2), &SaveOp::Delete, &ctx())
        .await
        .expect("delete");
    assert!(matches!(
        c.get(&v1.href).await.unwrap_err(),
        Error::NotFound { .. }
    ));
    c.delete(&v1.href, v2.etag.as_deref())
        .await
        .expect("already gone is ok");

    // An edit of an event deleted elsewhere: conflict without a server copy.
    let err = c
        .save_op(Some(&v2), &retitle("x"), &ctx())
        .await
        .unwrap_err();
    assert!(
        matches!(err, SaveError::Conflict { fresh: None }),
        "{err:?}"
    );
}

#[tokio::test]
#[ignore]
async fn radicale_rewrites_the_file_but_every_line_survives() {
    // ICS-4: patch an Apple-style event, PUT, GET: compare as sets of unfolded lines.
    let c = client();
    let scratch = calendar("Scratch").await;
    let fixture = include_str!("../../dayflow-ical/tests/fixtures/apple-full.ics")
        .replace("44444444-5555-4666-8777-888888888888", "rt-apple-full-0001");
    let ok = c
        .create(&scratch.url, "rt-apple-full-0001.ics", &fixture)
        .await
        .expect("seed");
    let seeded = c.get(&ok.href).await.expect("get");
    let cur = dayflow_ical::parse_resource(
        &seeded.body,
        scratch.url.clone(),
        ok.href.clone(),
        seeded.etag,
    )
    .unwrap()
    .unwrap();

    let saved = c
        .save_op(Some(&cur), &retitle("Retitled by Dayflow"), &ctx())
        .await
        .expect("edit");
    let fresh = saved.fresh.expect("fresh");

    let (before, after) = (line_set(&seeded.body), line_set(&fresh.raw));
    let changed = ["SUMMARY:", "SEQUENCE:", "DTSTAMP:", "LAST-MODIFIED:"];
    for line in &before {
        if changed.iter().any(|p| line.starts_with(p)) {
            continue;
        }
        assert!(after.contains(line), "line lost in the round trip: {line}");
    }
    for want in ["SUMMARY:Retitled by Dayflow", "SEQUENCE:3"] {
        assert!(after.contains(want), "missing {want}");
    }
    cleanup(&c, &fresh).await;
}

#[tokio::test]
#[ignore]
async fn editing_and_deleting_one_occurrence_leaves_the_others() {
    use dayflow_core::EventTime;
    use dayflow_core::TzRef;
    use dayflow_core::recur::expand;

    let c = client();
    let scratch = calendar("Scratch").await;
    let fixture = include_str!("../../dayflow-ical/tests/fixtures/apple-recurring.ics")
        .replace("11111111-2222-4333-8444-555555555555", "rt-series-0001");
    let ok = c
        .create(&scratch.url, "rt-series-0001.ics", &fixture)
        .await
        .expect("seed");
    let seeded = c.get(&ok.href).await.expect("get");
    let cur = dayflow_ical::parse_resource(
        &seeded.body,
        scratch.url.clone(),
        ok.href.clone(),
        seeded.etag,
    )
    .unwrap()
    .unwrap();

    let rid = |day: u32| EventTime::Zoned {
        local: chrono::NaiveDate::from_ymd_opt(2026, 9, day)
            .and_then(|d| d.and_hms_opt(9, 0, 0))
            .unwrap(),
        tzid: "Asia/Ho_Chi_Minh".into(),
        tz: TzRef::Iana(Ho_Chi_Minh),
    };
    // Week of 2026-09-14: Mon 14 is EXDATE'd, Tue 15 is the moved override, Wed 16 / Thu 17 / Fri 18 are plain.
    let week = (utc(2026, 9, 13, 17, 0), utc(2026, 9, 19, 17, 0));
    let starts = |r: &EventResource| {
        let mut v: Vec<_> = expand(r, week, &Ho_Chi_Minh)
            .occurrences
            .iter()
            .filter_map(|o| o.start.to_utc(&Ho_Chi_Minh))
            .collect();
        v.sort();
        v
    };
    assert_eq!(
        starts(&cur),
        [
            utc(2026, 9, 15, 3, 0),
            utc(2026, 9, 16, 2, 0),
            utc(2026, 9, 17, 2, 0),
            utc(2026, 9, 18, 2, 0)
        ]
    );

    // Move Wednesday 16 to 14:00.
    let moved = c
        .save_op(
            Some(&cur),
            &SaveOp::Edit {
                target: Target::Occurrence(rid(16)),
                change: EventChange {
                    timing: Some(Timing::Timed {
                        start: utc(2026, 9, 16, 7, 0),
                        end: utc(2026, 9, 16, 7, 30),
                    }),
                    ..Default::default()
                },
            },
            &ctx(),
        )
        .await
        .expect("edit occurrence")
        .fresh
        .expect("fresh");
    // Tue 15 is the existing moved override (10:00 local), Wed 16 now at 14:00 local, Thu/Fri untouched.
    assert_eq!(
        starts(&moved),
        [
            utc(2026, 9, 15, 3, 0),
            utc(2026, 9, 16, 7, 0),
            utc(2026, 9, 17, 2, 0),
            utc(2026, 9, 18, 2, 0)
        ]
    );
    let master = moved.master.as_ref().unwrap();
    assert_eq!(master.rrule, cur.master.as_ref().unwrap().rrule);
    assert_eq!(master.exdates.len(), 5, "master untouched");

    // Delete Thursday 17.
    let gone = c
        .save_op(Some(&moved), &SaveOp::DeleteOccurrence(rid(17)), &ctx())
        .await
        .expect("delete occurrence")
        .fresh
        .expect("fresh");
    assert_eq!(
        starts(&gone),
        [
            utc(2026, 9, 15, 3, 0),
            utc(2026, 9, 16, 7, 0),
            utc(2026, 9, 18, 2, 0)
        ]
    );
    assert_eq!(gone.master.as_ref().unwrap().exdates.len(), 6);
    cleanup(&c, &gone).await;
}

#[tokio::test]
#[ignore]
async fn move_to_another_calendar_and_stale_etag_conflict() {
    let c = client();
    let (scratch, personal) = (calendar("Scratch").await, calendar("Personal").await);
    let r = create_in(&c, &scratch.url, "to move").await;

    // Stale ETag: refused before anything moves.
    let err = c
        .move_to(&r.href, Some("\"stale\""), &personal.url)
        .await
        .unwrap_err();
    assert!(matches!(err, Error::Conflict), "{err}");
    assert!(c.get(&r.href).await.is_ok(), "still in Scratch");

    let saved = c
        .save_op(
            Some(&r),
            &SaveOp::Move {
                dest: personal.url.clone(),
            },
            &ctx(),
        )
        .await
        .expect("move");
    let moved = saved.fresh.expect("fresh");
    assert!(moved.href.as_str().starts_with(personal.url.as_str()));
    assert!(matches!(
        c.get(&r.href).await.unwrap_err(),
        Error::NotFound { .. }
    ));
    cleanup(&c, &moved).await;
}

/// Radicale 3.9.3 accepts a `MOVE` whose `If-Match` does not match. Dayflow no
/// longer sends `MOVE` at all (DE010); kept as a record of the server quirk.
#[tokio::test]
#[ignore]
async fn radicale_ignores_if_match_on_move() {
    let c = client();
    let (scratch, personal) = (calendar("Scratch").await, calendar("Personal").await);
    let r = create_in(&c, &scratch.url, "move probe").await;
    let dest = personal
        .url
        .join(r.href.path_segments().unwrap().next_back().unwrap())
        .unwrap();

    let resp = reqwest::Client::new()
        .request(
            reqwest::Method::from_bytes(b"MOVE").unwrap(),
            r.href.clone(),
        )
        .basic_auth("test", Some("test"))
        .header("Destination", dest.as_str())
        .header("Overwrite", "F")
        .header("If-Match", "\"definitely-not-the-etag\"")
        .send()
        .await
        .unwrap();
    eprintln!("MOVE with a wrong If-Match: HTTP {}", resp.status());
    assert!(
        resp.status().is_success(),
        "Radicale now honours If-Match on MOVE (HTTP {}): simplify move_to",
        resp.status()
    );
    let moved = dayflow_core::EventResource { href: dest, ..r };
    cleanup(&c, &moved).await;
}

#[tokio::test]
#[ignore]
async fn write_to_a_read_only_calendar_is_forbidden_not_an_auth_failure() {
    let c = client();
    let ro = calendar("Read only").await;
    let err = c
        .save_op(
            None,
            &SaveOp::Create {
                calendar: ro.url.clone(),
                event: new_event("nope"),
            },
            &ctx(),
        )
        .await
        .unwrap_err();
    let SaveError::Dav(e) = &err else {
        panic!("expected a DAV error, got {err:?}");
    };
    assert!(matches!(e, Error::Forbidden), "{e}");
    assert_eq!(e.kind(), ErrorKind::Rejected, "must not read as Auth");

    // Reading still works, so the calendar does not look broken.
    let r = c
        .fetch_events(&ro.url, range((2026, 9, 28), (2026, 10, 5)))
        .await
        .unwrap();
    assert!(!r.resources.is_empty() || r.skipped.is_empty());
}

// ------------------------------------------------------------------ tasks

mod tasks {
    use chrono::{NaiveDate, TimeDelta};
    use dayflow_caldav::{TodoOp, TodoSaveError};
    use dayflow_core::{Components, NewTodo, TodoChange, TodoDue, TodoResource};

    use super::*;

    async fn cal(name: &str) -> dayflow_core::Calendar {
        calendar(name).await
    }

    fn day(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, d).unwrap()
    }

    #[tokio::test]
    #[ignore]
    async fn fetch_todos_returns_dated_tasks_and_drops_undated_and_events_ignore_them() {
        let todos = cal("Todos").await;
        assert!(!todos.components.events);
        let r = client()
            .fetch_calendar(
                &todos.url,
                range((2026, 12, 7), (2026, 12, 14)),
                todos.components,
            )
            .await
            .unwrap();
        assert!(r.resources.is_empty(), "no event REPORT on a task list");
        let names: Vec<_> = r.todos.iter().map(|t| t.data.summary.as_str()).collect();
        assert!(names.contains(&"Read a book"), "{names:?}");
        assert!(names.contains(&"Pay rent"), "{names:?}");
        assert!(
            !names.contains(&"Someday"),
            "undated tasks are dropped: {names:?}"
        );
        assert!(r.todos.iter().all(|t| t.etag.is_some()));
    }

    #[tokio::test]
    #[ignore]
    async fn a_calendar_with_both_returns_events_and_tasks_in_one_call() {
        let personal = cal("Personal").await;
        assert_eq!(personal.components, Components::default());
        let r = client()
            .fetch_calendar(
                &personal.url,
                range((2026, 9, 1), (2026, 12, 31)),
                personal.components,
            )
            .await
            .unwrap();
        assert!(!r.resources.is_empty());
    }

    async fn create_task(c: &CalDavClient, calendar: &Url, summary: &str) -> TodoResource {
        c.save_todo_op(
            None,
            &TodoOp::Create {
                calendar: calendar.clone(),
                todo: NewTodo {
                    summary: summary.into(),
                    description: None,
                    due: TodoDue::At(Utc.with_ymd_and_hms(2026, 12, 10, 3, 0, 0).unwrap()),
                    reminder: Some(TimeDelta::minutes(15)),
                },
            },
            &ctx(),
        )
        .await
        .expect("create")
        .fresh
        .expect("fresh")
    }

    #[tokio::test]
    #[ignore]
    async fn create_tick_untick_move_and_delete_follow_the_etag() {
        let c = client();
        let todos = cal("Todos").await;
        let v1 = create_task(&c, &todos.url, "task from test").await;
        assert!(v1.etag.is_some());
        assert_eq!(v1.data.alarms.len(), 1);

        let done = c
            .save_todo_op(
                Some(&v1),
                &TodoOp::Edit(TodoChange {
                    done: Some(true),
                    ..Default::default()
                }),
                &ctx(),
            )
            .await
            .expect("tick")
            .fresh
            .expect("fresh");
        assert!(done.data.is_done());
        assert!(done.data.completed.is_some());
        assert_ne!(done.etag, v1.etag);

        // The stale copy loses: conflict, with the server's version.
        let err = c
            .save_todo_op(
                Some(&v1),
                &TodoOp::Edit(TodoChange {
                    summary: Some("from the old copy".into()),
                    ..Default::default()
                }),
                &ctx(),
            )
            .await
            .unwrap_err();
        match err {
            TodoSaveError::Conflict { fresh: Some(f) } => assert!(f.data.is_done()),
            other => panic!("{other:?}"),
        }

        let moved = c
            .save_todo_op(
                Some(&done),
                &TodoOp::Edit(TodoChange {
                    done: Some(false),
                    due: Some(TodoDue::Date(day(11))),
                    ..Default::default()
                }),
                &ctx(),
            )
            .await
            .expect("move")
            .fresh
            .expect("fresh");
        assert!(!moved.data.is_done());
        assert!(moved.data.completed.is_none());
        assert!(matches!(
            moved.data.due,
            Some(dayflow_core::EventTime::Date(d)) if d == day(11)
        ));

        c.save_todo_op(Some(&moved), &TodoOp::Delete, &ctx())
            .await
            .expect("delete");
        let gone = c
            .fetch_todos(&todos.url, range((2026, 12, 1), (2026, 12, 31)))
            .await
            .unwrap();
        assert!(
            gone.todos.iter().all(|t| t.uid != moved.uid),
            "deleted on the server"
        );
    }

    #[tokio::test]
    #[ignore]
    async fn a_task_created_here_has_a_time_the_server_filters_on() {
        let c = client();
        let todos = cal("Todos").await;
        let t = create_task(&c, &todos.url, "filter me").await;
        let inside = c
            .fetch_todos(&todos.url, range((2026, 12, 9), (2026, 12, 12)))
            .await
            .unwrap();
        assert!(inside.todos.iter().any(|x| x.uid == t.uid));
        let outside = c
            .fetch_todos(&todos.url, range((2027, 3, 1), (2027, 3, 8)))
            .await
            .unwrap();
        assert!(
            outside.todos.iter().all(|x| x.uid != t.uid),
            "a dated task is out of an unrelated range"
        );
        c.save_todo_op(Some(&t), &TodoOp::Delete, &ctx())
            .await
            .unwrap();
    }
}
