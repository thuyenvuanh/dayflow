//! Dev tool: edit, delete, create or move one event on a real server through
//! the same save flow the app will use (patch -> `If-Match` -> read back).
//!
//! ```sh
//! export DAYFLOW_PASSWORD=...
//! # edit an existing event (href = URL or path of the .ics)
//! cargo run -p dayflow-caldav --example edit -- <url> <user> <href> \
//!     [--summary TEXT] [--move 2026-12-10T09:00] [--travel 30m|none] \
//!     [--occurrence 2026-12-09T09:00] [--delete-occurrence 2026-12-09T09:00] \
//!     [--delete] [--tz Asia/Ho_Chi_Minh] [--dry-run]
//! # create
//! cargo run -p dayflow-caldav --example edit -- <url> <user> --create <calendar-url> \
//!     --summary TEXT --at 2026-12-10T09:00 [--minutes 60] [--tz ...] [--dry-run]
//! ```
//!
//! Times are wall-clock in `--tz` (or `$DAYFLOW_TZ`, default UTC). `--occurrence`
//! and the `--delete-occurrence` value are the occurrence's original start.
//! `--dry-run` prints the changed lines (old `-`, new `+`) and sends nothing.
//!
//! **Try it on a scratch calendar first**, never on the real one until the
//! checklist in `PRPs/safe-write.md` passes. The password comes from the
//! environment only.

use std::collections::BTreeSet;

use chrono::{NaiveDate, NaiveDateTime, TimeDelta, Utc};
use chrono_tz::Tz;
use dayflow_caldav::{CalDavClient, Credentials, NewEvent, SaveCtx, SaveError, SaveOp, prepare};
use dayflow_core::change::{EventChange, Target, Timing};
use dayflow_core::{EventResource, EventTime, redact_url};
use url::Url;

fn die(msg: &str) -> ! {
    eprintln!("{msg}");
    std::process::exit(2);
}

fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
}

fn has(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}

