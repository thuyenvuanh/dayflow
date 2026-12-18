//! DAV-3: refresh logic as a pure state machine.
//!
//! [`SyncState`] never touches the network. The caller feeds it results
//! (`on_discovered`, `on_calendars`, `on_events`, `on_error`) and view changes
//! and executes the [`SyncAction`]s it returns: the `probe` example today, the
//! iced app later.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Duration;

use chrono::{DateTime, Utc};
use dayflow_core::{Calendar, Components, EventResource, TodoResource};
use url::Url;

use crate::{Discovery, Error, ErrorKind, TimeRange};

/// Periodic refresh interval (owner decision; not configurable yet).
pub const REFRESH_INTERVAL: Duration = Duration::from_secs(5 * 60);
/// The visible range is widened by this many days when fetching, because the
/// server compares floating and all-day events in its own time zone.
pub const RANGE_MARGIN_DAYS: i64 = 1;
/// OPS-6 / PERF-5: a fetch loads this many days on each side of the view, so
/// stepping to the next or previous week is served from the cache. Only
/// `RANGE_MARGIN_DAYS` must be covered for the view to count as loaded, so a
/// neighbouring week needs 7 + 1 days.
pub const PREFETCH_DAYS: i64 = 7 + RANGE_MARGIN_DAYS;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncStatus {
    /// No server or no password (set by the caller).
    NotConfigured,
    Connecting,
    Loading,
    Synced {
        at: DateTime<Utc>,
    },
    Offline {
        last_sync: Option<DateTime<Utc>>,
        error: String,
    },
    /// Automatic refresh is stopped until the user retries or changes credentials.
    AuthFailed,
    ConfigError(String),
    ServerError(String),
}

/// Work the caller must do next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncAction {
    /// `CalDavClient::discover`, then call `on_discovered` (or `on_error` with
    /// `calendar: None`). Echo `generation` back.
    Discover { generation: u64 },
    /// `CalDavClient::list_calendars(&home)`, then call `on_calendars` (or
    /// `on_error` with `calendar: None`). Echo `generation` back.
    ListCalendars { generation: u64, home: Url },
    /// `CalDavClient::fetch_events(calendar, range)`, then call `on_events`.
    /// Echo `generation` back.
    Fetch {
        calendar: Url,
        range: TimeRange,
        generation: u64,
        /// What the collection holds (TODO-1): `CalDavClient::fetch_calendar`
        /// asks for events and/or tasks accordingly.
        components: Components,
    },
}

#[derive(Debug, Default)]
struct CalendarCache {
    ctag: Option<String>,
    /// Ranges loaded under `ctag`.
    covered: Vec<TimeRange>,
    /// Keyed by href.
    resources: BTreeMap<Url, EventResource>,
    /// TODO-1: the tasks, keyed by href.
    todos: BTreeMap<Url, TodoResource>,
    todo_guards: HashMap<Url, TodoGuard>,
    /// The server's ctag changed: contents are replaced by the next successful
    /// fetch. Until then the old data stays visible (offline-friendly).
    stale: bool,
    /// Local writes that a fetch of the same generation must not undo.
    guards: HashMap<Url, Guard>,
}

/// Remembers a confirmed local write until a fetch that started after it.
#[derive(Debug)]
struct Guard {
    /// `SyncState::generation` when the write was recorded. A fetch carries the
    /// current generation (older ones are dropped), so equal generations mean
    /// the fetch may have started before the write finished.
    generation: u64,
    /// The version to keep; `None` is a tombstone (the event was deleted).
    upsert: Option<EventResource>,
}

/// Same as [`Guard`], for a task.
#[derive(Debug)]
struct TodoGuard {
    generation: u64,
    upsert: Option<TodoResource>,
}

impl CalendarCache {
    fn needs(&self, range: &TimeRange) -> bool {
        self.stale || !self.covered.iter().any(|c| c.contains(range))
    }
}

#[derive(Debug)]
pub struct SyncState {
    pub status: SyncStatus,
    pub calendars: Vec<Calendar>,
    pub last_sync: Option<DateTime<Utc>>,
    home: Option<Url>,
    cache: HashMap<Url, CalendarCache>,
    generation: u64,
    /// Bumped by every `start`/`refresh`; identifies the latest discovery or
    /// calendar-list request so a slow older one cannot overwrite a newer result.
    list_generation: u64,
    /// The range the user is looking at (not widened).
    view: TimeRange,
    pending: HashSet<Url>,
    round_error: Option<(ErrorKind, String)>,
    auth_blocked: bool,
}

fn severity(kind: ErrorKind) -> u8 {
    match kind {
        ErrorKind::Auth => 3,
        ErrorKind::Config => 2,
        ErrorKind::Server | ErrorKind::Conflict | ErrorKind::Rejected => 1,
        ErrorKind::Offline => 0,
    }
}

impl SyncState {
    pub fn new(view: TimeRange) -> Self {
        Self {
            status: SyncStatus::NotConfigured,
            calendars: Vec::new(),
            last_sync: None,
            home: None,
            cache: HashMap::new(),
            generation: 0,
            list_generation: 0,
            view,
            pending: HashSet::new(),
            round_error: None,
            auth_blocked: false,
        }
    }

