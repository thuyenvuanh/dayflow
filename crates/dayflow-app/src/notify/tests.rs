use std::sync::Mutex;

use chrono::TimeZone;
use chrono_tz::Asia::Ho_Chi_Minh;
use dayflow_core::notify::due_alarms;
use url::Url;

use super::*;

#[derive(Default)]
struct RecordingNotifier {
    shown: Mutex<Vec<Toast>>,
    fail: bool,
}

impl Notifier for RecordingNotifier {
    fn show(&self, toast: &Toast, _: Box<dyn Fn() + Send + 'static>) -> Result<(), String> {
        self.shown.lock().expect("lock").push(toast.clone());
        if self.fail {
            Err("refused".into())
        } else {
            Ok(())
        }
    }
}

fn no_click(_: &DueAlarm) -> Box<dyn Fn() + Send + 'static> {
    Box::new(|| {})
}

fn at(h: u32, m: u32, s: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 14, h, m, s)
        .single()
        .expect("utc")
}

/// 14:30-15:30 UTC (21:30 in Ho Chi Minh), alarm 15 minutes before.
fn meeting(extra: &str) -> EventResource {
    let ics = format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//t//EN\r\nBEGIN:VEVENT\r\nUID:m1\r\n\
         DTSTAMP:20261201T000000Z\r\nDTSTART:20261214T143000Z\r\nDTEND:20261214T153000Z\r\n\
         SUMMARY:Họp nhóm\r\nLOCATION:Phòng 3\r\n{extra}\
         BEGIN:VALARM\r\nACTION:DISPLAY\r\nDESCRIPTION:x\r\nTRIGGER:-PT15M\r\nEND:VALARM\r\n\
         END:VEVENT\r\nEND:VCALENDAR\r\n"
    );
    let cal = Url::parse("https://example.invalid/c/").expect("url");
    dayflow_ical::parse_resource(&ics, cal.clone(), cal.join("m1.ics").expect("url"), None)
        .expect("parses")
        .expect("event")
}

fn engine(events: Vec<EventResource>) -> NotifyEngine {
    let mut e = NotifyEngine::new(FiredSet::default());
    e.set_upcoming(events, at(14, 0, 0), 1);
    e
}

fn cfg() -> NotifyConfig {
    NotifyConfig::default()
}

fn run(e: &mut NotifyEngine, n: &RecordingNotifier, now: DateTime<Utc>) -> usize {
    e.tick(now, &cfg(), &Ho_Chi_Minh, n, &no_click).len()
}

#[test]
fn toast_text() {
    let due = |ev: &EventResource, now| {
        let d = due_alarms([ev], at(14, 0, 0), at(14, 16, 0), &Ho_Chi_Minh);
        toast_for(&d[0], now, &Ho_Chi_Minh)
    };
    let t = due(&meeting(""), at(14, 15, 0));
    assert_eq!(t.title, "Họp nhóm");
    assert_eq!(t.line1, "21:30 – 22:30 · Phòng 3");
    assert_eq!(t.line2, "Sau 15 phút nữa");
    // Late by a few minutes (catch-up).
    assert_eq!(
        due(&meeting(""), at(14, 31, 0)).line2,
        "Đã bắt đầu 1 phút trước"
    );
    assert_eq!(due(&meeting(""), at(14, 30, 10)).line2, "Bây giờ");
    // Travel time adds the leave time (45 min before 21:30 = 20:45).
    let t = due(
        &meeting("X-APPLE-TRAVEL-DURATION;VALUE=DURATION:PT45M\r\n"),
        at(14, 15, 0),
    );
    assert_eq!(t.line2, "Cần đi lúc 20:45 · Sau 15 phút nữa");
}

#[test]
fn toast_time_is_short_and_rounded() {
    use super::round_until;
    use chrono::TimeDelta as D;
    assert_eq!(round_until(D::minutes(13)), D::minutes(13));
    assert_eq!(round_until(D::minutes(24 * 60 - 1)), D::days(1));
    assert_eq!(round_until(D::minutes(62)), D::minutes(60));
    assert_eq!(round_until(D::minutes(63)), D::minutes(65));
}

#[test]
fn empty_title_and_no_location() {
    let ev = meeting("");
    let mut d = due_alarms([&ev], at(14, 0, 0), at(14, 16, 0), &Ho_Chi_Minh).remove(0);
    d.summary = "  ".into();
    d.location = None;
    let t = toast_for(&d, at(14, 15, 0), &Ho_Chi_Minh);
    assert_eq!(t.title, "(Không có tiêu đề)");
    assert_eq!(t.line1, "21:30 – 22:30");
}

#[test]
fn fires_once_then_never_again() {
    let n = RecordingNotifier::default();
    let mut e = engine(vec![meeting("")]);
    assert_eq!(run(&mut e, &n, at(14, 14, 50)), 0);
    assert_eq!(run(&mut e, &n, at(14, 15, 5)), 1);
    assert_eq!(run(&mut e, &n, at(14, 15, 20)), 0);
    // The same window replayed (catch-up overlap) does not repeat it.
    e.last_tick = None;
    assert_eq!(run(&mut e, &n, at(14, 15, 35)), 0);
    assert_eq!(n.shown.lock().expect("lock").len(), 1);
}

#[test]
fn nothing_before_the_first_fetch_or_when_disabled() {
    let n = RecordingNotifier::default();
    let mut e = NotifyEngine::new(FiredSet::default());
    e.upcoming = vec![meeting("")];
    assert_eq!(run(&mut e, &n, at(14, 15, 5)), 0, "not loaded");
    e.loaded = true;
    let off = NotifyConfig {
        enabled: false,
        ..cfg()
    };
    assert!(
        e.tick(at(14, 15, 20), &off, &Ho_Chi_Minh, &n, &no_click)
            .is_empty()
    );
    // Switching it on later does not replay what passed while it was off...
    assert_eq!(run(&mut e, &n, at(14, 15, 35)), 0);
}

