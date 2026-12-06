//! Integration tests against a local Radicale (OPS-1). All `#[ignore]`d.
//!
//! ```sh
//! eval "$(scripts/radicale-test.sh start)"      # sets DAYFLOW_TEST_RADICALE_URL
//! cargo test -p dayflow-caldav --test radicale -- --ignored --nocapture
//! scripts/radicale-test.sh stop
//! ```

use chrono::{TimeZone, Utc};
use dayflow_caldav::{CalDavClient, Credentials, Error, TimeRange};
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
async fn discover_lists_event_calendars_only() {
    let d = client().discover().await.unwrap();
    let names: Vec<_> = d
        .calendars
        .iter()
        .map(|c| c.display_name.as_str())
        .collect();
    assert_eq!(
        names,
        ["Personal", "Work"],
        "the VTODO-only calendar is hidden"
    );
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