    /// Calendar home found by discovery, once known.
    pub fn calendar_home(&self) -> Option<&Url> {
        self.home.as_ref()
    }

    /// Generation of the latest fetch round.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Generation of the latest `Discover`/`ListCalendars` request.
    pub fn list_generation(&self) -> u64 {
        self.list_generation
    }

    fn next_list_generation(&mut self) -> u64 {
        self.list_generation += 1;
        self.list_generation
    }

    /// All cached resources of all calendars. Layout code filters by time.
    pub fn resources(&self) -> impl Iterator<Item = &EventResource> {
        self.cache.values().flat_map(|c| c.resources.values())
    }

    /// TODO-1: all cached tasks of all calendars. The view filters by time.
    pub fn todos(&self) -> impl Iterator<Item = &TodoResource> {
        self.cache.values().flat_map(|c| c.todos.values())
    }

    /// The tasks of a `Fetch` (call right after [`Self::on_events`] with the
    /// same generation). A local write of this generation wins over the
    /// server's older copy.
    pub fn on_todos(&mut self, calendar: &Url, generation: u64, todos: Vec<TodoResource>) {
        if generation != self.generation {
            return;
        }
        let Some(entry) = self.cache.get_mut(calendar) else {
            return;
        };
        entry.todo_guards.retain(|_, g| g.generation == generation);
        // A task that left the fetched ranges stays cached (like events); one
        // the server no longer lists is removed by the next ctag-driven reload.
        for t in todos {
            if entry.todo_guards.contains_key(&t.href) {
                continue;
            }
            entry.todos.insert(t.href.clone(), t);
        }
        for g in entry.todo_guards.values() {
            if let Some(t) = &g.upsert {
                entry.todos.insert(t.href.clone(), t.clone());
            }
        }
    }

    /// A task write the server confirmed.
    pub fn upsert_todo(&mut self, todo: TodoResource) {
        let generation = self.generation;
        let Some(entry) = self.cache.get_mut(&todo.calendar) else {
            return;
        };
        entry.todo_guards.insert(
            todo.href.clone(),
            TodoGuard {
                generation,
                upsert: Some(todo.clone()),
            },
        );
        entry.todos.insert(todo.href.clone(), todo);
    }

    /// A task delete the server confirmed.
    pub fn remove_todo(&mut self, calendar: &Url, href: &Url) {
        let generation = self.generation;
        let Some(entry) = self.cache.get_mut(calendar) else {
            return;
        };
        entry.todos.remove(href);
        entry.todo_guards.insert(
            href.clone(),
            TodoGuard {
                generation,
                upsert: None,
            },
        );
    }

    /// A write the server confirmed (`PUT` + `GET`): put the fresh version in
    /// the cache. A fetch that started before the write and returns later
    /// (same generation) cannot overwrite it. Ignored for unknown calendars.
    pub fn upsert(&mut self, resource: EventResource) {
        let generation = self.generation;
        let Some(entry) = self.cache.get_mut(&resource.calendar) else {
            return;
        };
        entry.guards.insert(
            resource.href.clone(),
            Guard {
                generation,
                upsert: Some(resource.clone()),
            },
        );
        entry.resources.insert(resource.href.clone(), resource);
    }

    /// A delete the server confirmed. A fetch that started before it (same
    /// generation) cannot bring the event back.
    pub fn remove(&mut self, calendar: &Url, href: &Url) {
        let generation = self.generation;
        let Some(entry) = self.cache.get_mut(calendar) else {
            return;
        };
        entry.resources.remove(href);
        entry.guards.insert(
            href.clone(),
            Guard {
                generation,
                upsert: None,
            },
        );
    }

    pub fn todo_count(&self, calendar: &Url) -> usize {
        self.cache.get(calendar).map_or(0, |c| c.todos.len())
    }

    pub fn resource_count(&self, calendar: &Url) -> usize {
        self.cache.get(calendar).map_or(0, |c| c.resources.len())
    }

    /// Config and password are available: connect.
    pub fn start(&mut self) -> Vec<SyncAction> {
        self.auth_blocked = false;
        self.status = SyncStatus::Connecting;
        let generation = self.next_list_generation();
        vec![SyncAction::Discover { generation }]
    }

    pub fn set_not_configured(&mut self) {
        self.status = SyncStatus::NotConfigured;
    }

    /// The password or server changed: forget the auth block and reconnect.
    pub fn credentials_changed(&mut self) -> Vec<SyncAction> {
        self.start()
    }

    /// The user navigated to another range. Only calendars whose cache does not
    /// already cover the (widened) range are fetched.
    pub fn set_view(&mut self, view: TimeRange) -> Vec<SyncAction> {
        self.view = view;
        if self.auth_blocked {
            return Vec::new();
        }
        let targets: Vec<Url> = self
            .calendars
            .iter()
            .filter(|c| self.needs_fetch(&c.url))
            .map(|c| c.url.clone())
            .collect();
        if targets.is_empty() {
            return Vec::new();
        }
        self.begin_round(targets)
    }