#[test]
fn catch_up_at_start_and_after_sleep() {
    let n = RecordingNotifier::default();
    // App starts at 14:25: the 14:15 alarm is 10 minutes old, inside 15.
    let mut e = engine(vec![meeting("")]);
    assert_eq!(run(&mut e, &n, at(14, 25, 0)), 1);
    // Starts at 14:40 (25 minutes late): too old, not shown.
    let mut e = engine(vec![meeting("")]);
    assert_eq!(run(&mut e, &n, at(14, 40, 0)), 0);
    // Asleep from 14:00 to 14:20: ticks resume, the alarm is replayed once.
    let mut e = engine(vec![meeting("")]);
    assert_eq!(run(&mut e, &n, at(13, 59, 50)), 0);
    assert_eq!(run(&mut e, &n, at(14, 20, 0)), 1);
    // catch_up_minutes = 0: nothing from the past.
    let mut e = engine(vec![meeting("")]);
    let zero = NotifyConfig {
        catch_up_minutes: 0,
        ..cfg()
    };
    assert!(
        e.tick(at(14, 25, 0), &zero, &Ho_Chi_Minh, &n, &no_click)
            .is_empty()
    );
}

#[test]
fn refused_toast_is_not_retried() {
    let n = RecordingNotifier {
        fail: true,
        ..Default::default()
    };
    let mut e = engine(vec![meeting("")]);
    assert_eq!(run(&mut e, &n, at(14, 15, 5)), 1);
    assert_eq!(run(&mut e, &n, at(14, 15, 20)), 0);
    assert_eq!(n.shown.lock().expect("lock").len(), 1);
}

#[test]
fn fired_set_round_trip_and_prune() {
    let dir = std::env::temp_dir().join(format!("dayflow-notify-{}", std::process::id()));
    let path = dir.join("notify-state.tsv");
    let key = |uid: &str, i| AlarmKey {
        uid: uid.into(),
        occurrence_start: "20261214T143000Z".into(),
        alarm_index: i,
    };
    let mut s = FiredSet::load(Some(path.clone()));
    s.insert(key("a", 0), at(14, 15, 0));
    s.insert(key("a\tb", 1), at(14, 15, 0));
    s.insert(key("old", 0), at(14, 15, 0) - TimeDelta::days(3));
    s.save(at(14, 16, 0));
    let back = FiredSet::load(Some(path));
    assert!(back.contains(&key("a", 0)));
    assert!(back.contains(&key("a b", 1)), "tab in uid is replaced");
    assert!(!back.contains(&key("old", 0)), "older than two days");
    assert_eq!(back.len(), 2);
    let _ = std::fs::remove_dir_all(dir);
    assert_eq!(FiredSet::load(None).len(), 0);
}

#[test]
fn fetch_schedule() {
    let url = |s: &str| Url::parse(&format!("https://x.invalid/{s}/")).unwrap();
    let tags = |a: &str| {
        vec![
            (url("work"), Some(a.to_string())),
            (url("home"), Some("h".into())),
        ]
    };
    let mut e = NotifyEngine::default();
    assert!(e.wants_fetch(at(14, 0, 0), 1, &tags("1")));
    e.start_fetch(tags("1"));
    assert!(!e.wants_fetch(at(14, 0, 0), 1, &tags("1")));
    e.set_upcoming(vec![], at(14, 0, 0), 1);
    // PERF-4: same ctags, no refetch until 30 minutes.
    assert!(!e.wants_fetch(at(14, 5, 0), 1, &tags("1")));
    assert!(!e.wants_fetch(at(14, 29, 0), 1, &tags("1")));
    assert!(e.wants_fetch(at(14, 30, 0), 1, &tags("1")));
    // A ctag changed: at the 5-minute pace.
    assert!(!e.wants_fetch(at(14, 3, 0), 1, &tags("2")));
    assert!(e.wants_fetch(at(14, 5, 0), 1, &tags("2")));
    // A calendar without ctag: every 5 minutes.
    let none = vec![(url("work"), None)];
    assert!(e.wants_fetch(at(14, 5, 0), 1, &none));
    // A write bumped the sync generation: refetch, but not within 20 s.
    assert!(!e.wants_fetch(at(14, 0, 10), 2, &tags("1")));
    assert!(e.wants_fetch(at(14, 0, 25), 2, &tags("1")));
    // A failed fetch is retried in about a minute even with the same ctags.
    e.start_fetch(tags("1"));
    e.fetch_failed(at(15, 0, 0));
    assert!(!e.wants_fetch(at(15, 0, 30), 1, &tags("1")));
    assert!(e.wants_fetch(at(15, 1, 0), 1, &tags("1")));
}

#[test]
fn schedule_matches_due_alarms_and_gives_the_next_fire() {
    let events = vec![meeting(""), meeting("RRULE:FREQ=DAILY\r\n")];
    let mut e = engine(events.clone());
    // Windows of one minute through the afternoon and the next day.
    let mut after = at(13, 0, 0);
    while after < at(14, 0, 0) + TimeDelta::days(2) {
        let upto = after + TimeDelta::seconds(61);
        let direct = due_alarms(&events, after, upto, &Ho_Chi_Minh);
        assert_eq!(e.due(after, upto, &Ho_Chi_Minh), direct, "{after}");
        after = upto;
    }
    let mut e = engine(events);
    let next = e.next_fire(at(14, 0, 0), &Ho_Chi_Minh);
    assert_eq!(next, Some(at(14, 15, 0)));
}