/// `2026-12-10T09:00` (or `...T09:00:00`).
fn parse_local(s: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M")
        .or_else(|_| NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S"))
        .unwrap_or_else(|_| die(&format!("bad time {s:?}, use 2026-12-10T09:00")))
}

fn to_utc(local: NaiveDateTime, tz: Tz) -> chrono::DateTime<Utc> {
    EventTime::Floating(local)
        .to_utc(&tz)
        .unwrap_or_else(|| die("time does not exist in that zone"))
}

fn parse_travel(s: &str) -> Option<TimeDelta> {
    if s == "none" {
        return None;
    }
    let (num, unit) = s.split_at(s.len().saturating_sub(1));
    let n: i64 = num
        .parse()
        .unwrap_or_else(|_| die("--travel takes 30m, 1h or none"));
    Some(match unit {
        "m" => TimeDelta::minutes(n),
        "h" => TimeDelta::hours(n),
        _ => die("--travel takes 30m, 1h or none"),
    })
}

/// The `RECURRENCE-ID` spelled like the master's `DTSTART`.
fn rid_like(master_start: &EventTime, s: &str) -> EventTime {
    match master_start {
        EventTime::Date(_) => EventTime::Date(
            NaiveDate::parse_from_str(&s[..s.len().min(10)], "%Y-%m-%d")
                .unwrap_or_else(|_| die("bad date, use 2026-12-09")),
        ),
        EventTime::Floating(_) => EventTime::Floating(parse_local(s)),
        EventTime::Utc(_) => EventTime::Utc(parse_local(s).and_utc()),
        EventTime::Zoned { tzid, tz, .. } => EventTime::Zoned {
            local: parse_local(s),
            tzid: tzid.clone(),
            tz: *tz,
        },
    }
}

fn unfold(raw: &str) -> BTreeSet<String> {
    let mut out: Vec<String> = Vec::new();
    for l in raw.split('\n') {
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

fn print_diff(before: &str, after: &str) {
    let (b, a) = (unfold(before), unfold(after));
    for l in b.difference(&a) {
        println!("- {l}");
    }
    for l in a.difference(&b) {
        println!("+ {l}");
    }
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(url), Some(user)) = (args.first(), args.get(1)) else {
        die(
            "usage: edit <url> <user> <href> [options] | edit <url> <user> --create <calendar-url> ...",
        );
    };
    let Ok(password) = std::env::var("DAYFLOW_PASSWORD") else {
        die("set DAYFLOW_PASSWORD");
    };
    let base = Url::parse(url).unwrap_or_else(|e| die(&format!("bad URL: {e}")));
    let tz: Tz = flag(&args, "--tz")
        .map(str::to_owned)
        .or_else(|| std::env::var("DAYFLOW_TZ").ok())
        .map_or(chrono_tz::UTC, |n| {
            n.parse()
                .unwrap_or_else(|_| die(&format!("unknown zone {n:?}")))
        });
    let dry = has(&args, "--dry-run");
    let ctx = SaveCtx {
        now: Utc::now(),
        local_tz: tz,
    };
    println!("zone: {}", tz.name());

    let client = CalDavClient::new(
        base.clone(),
        Credentials {
            username: user.clone(),
            password,
        },
    )
    .unwrap_or_else(|e| die(&format!("error: {e}")));

    if let Some(cal) = flag(&args, "--create") {
        create(&client, &base, cal, &args, tz, &ctx, dry).await;
    } else {
        let Some(href) = args.get(2).filter(|a| !a.starts_with("--")) else {
            die("missing <href>");
        };
        modify(&client, &base, href, &args, tz, &ctx, dry).await;
    }
}

async fn create(
    client: &CalDavClient,
    base: &Url,
    cal: &str,
    args: &[String],
    tz: Tz,
    ctx: &SaveCtx,
    dry: bool,
) {
    let calendar = base
        .join(cal)
        .unwrap_or_else(|e| die(&format!("bad calendar URL: {e}")));
    let Some(summary) = flag(args, "--summary") else {
        die("--create needs --summary");
    };
    let Some(at) = flag(args, "--at") else {
        die("--create needs --at 2026-12-10T09:00");
    };
    let minutes: i64 =
        flag(args, "--minutes").map_or(60, |m| m.parse().unwrap_or_else(|_| die("bad --minutes")));
    let start = to_utc(parse_local(at), tz);
    let event = NewEvent {
        summary: summary.to_owned(),
        location: None,
        description: None,
        timing: Timing::Timed {
            start,
            end: start + TimeDelta::minutes(minutes),
        },
        travel: None,
        reminder: None,
    };
    run(
        client,
        None,
        SaveOp::Create {
            calendar: calendar.clone(),
            event,
        },
        ctx,
        dry,
    )
    .await;
}

async fn modify(
    client: &CalDavClient,
    base: &Url,
    href: &str,
    args: &[String],
    tz: Tz,
    ctx: &SaveCtx,
    dry: bool,
) {
    let href = base
        .join(href)
        .unwrap_or_else(|e| die(&format!("bad href: {e}")));
    let fetched = client
        .get(&href)
        .await
        .unwrap_or_else(|e| die(&format!("GET failed: {e}")));
    let mut calendar = href.clone();
    if let Ok(mut s) = calendar.path_segments_mut() {
        s.pop();
        s.push("");
    }
    let current = dayflow_ical::parse_resource(&fetched.body, calendar, href.clone(), fetched.etag)
        .unwrap_or_else(|e| die(&format!("cannot parse the event: {e}")))
        .unwrap_or_else(|| die("no VEVENT in that resource"));
    println!(
        "event {} ({} override(s), etag {})",
        redact_url(&href),
        current.overrides.len(),
        current.etag.as_deref().unwrap_or("-")
    );

    let master_start = current.master.as_ref().map(|m| m.start.clone());
    let op = if has(args, "--delete") {
        SaveOp::Delete
    } else if let Some(rid) = flag(args, "--delete-occurrence") {
        let ms = master_start.unwrap_or_else(|| die("the resource has no master"));
        SaveOp::DeleteOccurrence(rid_like(&ms, rid))
    } else {
        let target = match (flag(args, "--occurrence"), &master_start) {
            (Some(rid), Some(ms)) => Target::Occurrence(rid_like(ms, rid)),
            (Some(_), None) => die("the resource has no master"),
            (None, _) => Target::Master,
        };
        let mut change = EventChange {
            summary: flag(args, "--summary").map(str::to_owned),
            ..Default::default()
        };
        if let Some(t) = flag(args, "--travel") {
            change.travel = Some(parse_travel(t));
        }
        if let Some(at) = flag(args, "--move") {
            // Keep the duration of the occurrence being moved.
            let data = match &target {
                Target::Master => current.master.as_ref(),
                Target::Occurrence(rid) => current
                    .overrides
                    .iter()
                    .find(|o| o.recurrence_id.as_ref() == Some(rid))
                    .or(current.master.as_ref()),
            }
            .unwrap_or_else(|| die("nothing to move"));
            let len = match (data.start.to_utc(&tz), data.end.to_utc(&tz)) {
                (Some(s), Some(e)) => e - s,
                _ => TimeDelta::hours(1),
            };
            let start = to_utc(parse_local(at), tz);
            change.timing = Some(Timing::Timed {
                start,
                end: start + len,
            });
        }
        if change.is_empty() {
            die(
                "nothing to change: give --summary, --move, --travel, --delete or --delete-occurrence",
            );
        }
        SaveOp::Edit { target, change }
    };
    run(client, Some(&current), op, ctx, dry).await;
}

async fn run(
    client: &CalDavClient,
    current: Option<&EventResource>,
    op: SaveOp,
    ctx: &SaveCtx,
    dry: bool,
) {
    let prepared = match prepare(current, &op, ctx) {
        Ok(p) => p,
        Err(e) => die(&format!("cannot prepare: {e}")),
    };
    match (&prepared.after, current) {
        (Some(after), Some(cur)) => print_diff(&cur.raw, &after.raw),
        (Some(after), None) => print_diff("", &after.raw),
        (None, _) => println!("(the resource will be deleted)"),
    }
    if dry {
        println!("dry run: nothing sent");
        return;
    }
    match client.save(&prepared).await {
        Ok(saved) => {
            println!("saved");
            match saved.fresh {
                Some(f) => println!("server copy: etag {}", f.etag.as_deref().unwrap_or("-")),
                None if saved.needs_reload => println!("saved, but reading it back failed"),
                None => {}
            }
        }
        Err(SaveError::Conflict { fresh }) => {
            println!("CONFLICT: the event changed on the server; nothing was written");
            if let Some(f) = fresh {
                println!("server copy etag {}", f.etag.as_deref().unwrap_or("-"));
                print_diff(current.map_or("", |c| c.raw.as_str()), &f.raw);
            } else {
                println!("it no longer exists on the server");
            }
            std::process::exit(3);
        }
        Err(e) => {
            eprintln!("failed: {e}");
            std::process::exit(1);
        }
    }
}