    /// Manual refresh (`manual = true`) or the periodic tick.
    pub fn refresh(&mut self, manual: bool) -> Vec<SyncAction> {
        if self.auth_blocked {
            if !manual {
                return Vec::new();
            }
            self.auth_blocked = false;
        }
        let Some(home) = self.home.clone() else {
            // Discovery never succeeded: start from there.
            self.status = SyncStatus::Connecting;
            let generation = self.next_list_generation();
            return vec![SyncAction::Discover { generation }];
        };
        let generation = self.next_list_generation();
        vec![SyncAction::ListCalendars { generation, home }]
    }

    pub fn on_discovered(
        &mut self,
        discovery: Discovery,
        generation: u64,
        now: DateTime<Utc>,
    ) -> Vec<SyncAction> {
        if generation != self.list_generation {
            return Vec::new();
        }
        self.home = Some(discovery.calendar_home);
        self.on_calendars(discovery.calendars, generation, now)
    }

    /// Result of discovery or of a periodic `list_calendars`. A result from an
    /// older request than the latest one is dropped.
    pub fn on_calendars(
        &mut self,
        listed: Vec<Calendar>,
        generation: u64,
        now: DateTime<Utc>,
    ) -> Vec<SyncAction> {
        if generation != self.list_generation {
            return Vec::new();
        }
        // Calendars that disappeared leave the cache; new ones get an empty cache.
        let keep: HashSet<&Url> = listed.iter().map(|c| &c.url).collect();
        self.cache.retain(|url, _| keep.contains(url));
        let wanted = self.view.widened(RANGE_MARGIN_DAYS);
        let mut targets = Vec::new();
        for cal in &listed {
            let entry = self.cache.entry(cal.url.clone()).or_default();
            // A missing ctag is treated as "always changed".
            if cal.ctag.is_none() || cal.ctag != entry.ctag {
                entry.stale = true;
            }
            if entry.needs(&wanted) {
                targets.push(cal.url.clone());
            }
        }
        self.calendars = listed;
        if targets.is_empty() {
            self.pending.clear();
            self.round_error = None;
            self.last_sync = Some(now);
            self.status = SyncStatus::Synced { at: now };
            return Vec::new();
        }
        self.begin_round(targets)
    }

    /// Result of a `Fetch` action. Results of an older generation are dropped.
    pub fn on_events(
        &mut self,
        calendar: &Url,
        range: TimeRange,
        generation: u64,
        resources: Vec<EventResource>,
        now: DateTime<Utc>,
    ) {
        if generation != self.generation {
            return;
        }
        let ctag = self
            .calendars
            .iter()
            .find(|c| &c.url == calendar)
            .and_then(|c| c.ctag.clone());
        let Some(entry) = self.cache.get_mut(calendar) else {
            return;
        };
        if entry.stale {
            entry.resources.clear();
            entry.todos.clear();
            entry.covered.clear();
            entry.stale = false;
        }
        entry.ctag = ctag;
        entry.covered.push(range);
        // Guards from an older generation are over: a fetch that started after
        // the write sees it on the server, so the server is right again.
        entry.guards.retain(|_, g| g.generation == generation);
        for r in resources {
            if entry.guards.contains_key(&r.href) {
                continue; // a local write of this generation wins (upsert or tombstone)
            }
            entry.resources.insert(r.href.clone(), r);
        }
        // `stale` cleared the cache above: bring back what we wrote.
        for g in entry.guards.values() {
            if let Some(r) = &g.upsert {
                entry.resources.insert(r.href.clone(), r.clone());
            }
        }
        self.pending.remove(calendar);
        self.finish_round_if_done(now);
    }

    /// An action failed. `calendar` is `Some` for a failed `Fetch`; `None` for a
    /// failed `Discover`/`ListCalendars`. `generation` is the one the action carried.
    pub fn on_error(
        &mut self,
        calendar: Option<&Url>,
        generation: u64,
        error: &Error,
        now: DateTime<Utc>,
    ) {
        let kind = error.kind();
        let message = error.to_string();
        if kind == ErrorKind::Auth {
            self.auth_blocked = true;
        }
        match calendar {
            Some(url) => {
                if generation != self.generation {
                    return;
                }
                self.pending.remove(url);
                let worse = self
                    .round_error
                    .as_ref()
                    .is_none_or(|(k, _)| severity(kind) > severity(*k));
                if worse {
                    self.round_error = Some((kind, message));
                }
                self.finish_round_if_done(now);
            }
            None => {
                if generation != self.list_generation {
                    return;
                }
                self.pending.clear();
                self.round_error = None;
                self.status = self.status_for(kind, message);
            }
        }
    }

    /// A write was answered with `401`: same as a failed read, automatic
    /// refresh stops until the user retries or changes the password. The
    /// cache is kept; requests still in flight are dropped (their results
    /// would otherwise turn the status back to `Synced`).
    pub fn on_write_auth_failed(&mut self) {
        self.auth_blocked = true;
        self.generation += 1;
        self.next_list_generation();
        self.pending.clear();
        self.round_error = None;
        self.status = SyncStatus::AuthFailed;
    }

