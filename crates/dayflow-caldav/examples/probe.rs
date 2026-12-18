//! Dev tool: runs discovery and a refresh round against a real server.
//!
//! ```sh
//! DAYFLOW_PASSWORD=... cargo run -p dayflow-caldav --example probe -- <url> <username> [--watch <seconds>]
//! ```
//!
//! Prints calendars (name, colour, ctag), event counts, skipped resources and
//! the final `SyncStatus`. Never prints event content. The password is read
//! from the environment only (not from arguments, to keep it out of shell
//! history) and is never stored anywhere.

use std::time::Duration;

use chrono::{Datelike, Days, TimeZone, Utc};
use dayflow_caldav::{CalDavClient, Credentials, SyncAction, SyncState, SyncStatus, TimeRange};
use dayflow_core::redact_url;
use url::Url;

fn current_week() -> TimeRange {
    let today = Utc::now().date_naive();
    let monday = today - Days::new(u64::from(today.weekday().num_days_from_monday()));
    let start = Utc.from_utc_datetime(&monday.and_hms_opt(0, 0, 0).expect("midnight is valid"));
    TimeRange::new(start, start + Days::new(7))
}

struct Probe {
    client: CalDavClient,
    state: SyncState,
}

impl Probe {
    /// Executes actions until the state machine has nothing left to ask for.
    async fn run(&mut self, first: Vec<SyncAction>) {
        let mut queue = first;
        while !queue.is_empty() {
            let batch = std::mem::take(&mut queue);
            for action in batch {
                let now = Utc::now();
                match action {
                    SyncAction::Discover { generation } => match self.client.discover().await {
                        Ok(d) => {
                            println!("principal:     {}", redact_url(&d.principal));
                            println!("calendar home: {}", redact_url(&d.calendar_home));
                            let listed = d.calendars.clone();
                            queue.extend(self.state.on_discovered(d, generation, now));
                            self.report_skips(&listed, &queue);
                        }
                        Err(e) => self.state.on_error(None, generation, &e, now),
                    },
                    SyncAction::ListCalendars { generation, home } => {
                        match self.client.list_calendars(&home).await {
                            Ok(listed) => {
                                let acts = self.state.on_calendars(listed.clone(), generation, now);
                                self.report_skips(&listed, &acts);
                                queue.extend(acts);
                            }
                            Err(e) => self.state.on_error(None, generation, &e, now),
                        }
                    }
                    SyncAction::Fetch {
                        calendar,
                        range,
                        generation,
                        components,
                    } => match self
                        .client
                        .fetch_calendar(&calendar, range, components)
                        .await
                    {
                        Ok(result) => {
                            for s in &result.skipped {
                                println!("  skipped {}: {}", s.href.path(), s.reason);
                            }
                            self.state.on_events(
                                &calendar,
                                range,
                                generation,
                                result.resources,
                                now,
                            );
                            if !result.todos.is_empty() {
                                println!("  {} task(s)", result.todos.len());
                            }
                            self.state.on_todos(&calendar, generation, result.todos);
                        }
                        Err(e) => self.state.on_error(Some(&calendar), generation, &e, now),
                    },
                }
            }
        }
    }

    fn report_skips(&self, listed: &[dayflow_core::Calendar], actions: &[SyncAction]) {
        for c in listed {
            let reloaded = actions
                .iter()
                .any(|a| matches!(a, SyncAction::Fetch { calendar, .. } if *calendar == c.url));
            if !reloaded {
                println!("  {}: ctag unchanged, skipped", c.display_name);
            }
        }
    }

    fn print_summary(&self) {
        for c in &self.state.calendars {
            println!(
                "calendar {:<20} color={:<8} ctag={:<24} events={} tasks={}",
                c.display_name,
                c.color.as_deref().unwrap_or("-"),
                c.ctag.as_deref().unwrap_or("-"),
                self.state.resource_count(&c.url),
                self.state.todo_count(&c.url),
            );
        }
        println!("status: {:?}", self.state.status);
    }
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(url), Some(user)) = (args.first(), args.get(1)) else {
        eprintln!(
            "usage: probe <url> <username> [--watch <seconds>]  (password in DAYFLOW_PASSWORD)"
        );
        std::process::exit(2);
    };
    let watch = args
        .iter()
        .position(|a| a == "--watch")
        .and_then(|i| args.get(i + 1))
        .and_then(|s| s.parse::<u64>().ok());
    let Ok(password) = std::env::var("DAYFLOW_PASSWORD") else {
        eprintln!("set DAYFLOW_PASSWORD");
        std::process::exit(2);
    };
    let url = match Url::parse(url) {
        Ok(u) => u,
        Err(e) => {
            eprintln!("bad URL: {e}");
            std::process::exit(2);
        }
    };
    let client = match CalDavClient::new(
        url,
        Credentials {
            username: user.clone(),
            password,
        },
    ) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };

    let mut probe = Probe {
        client,
        state: SyncState::new(current_week()),
    };
    let first = probe.state.start();
    probe.run(first).await;
    probe.print_summary();

    let Some(secs) = watch else {
        return;
    };
    loop {
        tokio::time::sleep(Duration::from_secs(secs)).await;
        println!("--- refresh at {}", Utc::now().format("%H:%M:%S"));
        let acts = probe.state.refresh(false);
        if acts.is_empty() {
            if matches!(probe.state.status, SyncStatus::AuthFailed) {
                println!("auth failed: automatic refresh stopped (fix the password and restart)");
                return;
            }
            continue;
        }
        probe.run(acts).await;
        probe.print_summary();
    }
}
