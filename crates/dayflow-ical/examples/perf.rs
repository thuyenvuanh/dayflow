//! OPS-6 perf probe: a synthetic calendar through parse -> expand -> layout ->
//! due alarms, timed in a release build. Not a test: numbers depend on the PC.
//!
//! ```sh
//! cargo run --release -p dayflow-ical --example perf -- [single] [recurring] [since-year]
//! cargo run --release -p dayflow-ical --example perf -- 2000 40 2016
//! ```
//!
//! `single` plain events spread over two years, `recurring` series (half daily,
//! half Mon/Wed/Fri) starting in `since-year`. The week shown is 2026-12-14.

use std::time::{Duration, Instant};

use chrono::{NaiveDate, NaiveDateTime, TimeDelta, TimeZone, Utc};
use chrono_tz::Tz;
use dayflow_core::layout::{LayoutItem, layout, travel_conflicts};
use dayflow_core::notify::due_alarms;
use dayflow_core::recur::expand;
use url::Url;

const RUNS: u32 = 20;
const WALL: &str = "%Y%m%dT%H%M%S";

fn ics(uid: &str, start: NaiveDateTime, end: NaiveDateTime, rrule: Option<&str>) -> String {
    let rrule = rrule.map(|r| format!("RRULE:{r}\r\n")).unwrap_or_default();
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Dayflow//perf//EN\r\nBEGIN:VEVENT\r\n\
         UID:{uid}\r\nDTSTAMP:20260101T000000Z\r\nSUMMARY:Event {uid} with a fairly long title\r\n\
         LOCATION:Somewhere 1\\, City\r\nDESCRIPTION:Notes notes notes notes notes notes\r\n\
         DTSTART;TZID=Asia/Ho_Chi_Minh:{}\r\nDTEND;TZID=Asia/Ho_Chi_Minh:{}\r\n{rrule}\
         X-APPLE-TRAVEL-DURATION;VALUE=DURATION:PT15M\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\n\
         TRIGGER:-PT15M\r\nDESCRIPTION:Reminder\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
        start.format(WALL),
        end.format(WALL),
    )
}

fn arg<T: std::str::FromStr>(n: usize, default: T) -> T {
    std::env::args()
        .nth(n)
        .and_then(|s| s.parse().ok())
        .unwrap_or(default)
}

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).expect("valid date")
}

fn main() {
    let singles: usize = arg(1, 2000);
    let series: usize = arg(2, 40);
    let since: i32 = arg(3, 2016);
    let tz: Tz = chrono_tz::Asia::Ho_Chi_Minh;

    let mut raws = Vec::new();
    for i in 0..singles {
        let day = date(2025, 6, 1) + TimeDelta::days((i % 730) as i64);
        let start = day
            .and_hms_opt(7 + (i * 7 % 12) as u32, 0, 0)
            .expect("valid time");
        raws.push(ics(
            &format!("s{i}"),
            start,
            start + TimeDelta::minutes(45),
            None,
        ));
    }
    for j in 0..series {
        let rule = if j % 2 == 0 {
            "FREQ=DAILY"
        } else {
            "FREQ=WEEKLY;BYDAY=MO,WE,FR"
        };
        let start = date(since, 1 + (j % 12) as u32, 1)
            .and_hms_opt(6 + (j % 14) as u32, 0, 0)
            .expect("valid time");
        raws.push(ics(
            &format!("r{j}"),
            start,
            start + TimeDelta::minutes(30),
            Some(rule),
        ));
    }
    let bytes: usize = raws.iter().map(String::len).sum();

    let calendar = Url::parse("https://example.invalid/cal/").expect("valid url");
    let t = Instant::now();
    let resources: Vec<_> = raws
        .iter()
        .enumerate()
        .filter_map(|(i, raw)| {
            let href = calendar.join(&format!("{i}.ics")).expect("valid url");
            dayflow_ical::parse_resource(raw, calendar.clone(), href, None)
                .ok()
                .flatten()
        })
        .collect();
    let parse = t.elapsed();

    let week: Vec<NaiveDate> = (0..7)
        .map(|k| date(2026, 12, 14) + TimeDelta::days(k))
        .collect();
    let utc = |d: NaiveDate| {
        tz.from_local_datetime(&d.and_time(chrono::NaiveTime::MIN))
            .single()
            .expect("no DST in this zone")
            .with_timezone(&Utc)
    };
    let range = (utc(week[0]), utc(week[6] + TimeDelta::days(1)));

    let mut occurrences = 0;
    let mut layout_time = Duration::ZERO;
    let t = Instant::now();
    for _ in 0..RUNS {
        let mut items = Vec::new();
        for res in &resources {
            for occ in expand(res, range, &tz).occurrences {
                let local = |t: &dayflow_core::EventTime| {
                    t.to_utc(&tz).map(|u| u.with_timezone(&tz).naive_local())
                };
                let (Some(start), Some(end)) = (local(&occ.start), local(&occ.end)) else {
                    continue;
                };
                items.push(LayoutItem {
                    key: items.len(),
                    start,
                    end,
                    all_day: false,
                    travel: Some(TimeDelta::minutes(15)),
                });
            }
        }
        occurrences = items.len();
        let tl = Instant::now();
        let _ = layout(&items, &week);
        let _ = travel_conflicts(&items);
        layout_time += tl.elapsed();
    }
    let rebuild = t.elapsed() / RUNS;

    let now = range.0 + TimeDelta::hours(30);
    let t = Instant::now();
    for _ in 0..RUNS {
        let _ = due_alarms(resources.iter(), now, now + TimeDelta::seconds(15), &tz);
    }
    let alarms = t.elapsed() / RUNS;

    println!(
        "resources={} raw={}KB parse_all={parse:?} rebuild={rebuild:?} (layout {:?}) \
         occurrences_in_week={occurrences} due_alarms_tick={alarms:?}",
        resources.len(),
        bytes / 1024,
        layout_time / RUNS,
    );
}