    fn status_for(&self, kind: ErrorKind, message: String) -> SyncStatus {
        match kind {
            ErrorKind::Auth => SyncStatus::AuthFailed,
            ErrorKind::Offline => SyncStatus::Offline {
                last_sync: self.last_sync,
                error: message,
            },
            ErrorKind::Config => SyncStatus::ConfigError(message),
            // Write errors never reach `SyncState` (the app handles them); if one
            // does, showing it as a server problem is the safe reading.
            ErrorKind::Server | ErrorKind::Conflict | ErrorKind::Rejected => {
                SyncStatus::ServerError(message)
            }
        }
    }

    fn needs_fetch(&self, calendar: &Url) -> bool {
        let wanted = self.view.widened(RANGE_MARGIN_DAYS);
        self.cache.get(calendar).is_none_or(|c| c.needs(&wanted))
    }

    fn begin_round(&mut self, targets: Vec<Url>) -> Vec<SyncAction> {
        self.generation += 1;
        self.pending = targets.iter().cloned().collect();
        self.round_error = None;
        self.status = SyncStatus::Loading;
        let range = self.view.widened(PREFETCH_DAYS);
        targets
            .into_iter()
            .map(|calendar| SyncAction::Fetch {
                components: self
                    .calendars
                    .iter()
                    .find(|c| c.url == calendar)
                    .map_or_else(Components::default, |c| c.components),
                calendar,
                range,
                generation: self.generation,
            })
            .collect()
    }

    fn finish_round_if_done(&mut self, now: DateTime<Utc>) {
        if !self.pending.is_empty() {
            return;
        }
        match self.round_error.take() {
            Some((kind, message)) => self.status = self.status_for(kind, message),
            None => {
                self.last_sync = Some(now);
                self.status = SyncStatus::Synced { at: now };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;

    const SIMPLE: &str = include_str!("../../dayflow-ical/tests/fixtures/apple-simple.ics");

    fn day(d: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, d, 0, 0, 0).unwrap()
    }

    fn week() -> TimeRange {
        TimeRange::new(day(7), day(14))
    }

    fn cal(name: &str, ctag: Option<&str>) -> Calendar {
        Calendar {
            url: Url::parse(&format!("https://cal.example.com/alice/{name}/")).unwrap(),
            display_name: name.into(),
            color: None,
            ctag: ctag.map(str::to_owned),
            components: dayflow_core::Components::EVENTS_ONLY,
        }
    }

    fn res(c: &Calendar, file: &str) -> EventResource {
        dayflow_ical::parse_resource(
            SIMPLE,
            c.url.clone(),
            c.url.join(file).unwrap(),
            Some("\"e\"".into()),
        )
        .unwrap()
        .unwrap()
    }

    fn discovery(cals: &[Calendar]) -> Discovery {
        let home = Url::parse("https://cal.example.com/alice/").unwrap();
        Discovery {
            principal: home.clone(),
            calendar_home: home,
            calendars: cals.to_vec(),
        }
    }

    fn fetches(actions: &[SyncAction]) -> Vec<(Url, TimeRange, u64)> {
        actions
            .iter()
            .filter_map(|a| match a {
                SyncAction::Fetch {
                    calendar,
                    range,
                    generation,
                    ..
                } => Some((calendar.clone(), *range, *generation)),
                _ => None,
            })
            .collect()
    }

    /// Runs the fetch actions to completion, one event file per calendar.
    fn complete(s: &mut SyncState, actions: &[SyncAction], now: DateTime<Utc>) {
        for (url, range, generation) in fetches(actions) {
            let c = s.calendars.iter().find(|c| c.url == url).unwrap().clone();
            s.on_events(&url, range, generation, vec![res(&c, "a.ics")], now);
        }
    }

    fn synced(ctags: [Option<&str>; 2]) -> (SyncState, Vec<Calendar>) {
        let cals = vec![cal("work", ctags[0]), cal("home", ctags[1])];
        let mut s = SyncState::new(week());
        assert!(matches!(s.start()[..], [SyncAction::Discover { .. }]));
        let acts = s.on_discovered(discovery(&cals), s.list_generation(), day(1));
        complete(&mut s, &acts, day(1));
        assert_eq!(s.status, SyncStatus::Synced { at: day(1) });
        (s, cals)
    }

    #[test]
    fn start_and_first_load() {
        let mut s = SyncState::new(week());
        assert_eq!(s.status, SyncStatus::NotConfigured);
        assert!(matches!(s.start()[..], [SyncAction::Discover { .. }]));
        assert_eq!(s.status, SyncStatus::Connecting);

        let cals = vec![cal("work", Some("1")), cal("home", Some("1"))];
        let acts = s.on_calendars(cals, s.list_generation(), day(1));
        assert_eq!(s.status, SyncStatus::Loading);
        let f = fetches(&acts);
        assert_eq!(f.len(), 2);
        assert!(
            f.iter()
                .all(|(_, r, _)| *r == week().widened(PREFETCH_DAYS)),
            "a week either side is prefetched"
        );
        complete(&mut s, &acts, day(1));
        assert_eq!(s.resources().count(), 2);
    }

    #[test]
    fn view_change_inside_covered_range_makes_no_request() {
        let (mut s, _) = synced([Some("1"), Some("1")]);
        // Covered: Nov 29..Dec 22 (8 days prefetched each side of Dec 7..14).
        assert!(s.set_view(TimeRange::new(day(7), day(14))).is_empty());
        assert!(s.set_view(TimeRange::new(day(8), day(13))).is_empty());
        // The next and previous weeks, with their one-day margin, are cached.
        assert!(s.set_view(TimeRange::new(day(14), day(21))).is_empty());
        assert!(
            s.set_view(TimeRange::new(day(7) - chrono::TimeDelta::days(7), day(7)))
                .is_empty()
        );
        // One more day and the margin leaves the covered range.
        let acts = s.set_view(TimeRange::new(day(15), day(22)));
        assert_eq!(fetches(&acts).len(), 2);
        assert_eq!(s.status, SyncStatus::Loading);
        complete(&mut s, &acts, day(2));
        // Both ranges are now cached: going back is free.
        assert!(s.set_view(week()).is_empty());
        assert_eq!(s.status, SyncStatus::Synced { at: day(2) });
    }

    #[test]
    fn unchanged_ctag_is_skipped() {
        let (mut s, cals) = synced([Some("1"), Some("1")]);
        assert!(matches!(
            s.refresh(false)[..],
            [SyncAction::ListCalendars { .. }]
        ));
        let acts = s.on_calendars(cals, s.list_generation(), day(2));
        assert!(acts.is_empty());
        assert_eq!(s.status, SyncStatus::Synced { at: day(2) });
    }

    #[test]
    fn changed_ctag_reloads_only_that_calendar_and_replaces_its_data() {
        let (mut s, mut cals) = synced([Some("1"), Some("1")]);
        cals[0].ctag = Some("2".into());
        let acts = s.on_calendars(cals.clone(), s.list_generation(), day(2));
        let f = fetches(&acts);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].0, cals[0].url);
        // Old data stays visible until the reload lands.
        assert_eq!(s.resource_count(&cals[0].url), 1);
        let (url, range, generation) = f[0].clone();
        s.on_events(
            &url,
            range,
            generation,
            vec![res(&cals[0], "b.ics")],
            day(2),
        );
        assert_eq!(s.resource_count(&cals[0].url), 1, "replaced, not merged");
        assert!(
            s.resources()
                .any(|r| r.href.path().ends_with("/work/b.ics"))
        );
        assert!(
            !s.resources()
                .any(|r| r.href.path().ends_with("/work/a.ics"))
        );
        assert_eq!(
            s.resource_count(&cals[1].url),
            1,
            "other calendar untouched"
        );
    }

