//! `Writes` against a fake server (wiremock), like `save.rs` in caldav: the
//! real `prepare` + `save`, then `finish` on a real `SyncState`.

use chrono::TimeZone;
use chrono_tz::Asia::Ho_Chi_Minh;
use dayflow_caldav::{Credentials, SyncStatus, TimeRange};
use dayflow_core::Calendar;
use dayflow_core::change::{EventChange, Target};
use wiremock::matchers::{body_string_contains, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::*;

const SIMPLE: &str = include_str!("../../../dayflow-ical/tests/fixtures/apple-simple.ics");

struct Env {
    server: MockServer,
    client: CalDavClient,
    sync: SyncState,
    writes: Writes,
}

fn cal_url(server: &MockServer, name: &str) -> Url {
    Url::parse(&format!("{}/{name}/", server.uri())).expect("url")
}

fn resource(server: &MockServer, cal: &str, etag: Option<&str>, raw: &str) -> EventResource {
    let c = cal_url(server, cal);
    dayflow_ical::parse_resource(
        raw,
        c.clone(),
        c.join("e.ics").expect("url"),
        etag.map(str::to_owned),
    )
    .expect("parses")
    .expect("event")
}

async fn env() -> Env {
    let server = MockServer::start().await;
    let client = CalDavClient::new(
        Url::parse(&server.uri()).expect("url"),
        Credentials {
            username: "a".into(),
            password: "b".into(),
        },
    )
    .expect("client");
    let day = |d| Utc.with_ymd_and_hms(2026, 9, d, 0, 0, 0).unwrap();
    let mut sync = SyncState::new(TimeRange::new(day(28), day(30)));
    sync.start();
    let cals: Vec<Calendar> = ["c", "d"]
        .iter()
        .map(|n| Calendar {
            url: cal_url(&server, n),
            display_name: (*n).into(),
            color: None,
            ctag: Some("1".into()),
            components: dayflow_core::Components::EVENTS_ONLY,
        })
        .collect();
    let acts = sync.on_calendars(cals, sync.list_generation(), day(1));
    for a in acts {
        if let SyncAction::Fetch {
            calendar,
            range,
            generation,
            ..
        } = a
        {
            let res = if calendar.path() == "/c/" {
                vec![resource(&server, "c", Some("\"e1\""), SIMPLE)]
            } else {
                vec![]
            };
            sync.on_events(&calendar, range, generation, res, day(1));
        }
    }
    assert!(matches!(sync.status, SyncStatus::Synced { .. }));
    Env {
        server,
        client,
        sync,
        writes: Writes::default(),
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

fn cached(e: &Env) -> EventResource {
    e.sync.resources().next().cloned().expect("cached event")
}

fn title(e: &Env) -> Vec<String> {
    e.writes
        .pending
        .overlay(e.sync.resources())
        .filter_map(|r| r.master.as_ref().map(|m| m.summary.clone()))
        .collect()
}

async fn go(
    e: &mut Env,
    op: SaveOp,
    current: Option<&EventResource>,
    then_move: Option<Url>,
) -> (Reaction, Vec<SyncAction>) {
    let (id, send) = e
        .writes
        .begin(op, current, Origin::Form, then_move, Ho_Chi_Minh)
        .expect("prepared");
    let result = run(e.client.clone(), send, Ho_Chi_Minh).await;
    e.writes.finish(id, result, &mut e.sync).expect("known job")
}

fn put_ok(etag: &str) -> Mock {
    Mock::given(method("PUT"))
        .and(path("/c/e.ics"))
        .respond_with(ResponseTemplate::new(204).insert_header("ETag", etag))
}

/// The client reads one resource with a `calendar-multiget` REPORT on its
/// collection (never `GET`, which a proxy may cache).
fn get(p: &str, body: &str, etag: &str) -> Mock {
    let esc = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let collection = &p[..=p.rfind('/').expect("path has a slash")];
    Mock::given(method("REPORT"))
        .and(path(collection))
        .and(body_string_contains(p))
        .respond_with(ResponseTemplate::new(207).set_body_string(format!(
            r#"<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:response><d:href>{p}</d:href><d:propstat><d:prop><d:getetag>{}</d:getetag><c:calendar-data>{}</c:calendar-data></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"#,
            esc(etag),
            esc(body)
        )))
}

#[tokio::test]
async fn edit_ok_commits_and_upserts_the_fresh_copy() {
    let mut e = env().await;
    let cur = cached(&e);
    Mock::given(method("PUT"))
        .and(path("/c/e.ics"))
        .and(header("If-Match", "\"e1\""))
        .respond_with(ResponseTemplate::new(204).insert_header("ETag", "\"e2\""))
        .mount(&e.server)
        .await;
    get("/c/e.ics", &SIMPLE.replace("Dentist", "Nha sĩ"), "\"e2\"")
        .mount(&e.server)
        .await;
    let (id, send) = e
        .writes
        .begin(
            retitle("Nha sĩ"),
            Some(&cur),
            Origin::Form,
            None,
            Ho_Chi_Minh,
        )
        .expect("prepared");
    // Optimistic: the overlay shows the new title before the server answers.
    assert_eq!(title(&e), vec!["Nha sĩ"]);
    assert!(e.writes.is_pending(&cur.href));
    let result = run(e.client.clone(), send, Ho_Chi_Minh).await;
    let (r, actions) = e.writes.finish(id, result, &mut e.sync).expect("job");
    assert!(actions.is_empty());
    match r {
        Reaction::Done {
            origin: Origin::Form,
            key: Some(k),
            then_move: None,
        } => assert_eq!(k.href, cur.href),
        other => panic!("{other:?}"),
    }
    assert_eq!(cached(&e).etag.as_deref(), Some("\"e2\""));
    assert!(!e.writes.is_pending(&cur.href));
    // A second result for the same job is stale.
    assert!(
        e.writes
            .finish(id, Err(SaveError::Dav(Error::Timeout)), &mut e.sync)
            .is_none()
    );
}

#[tokio::test]
async fn read_back_failure_keeps_the_write_and_reloads() {
    let mut e = env().await;
    let cur = cached(&e);
    put_ok("\"e2\"").mount(&e.server).await;
    Mock::given(method("REPORT"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&e.server)
        .await;
    let (r, actions) = go(&mut e, retitle("Nha sĩ"), Some(&cur), None).await;
    assert!(matches!(r, Reaction::Done { .. }));
    assert!(!actions.is_empty(), "V10: refresh");
    let c = cached(&e);
    assert_eq!(c.etag, None);
    assert_eq!(c.master.expect("m").summary, "Nha sĩ");
    // V10: the next save reads the ETag first (no optimistic layer).
    let (_, send) = e
        .writes
        .begin(
            retitle("x"),
            Some(&cached(&e)),
            Origin::Form,
            None,
            Ho_Chi_Minh,
        )
        .expect("started");
    assert!(matches!(send, Send::SaveOp { .. }));
}

#[tokio::test]
async fn conflict_rolls_back_and_loads_the_server_copy() {
    let mut e = env().await;
    let cur = cached(&e);
    Mock::given(method("PUT"))
        .respond_with(ResponseTemplate::new(412))
        .mount(&e.server)
        .await;
    get("/c/e.ics", &SIMPLE.replace("Dentist", "Theirs"), "\"e9\"")
        .mount(&e.server)
        .await;
    let (r, _) = go(&mut e, retitle("Mine"), Some(&cur), None).await;
    match r {
        Reaction::Conflict {
            origin: Origin::Form,
            fresh: Some(f),
        } => assert_eq!(f.etag.as_deref(), Some("\"e9\"")),
        other => panic!("{other:?}"),
    }
    assert_eq!(
        title(&e),
        vec!["Theirs"],
        "layer dropped, cache has the fresh copy"
    );
}

#[tokio::test]
async fn save_uses_the_snapshot_etag_not_the_newer_cache() {
    // V2: refresh brought "e5" while the form (snapshot "e1") was open.
    let mut e = env().await;
    let snapshot = cached(&e);
    let mut newer = snapshot.clone();
    newer.etag = Some("\"e5\"".into());
    e.sync.upsert(newer);
    Mock::given(method("PUT"))
        .and(header("If-Match", "\"e1\""))
        .respond_with(ResponseTemplate::new(412))
        .mount(&e.server)
        .await;
    get("/c/e.ics", SIMPLE, "\"e5\"").mount(&e.server).await;
    let (r, _) = go(&mut e, retitle("Mine"), Some(&snapshot), None).await;
    assert!(
        matches!(r, Reaction::Conflict { fresh: Some(_), .. }),
        "{r:?}"
    );
}

#[tokio::test]
async fn edit_then_move_hands_the_fresh_copy_to_the_move() {
    let mut e = env().await;
    let cur = cached(&e);
    let dest = cal_url(&e.server, "d");
    put_ok("\"e2\"").mount(&e.server).await;
    get("/c/e.ics", &SIMPLE.replace("Dentist", "Nha sĩ"), "\"e2\"")
        .mount(&e.server)
        .await;
    let (r, _) = go(&mut e, retitle("Nha sĩ"), Some(&cur), Some(dest.clone())).await;
    let (to, fresh) = match r {
        Reaction::Done {
            then_move: Some(m), ..
        } => m,
        other => panic!("{other:?}"),
    };
    assert_eq!(to, dest);
    assert_eq!(fresh.etag.as_deref(), Some("\"e2\""));

    // The move: ETag check by read, PUT into the destination, DELETE the
    // source, then a read at the new href (DE010: never MOVE).
    Mock::given(method("PUT"))
        .and(path("/d/e.ics"))
        .respond_with(ResponseTemplate::new(201))
        .mount(&e.server)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/c/e.ics"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&e.server)
        .await;
    get("/d/e.ics", &SIMPLE.replace("Dentist", "Nha sĩ"), "\"e3\"")
        .mount(&e.server)
        .await;
    let (r, _) = go(
        &mut e,
        SaveOp::Move { dest: dest.clone() },
        Some(&fresh),
        None,
    )
    .await;
    match r {
        Reaction::Done { key: Some(k), .. } => assert_eq!(k.href, dest.join("e.ics").expect("u")),
        other => panic!("{other:?}"),
    }
    let hrefs: Vec<String> = e
        .sync
        .resources()
        .map(|r| r.href.path().to_owned())
        .collect();
    assert_eq!(hrefs, vec!["/d/e.ics"], "old href removed, new one cached");
}

#[tokio::test]
async fn move_into_a_calendar_that_has_the_file_says_so() {
    let mut e = env().await;
    let cur = cached(&e);
    get("/c/e.ics", SIMPLE, "\"e1\"").mount(&e.server).await;
    Mock::given(method("PUT"))
        .and(path("/d/e.ics"))
        .respond_with(ResponseTemplate::new(412))
        .mount(&e.server)
        .await;
    let dest = cal_url(&e.server, "d");
    let (r, _) = go(&mut e, SaveOp::Move { dest }, Some(&cur), None).await;
    match r {
        Reaction::Failed { failure, .. } => {
            assert_eq!(failure, Failure::MoveExists);
            assert_eq!(failure.message(Some("Nhà")), "Lịch “Nhà” đã có event này.");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(cached(&e).href, cur.href, "nothing moved");
}

#[tokio::test]
async fn refusals_map_to_their_own_messages() {
    for (status, want) in [
        (403, Failure::ReadOnly),
        (400, Failure::Rejected(Some(400))),
        (503, Failure::Unreachable(ErrorKind::Server)),
    ] {
        let mut e = env().await;
        let cur = cached(&e);
        Mock::given(method("PUT"))
            .respond_with(ResponseTemplate::new(status))
            .mount(&e.server)
            .await;
        let (r, _) = go(&mut e, retitle("x"), Some(&cur), None).await;
        match r {
            Reaction::Failed { failure, .. } => assert_eq!(failure, want, "{status}"),
            other => panic!("{status}: {other:?}"),
        }
        assert!(
            matches!(e.sync.status, SyncStatus::Synced { .. }),
            "{status}"
        );
        assert_eq!(title(&e), vec!["Dentist"], "{status}: rolled back");
    }
}

#[tokio::test]
async fn unauthorized_write_blocks_sync() {
    let mut e = env().await;
    let cur = cached(&e);
    Mock::given(method("PUT"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&e.server)
        .await;
    let (r, _) = go(&mut e, retitle("x"), Some(&cur), None).await;
    assert!(matches!(
        r,
        Reaction::Failed {
            failure: Failure::Auth,
            ..
        }
    ));
    assert_eq!(e.sync.status, SyncStatus::AuthFailed);
}

#[tokio::test]
async fn edit_of_a_vanished_event_is_a_deleted_conflict() {
    let mut e = env().await;
    let cur = cached(&e);
    Mock::given(method("PUT"))
        .respond_with(ResponseTemplate::new(404))
        .mount(&e.server)
        .await;
    let (r, _) = go(&mut e, retitle("x"), Some(&cur), None).await;
    assert!(matches!(r, Reaction::Conflict { fresh: None, .. }), "{r:?}");
    assert_eq!(e.sync.resources().count(), 0, "V13: removed from the cache");
}

#[tokio::test]
async fn network_error_is_retryable_from_a_notice() {
    let mut e = env().await;
    let cur = cached(&e);
    let (id, send) = e
        .writes
        .begin(SaveOp::Delete, Some(&cur), Origin::Quick, None, Ho_Chi_Minh)
        .expect("prepared");
    assert!(title(&e).is_empty(), "optimistic delete hides the event");
    drop(send);
    let (r, _) = e
        .writes
        .finish(id, Err(SaveError::Dav(Error::Timeout)), &mut e.sync)
        .expect("job");
    match r {
        Reaction::Failed {
            origin: Origin::Quick,
            failure,
            retry: Some((SaveOp::Delete, Some(before))),
            ..
        } => {
            assert!(failure.retryable());
            assert_eq!(before.href, cur.href);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(title(&e), vec!["Dentist"], "the chip comes back");
}

#[tokio::test]
async fn delete_ok_removes_from_the_cache() {
    let mut e = env().await;
    let cur = cached(&e);
    Mock::given(method("DELETE"))
        .and(header("If-Match", "\"e1\""))
        .respond_with(ResponseTemplate::new(204))
        .mount(&e.server)
        .await;
    let (r, _) = go(&mut e, SaveOp::Delete, Some(&cur), None).await;
    assert!(matches!(r, Reaction::Done { key: None, .. }));
    assert_eq!(e.sync.resources().count(), 0);
}

#[tokio::test]
async fn create_shows_the_new_event_and_selects_it() {
    let mut e = env().await;
    let calendar = cal_url(&e.server, "d");
    let event = dayflow_caldav::NewEvent {
        summary: "Mới".into(),
        location: None,
        description: None,
        timing: dayflow_core::change::Timing::AllDay {
            first: chrono::NaiveDate::from_ymd_opt(2026, 9, 29).expect("d"),
            last: chrono::NaiveDate::from_ymd_opt(2026, 9, 29).expect("d"),
        },
        travel: None,
        reminder: None,
    };
    let op = SaveOp::Create {
        calendar: calendar.clone(),
        event,
    };
    let (id, send) = e
        .writes
        .begin(op, None, Origin::Form, None, Ho_Chi_Minh)
        .expect("prepared");
    assert!(title(&e).contains(&"Mới".to_owned()), "optimistic create");
    let href = match &send {
        Send::Prepared(p) => p.after_href().cloned().expect("href"),
        Send::SaveOp { .. } => panic!("create is prepared"),
    };
    Mock::given(method("PUT"))
        .and(header("If-None-Match", "*"))
        .respond_with(ResponseTemplate::new(201).insert_header("ETag", "\"n1\""))
        .mount(&e.server)
        .await;
    let body = match &send {
        Send::Prepared(p) => p.after.as_ref().map(|a| a.raw.clone()).expect("raw"),
        Send::SaveOp { .. } => unreachable!(),
    };
    get(href.path(), &body, "\"n1\"").mount(&e.server).await;
    let result = run(e.client.clone(), send, Ho_Chi_Minh).await;
    let (r, _) = e.writes.finish(id, result, &mut e.sync).expect("job");
    match r {
        Reaction::Done { key: Some(k), .. } => assert_eq!(k.href, href),
        other => panic!("{other:?}"),
    }
    assert_eq!(e.sync.resources().count(), 2);
}

#[test]
fn patch_errors_classify() {
    let c = |e: EditError| match classify(Kind::Edit, Err(SaveError::Edit(e))) {
        Outcome::Failed(f) => f,
        other => panic!("{other:?}"),
    };
    assert_eq!(c(EditError::UnsupportedRange), Failure::UnsupportedRange);
    assert_eq!(c(EditError::MultipleAlarms), Failure::Stale);
    assert_eq!(c(EditError::OccurrenceGone), Failure::Stale);
    assert_eq!(c(EditError::WholeSeries), Failure::Bug);
    assert_eq!(
        Failure::Rejected(Some(409)).message(None),
        "Server không nhận bản ghi (HTTP 409)."
    );
}

fn duplicate_op(e: &Env) -> SaveOp {
    let at = |h| Utc.with_ymd_and_hms(2026, 9, 29, h, 0, 0).unwrap();
    SaveOp::Duplicate {
        calendar: cal_url(&e.server, "c"),
        from: Target::Master,
        timing: dayflow_core::change::Timing::Timed {
            start: at(2),
            end: at(3),
        },
    }
}

#[tokio::test]
async fn duplicate_keeps_the_source_visible_and_editable() {
    let mut e = env().await;
    let cur = cached(&e);
    let (id, send) = e
        .writes
        .begin(
            duplicate_op(&e),
            Some(&cur),
            Origin::Quick,
            None,
            Ho_Chi_Minh,
        )
        .expect("prepared");
    assert!(matches!(send, Send::Prepared(_)));
    let shown: Vec<_> = e
        .writes
        .pending
        .overlay(e.sync.resources())
        .map(|r| r.href.clone())
        .collect();
    assert_eq!(shown.len(), 2, "source and copy both shown");
    assert!(shown.contains(&cur.href));
    assert!(!e.writes.is_pending(&cur.href));
    // The new file already exists (412 on If-None-Match): the source stays cached.
    Mock::given(method("PUT"))
        .and(header("If-None-Match", "*"))
        .respond_with(ResponseTemplate::new(412))
        .mount(&e.server)
        .await;
    let result = run(e.client.clone(), send, Ho_Chi_Minh).await;
    e.writes.finish(id, result, &mut e.sync).expect("job");
    assert_eq!(e.sync.resources().count(), 1, "source not removed");
    assert_eq!(cached(&e).href, cur.href);
}

#[tokio::test]
async fn duplicate_of_a_source_without_etag_is_still_optimistic() {
    let mut e = env().await;
    let mut cur = cached(&e);
    cur.etag = None;
    let (_, send) = e
        .writes
        .begin(
            duplicate_op(&e),
            Some(&cur),
            Origin::Quick,
            None,
            Ho_Chi_Minh,
        )
        .expect("prepared");
    assert!(matches!(send, Send::Prepared(_)));
}