    #[test]
    fn missing_ctag_always_reloads() {
        let (mut s, cals) = synced([None, Some("1")]);
        let acts = s.on_calendars(cals.clone(), s.list_generation(), day(2));
        let f = fetches(&acts);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].0, cals[0].url);
    }

    #[test]
    fn new_and_removed_calendars() {
        let (mut s, mut cals) = synced([Some("1"), Some("1")]);
        let removed = cals.remove(1);
        cals.push(cal("new", Some("1")));
        let acts = s.on_calendars(cals.clone(), s.list_generation(), day(2));
        let f = fetches(&acts);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].0, cals[1].url);
        assert_eq!(s.calendars.len(), 2);
        assert_eq!(s.resource_count(&removed.url), 0);
        assert!(!s.resources().any(|r| r.calendar == removed.url));
    }

    #[test]
    fn late_result_of_an_older_generation_is_dropped() {
        let mut s = SyncState::new(week());
        s.start();
        let cals = vec![cal("work", Some("1"))];
        let old = s.on_calendars(cals.clone(), s.list_generation(), day(1));
        let (url, range, old_gen) = fetches(&old)[0].clone();
        // The user navigates before the first fetch returns.
        let new = s.set_view(TimeRange::new(day(14), day(21)));
        let (_, new_range, new_gen) = fetches(&new)[0].clone();
        assert!(new_gen > old_gen);
        s.on_events(
            &url,
            range,
            old_gen,
            vec![res(&cals[0], "late.ics")],
            day(1),
        );
        assert_eq!(s.resources().count(), 0);
        assert_eq!(s.status, SyncStatus::Loading);
        s.on_events(
            &url,
            new_range,
            new_gen,
            vec![res(&cals[0], "ok.ics")],
            day(1),
        );
        assert_eq!(s.resources().count(), 1);
        assert_eq!(s.status, SyncStatus::Synced { at: day(1) });
    }

    #[test]
    fn offline_keeps_data_and_retries_on_next_tick() {
        let (mut s, _) = synced([Some("1"), Some("1")]);
        s.refresh(false);
        s.on_error(
            None,
            s.list_generation(),
            &Error::Network("down".into()),
            day(2),
        );
        assert!(matches!(
            &s.status,
            SyncStatus::Offline { last_sync: Some(t), error } if *t == day(1) && error.contains("down")
        ));
        assert_eq!(s.calendars.len(), 2);
        assert_eq!(s.resources().count(), 2);
        assert!(
            matches!(s.refresh(false)[..], [SyncAction::ListCalendars { .. }]),
            "periodic keeps trying"
        );
    }

    #[test]
    fn auth_failure_stops_periodic_refresh_until_manual_or_new_credentials() {
        let (mut s, _) = synced([Some("1"), Some("1")]);
        s.refresh(false);
        s.on_error(None, s.list_generation(), &Error::Unauthorized, day(2));
        assert_eq!(s.status, SyncStatus::AuthFailed);
        assert_eq!(s.resources().count(), 2, "data kept");
        assert!(s.refresh(false).is_empty(), "periodic tick stops");
        assert!(s.set_view(TimeRange::new(day(21), day(28))).is_empty());
        assert!(
            matches!(s.refresh(true)[..], [SyncAction::ListCalendars { .. }]),
            "manual retry runs"
        );

        s.on_error(None, s.list_generation(), &Error::Unauthorized, day(3));
        assert!(s.refresh(false).is_empty());
        assert!(matches!(
            s.credentials_changed()[..],
            [SyncAction::Discover { .. }]
        ));
        assert_eq!(s.status, SyncStatus::Connecting);
        assert!(matches!(
            s.refresh(false)[..],
            [SyncAction::ListCalendars { .. }]
        ));
    }

    #[test]
    fn write_auth_failure_blocks_refresh_like_a_read_failure() {
        let (mut s, _) = synced([Some("1"), Some("1")]);
        let actions = s.refresh(false);
        let stale_gen = match &actions[..] {
            [SyncAction::ListCalendars { generation, .. }] => *generation,
            other => panic!("{other:?}"),
        };
        s.on_write_auth_failed();
        assert_eq!(s.status, SyncStatus::AuthFailed);
        assert_eq!(s.resources().count(), 2, "data kept");
        assert!(s.refresh(false).is_empty(), "periodic tick stops");
        assert!(s.set_view(TimeRange::new(day(21), day(28))).is_empty());
        // A list request that was in flight cannot flip the status back.
        let late = s.on_calendars(vec![], stale_gen, day(2));
        assert!(late.is_empty());
        assert_eq!(s.status, SyncStatus::AuthFailed);
        assert!(matches!(
            s.refresh(true)[..],
            [SyncAction::ListCalendars { .. }]
        ));
    }

    #[test]
    fn config_and_server_errors_keep_data_and_keep_trying() {
        let (mut s, _) = synced([Some("1"), Some("1")]);
        s.on_error(
            None,
            s.list_generation(),
            &Error::NotCalDav("x".into()),
            day(2),
        );
        assert!(matches!(s.status, SyncStatus::ConfigError(_)));
        assert!(matches!(
            s.refresh(false)[..],
            [SyncAction::ListCalendars { .. }]
        ));
        s.on_error(
            None,
            s.list_generation(),
            &Error::Server { status: 500 },
            day(3),
        );
        assert!(matches!(s.status, SyncStatus::ServerError(_)));
        assert_eq!(s.resources().count(), 2);
        assert!(matches!(
            s.refresh(false)[..],
            [SyncAction::ListCalendars { .. }]
        ));
    }

    #[test]
    fn one_calendar_fails_the_other_succeeds() {
        let (mut s, mut cals) = synced([Some("1"), Some("1")]);
        cals[0].ctag = Some("2".into());
        cals[1].ctag = Some("2".into());
        let acts = s.on_calendars(cals.clone(), s.list_generation(), day(2));
        let f = fetches(&acts);
        assert_eq!(f.len(), 2);
        let generation = f[0].2;
        s.on_events(
            &cals[1].url,
            f[1].1,
            generation,
            vec![res(&cals[1], "b.ics")],
            day(2),
        );
        assert_eq!(
            s.status,
            SyncStatus::Loading,
            "still waiting for the other one"
        );
        s.on_error(Some(&cals[0].url), generation, &Error::Timeout, day(2));
        assert!(matches!(s.status, SyncStatus::Offline { .. }));
        assert_eq!(
            s.resource_count(&cals[0].url),
            1,
            "failed calendar keeps old data"
        );
        assert!(
            s.resources()
                .any(|r| r.href.path().ends_with("/home/b.ics"))
        );
    }

    #[test]
    fn worst_error_wins() {
        let (mut s, mut cals) = synced([Some("1"), Some("1")]);
        cals[0].ctag = Some("2".into());
        cals[1].ctag = Some("2".into());
        let acts = s.on_calendars(cals.clone(), s.list_generation(), day(2));
        let generation = fetches(&acts)[0].2;
        s.on_error(Some(&cals[0].url), generation, &Error::Timeout, day(2));
        s.on_error(
            Some(&cals[1].url),
            generation,
            &Error::Server { status: 503 },
            day(2),
        );
        assert!(matches!(s.status, SyncStatus::ServerError(_)));
    }

    #[test]
    fn refresh_before_any_successful_connection_rediscovers() {
        let mut s = SyncState::new(week());
        s.start();
        s.on_error(
            None,
            s.list_generation(),
            &Error::Network("down".into()),
            day(1),
        );
        assert!(matches!(
            s.status,
            SyncStatus::Offline {
                last_sync: None,
                ..
            }
        ));
        assert!(matches!(
            s.refresh(false)[..],
            [SyncAction::Discover { .. }]
        ));
    }

    #[test]
    fn slow_older_list_result_cannot_overwrite_a_newer_one() {
        let (mut s, cals) = synced([Some("1"), Some("1")]);
        let old = s.list_generation();
        s.refresh(false); // tick 1, slow
        let slow = s.list_generation();
        s.refresh(true); // manual refresh, newer
        let newer = s.list_generation();
        assert!(old < slow && slow < newer);

        // Newer result lands first, then the slow one with different data.
        s.on_calendars(cals.clone(), newer, day(3));
        assert_eq!(s.status, SyncStatus::Synced { at: day(3) });
        assert!(s.on_calendars(Vec::new(), slow, day(4)).is_empty());
        assert_eq!(s.calendars.len(), 2, "stale list ignored");
        s.on_error(None, slow, &Error::Network("late".into()), day(4));
        assert_eq!(
            s.status,
            SyncStatus::Synced { at: day(3) },
            "stale error ignored"
        );
    }

    #[test]
    fn refresh_carries_the_discovered_home() {
        let (mut s, _) = synced([Some("1"), Some("1")]);
        let home = s
            .calendar_home()
            .cloned()
            .expect("home stored by discovery");
        assert_eq!(
            s.refresh(false),
            [SyncAction::ListCalendars {
                generation: s.list_generation(),
                home
            }]
        );
    }

    #[test]
    fn older_ok_newer_failed_ends_offline_without_the_older_sync_time() {
        let (mut s, cals) = synced([Some("1"), Some("1")]);
        s.refresh(false);
        let older = s.list_generation();
        s.refresh(false);
        let newer = s.list_generation();
        // The older request succeeds late: ignored, so it does not count as a sync.
        assert!(s.on_calendars(cals, older, day(3)).is_empty());
        s.on_error(None, newer, &Error::Network("down".into()), day(4));
        assert!(matches!(
            &s.status,
            SyncStatus::Offline { last_sync: Some(t), .. } if *t == day(1)
        ));
        assert_eq!(s.last_sync, Some(day(1)));
        assert_eq!(s.resources().count(), 2, "data kept");
    }

    // ---- local writes vs. fetches in flight (CORE-2)

    fn retitled(mut r: EventResource, title: &str) -> EventResource {
        if let Some(m) = r.master.as_mut() {
            m.summary = title.into();
        }
        r
    }

    fn title_of(s: &SyncState, calendar: &Url, file: &str) -> Option<String> {
        s.resources()
            .find(|r| r.href == calendar.join(file).unwrap())
            .and_then(|r| r.master.as_ref().map(|m| m.summary.clone()))
    }

    /// A fetch round that is in flight: view moved to a range not yet cached.
    fn in_flight() -> (SyncState, Vec<Calendar>, (Url, TimeRange, u64)) {
        let (mut s, cals) = synced([Some("1"), Some("1")]);
        // Two weeks on: past the prefetched neighbour week.
        let acts = s.set_view(TimeRange::new(day(21), day(28)));
        let f = fetches(&acts);
        let work = f
            .iter()
            .find(|(u, _, _)| *u == cals[0].url)
            .unwrap()
            .clone();
        (s, cals, work)
    }

    #[test]
    fn upsert_puts_the_fresh_version_in_the_cache() {
        let (mut s, cals) = synced([Some("1"), Some("1")]);
        let new = retitled(res(&cals[0], "a.ics"), "edited");
        s.upsert(new);
        assert_eq!(
            title_of(&s, &cals[0].url, "a.ics").as_deref(),
            Some("edited")
        );
        // Unknown calendar: ignored.
        let other = cal("elsewhere", None);
        s.upsert(res(&other, "x.ics"));
        assert_eq!(s.resources().count(), 2);
    }

    #[test]
    fn older_fetch_does_not_overwrite_an_upsert() {
        let (mut s, cals, (url, range, generation)) = in_flight();
        s.upsert(retitled(res(&cals[0], "a.ics"), "edited"));
        // The fetch started before the write finished and now returns old data.
        s.on_events(
            &url,
            range,
            generation,
            vec![res(&cals[0], "a.ics")],
            day(3),
        );
        assert_eq!(title_of(&s, &url, "a.ics").as_deref(), Some("edited"));
    }

    #[test]
    fn older_fetch_does_not_resurrect_a_removed_event() {
        let (mut s, cals, (url, range, generation)) = in_flight();
        s.remove(&cals[0].url, &cals[0].url.join("a.ics").unwrap());
        assert_eq!(title_of(&s, &url, "a.ics"), None);
        s.on_events(
            &url,
            range,
            generation,
            vec![res(&cals[0], "a.ics")],
            day(3),
        );
        assert_eq!(title_of(&s, &url, "a.ics"), None, "tombstone holds");
        assert_eq!(s.resource_count(&url), 0);
    }

    #[test]
    fn older_fetch_does_not_bring_back_an_occurrence_deleted_by_rec3() {
        // REC-3 is an upsert of the master with one more EXDATE.
        let (mut s, cals, (url, range, generation)) = in_flight();
        let mut patched = res(&cals[0], "a.ics");
        patched.raw.push_str("EXDATE-ADDED");
        s.upsert(patched.clone());
        s.on_events(
            &url,
            range,
            generation,
            vec![res(&cals[0], "a.ics")],
            day(3),
        );
        let kept = s.resources().find(|r| r.href == patched.href).unwrap();
        assert!(kept.raw.ends_with("EXDATE-ADDED"));
    }

    #[test]
    fn a_fetch_started_after_the_write_lets_the_server_win() {
        let (mut s, mut cals) = synced([Some("1"), Some("1")]);
        s.upsert(retitled(res(&cals[0], "a.ics"), "edited"));
        s.remove(&cals[1].url, &cals[1].url.join("a.ics").unwrap());

        // Our own write changed the ctag; the next list starts a new round (new generation).
        cals[0].ctag = Some("2".into());
        cals[1].ctag = Some("2".into());
        let acts = s.on_calendars(cals.clone(), s.list_generation(), day(2));
        complete(&mut s, &acts, day(2));
        // The server's data replaced both: `a.ics` is back in `home` (the server still has it).
        assert_eq!(
            title_of(&s, &cals[0].url, "a.ics").as_deref(),
            Some("Dentist")
        );
        assert_eq!(
            title_of(&s, &cals[1].url, "a.ics").as_deref(),
            Some("Dentist")
        );
    }

    #[test]
    fn stale_clear_keeps_what_was_written_in_this_round() {
        let (mut s, mut cals) = synced([Some("1"), Some("1")]);
        cals[0].ctag = Some("2".into());
        let acts = s.on_calendars(cals.clone(), s.list_generation(), day(2));
        let (url, range, generation) = fetches(&acts)[0].clone();
        // A write lands while the reload is in flight, then the reload (which
        // does not list the new event yet) clears the stale cache.
        let created = res(&cals[0], "new.ics");
        s.upsert(created);
        s.on_events(&url, range, generation, vec![], day(3));
        assert_eq!(s.resource_count(&url), 1);
        assert!(title_of(&s, &url, "new.ics").is_some());
        assert_eq!(title_of(&s, &url, "a.ics"), None, "stale data is gone");
    }

    fn todo(c: &Calendar, file: &str, summary: &str) -> TodoResource {
        let raw = include_str!("../../dayflow-ical/tests/fixtures/todo-timed.ics")
            .replace("Read a book", summary);
        dayflow_ical::parse_todo_resource(
            &raw,
            c.url.clone(),
            c.url.join(file).unwrap(),
            Some("\"t\"".into()),
        )
        .unwrap()
        .unwrap()
    }

    #[test]
    fn fetch_carries_what_the_calendar_holds() {
        let mut work = cal("work", Some("1"));
        work.components = Components {
            events: false,
            todos: true,
        };
        let mut s = SyncState::new(week());
        s.start();
        let acts = s.on_calendars(vec![work.clone()], s.list_generation(), day(1));
        assert!(matches!(
            &acts[..],
            [SyncAction::Fetch { components, .. }] if *components == work.components
        ));
    }

    #[test]
    fn todos_are_cached_next_to_events_and_follow_the_ctag() {
        let (mut s, cals) = synced([Some("1"), Some("1")]);
        let generation = s.generation();
        let range = week().widened(PREFETCH_DAYS);
        s.on_todos(&cals[0].url, generation, vec![todo(&cals[0], "t.ics", "A")]);
        assert_eq!(s.todos().count(), 1);

        // A new ctag: the next fetch replaces both events and tasks.
        let mut moved = cals.clone();
        moved[0].ctag = Some("2".into());
        s.refresh(true);
        let list_generation = s.list_generation();
        let acts = s.on_calendars(moved, list_generation, day(2));
        let f = fetches(&acts);
        assert_eq!(f.len(), 1, "only the changed calendar is fetched");
        s.on_events(&f[0].0, range, f[0].2, Vec::new(), day(2));
        s.on_todos(&f[0].0, f[0].2, vec![todo(&cals[0], "u.ics", "B")]);
        let names: Vec<_> = s.todos().map(|t| t.data.summary.clone()).collect();
        assert_eq!(names, ["B"], "the stale task is gone");
    }

    #[test]
    fn a_confirmed_task_write_survives_a_fetch_of_the_same_generation() {
        let (mut s, cals) = synced([Some("1"), Some("1")]);
        let generation = s.generation();
        let fresh = todo(&cals[0], "t.ics", "mine");
        s.upsert_todo(fresh.clone());
        // A fetch that started before the write returns its older copy.
        s.on_todos(
            &cals[0].url,
            generation,
            vec![todo(&cals[0], "t.ics", "old")],
        );
        assert_eq!(
            s.todos()
                .map(|t| t.data.summary.as_str())
                .collect::<Vec<_>>(),
            ["mine"]
        );
        s.remove_todo(&cals[0].url, &fresh.href);
        s.on_todos(&cals[0].url, generation, vec![fresh]);
        assert_eq!(
            s.todos().count(),
            0,
            "a delete is not undone by an old fetch"
        );
    }
}
