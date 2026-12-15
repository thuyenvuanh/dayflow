//! P1-NOTIF: toast text, the "already shown" set and the tick logic.
//!
//! No IO here except the state file. The platform part is behind [`Notifier`]
//! (`notify_win.rs` on Windows, [`NullNotifier`] elsewhere), so the engine is
//! tested with [`RecordingNotifier`] (PRP `notifications`).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use chrono_tz::Tz;
use dayflow_core::duration::format_duration_vi;
use dayflow_core::notify::{AlarmKey, DueAlarm, due_alarms};
use dayflow_core::{EventResource, NotifyConfig, OccKey};

/// Tick period of the engine (subscription in `app.rs`).
pub const TICK: std::time::Duration = std::time::Duration::from_secs(15);
/// A gap this long between two ticks means the PC slept: do not replay it all.
const SLEEP_GAP: TimeDelta = TimeDelta::seconds(45);
/// Entries older than this are dropped from the state file.
const KEEP_FIRED: TimeDelta = TimeDelta::days(2);
/// Windows AppUserModelID; never change it after a release (PRP Q6).
#[cfg_attr(not(windows), allow(dead_code))]
pub const APP_ID: &str = "VN.Dayflow";

/// What the OS shows (text only; the look is Windows').
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toast {
    pub title: String,
    pub line1: String,
    pub line2: String,
}

/// Platform seam. `on_click` runs on another thread when the toast is clicked.
pub trait Notifier: Send + Sync {
    fn show(&self, toast: &Toast, on_click: Box<dyn Fn() + Send + 'static>) -> Result<(), String>;
}

/// Non-Windows builds (dev, CI on Linux): nothing is shown.
#[cfg_attr(windows, allow(dead_code))]
pub struct NullNotifier;

impl Notifier for NullNotifier {
    fn show(&self, toast: &Toast, _: Box<dyn Fn() + Send + 'static>) -> Result<(), String> {
        tracing::info!("notify (no toast on this OS): {}", toast.title);
        Ok(())
    }
}

/// Creates the tray icon; `false` when there is none (not Windows, or it failed),
/// in which case closing the window always quits.
pub fn start_tray() -> bool {
    #[cfg(windows)]
    {
        match crate::tray_win::create() {
            Ok(()) => true,
            Err(e) => {
                tracing::warn!("no tray icon, closing the window will quit: {e}");
                false
            }
        }
    }
    #[cfg(not(windows))]
    {
        // Dev aid (CLAUDE.md): pretend there is a tray, to try hide/reopen on Linux.
        cfg!(debug_assertions) && std::env::var_os("DAYFLOW_FAKE_TRAY").is_some()
    }
}

/// Removes the tray icon (notifications switched off in Settings).
pub fn stop_tray() {
    #[cfg(windows)]
    crate::tray_win::destroy();
}

/// The notifier of this platform.
pub fn default_notifier() -> Arc<dyn Notifier> {
    #[cfg(windows)]
    {
        Arc::new(crate::notify_win::WindowsNotifier::new())
    }
    #[cfg(not(windows))]
    {
        Arc::new(NullNotifier)
    }
}

/// Time to the start as the toast shows it (`Sau 13 phút nữa`, `Sau 1 ngày nữa`): from one
/// hour up it is rounded to the nearest 5 minutes, so `23 giờ 59` reads `1 ngày`.
fn round_until(until: TimeDelta) -> TimeDelta {
    if until < TimeDelta::hours(1) {
        return until;
    }
    let step = 5 * 60;
    TimeDelta::seconds((until.num_seconds() + step / 2) / step * step)
}

/// Text of one toast (ux-copy of the PRP).
pub fn toast_for(due: &DueAlarm, now: DateTime<Utc>, tz: &Tz) -> Toast {
    let title = if due.summary.trim().is_empty() {
        "(Không có tiêu đề)".to_string()
    } else {
        due.summary.trim().to_string()
    };
    let hm = |t: DateTime<Utc>| t.with_timezone(tz).format("%H:%M").to_string();
    let when = if due.all_day {
        "Cả ngày".to_string()
    } else {
        format!("{} – {}", hm(due.start), hm(due.end))
    };
    let line1 = match &due.location {
        Some(place) => format!("{when} · {}", place.trim()),
        None => when,
    };
    let until = due.start - now;
    let mut line2 = if due.all_day {
        let today = now.with_timezone(tz).date_naive();
        let day = due.start.with_timezone(tz).date_naive();
        if day == today {
            "Hôm nay".to_string()
        } else {
            day.format("%d/%m").to_string()
        }
    } else if until >= TimeDelta::minutes(1) {
        format!("Sau {} nữa", format_duration_vi(round_until(until)))
    } else if until > TimeDelta::minutes(-1) {
        "Bây giờ".to_string()
    } else {
        format!("Đã bắt đầu {} trước", format_duration_vi(-until))
    };
    if let Some(travel) = due.travel_time.filter(|_| !due.all_day) {
        line2 = format!("Cần đi lúc {} · {line2}", hm(due.start - travel));
    }
    Toast {
        title,
        line1,
        line2,
    }
}

/// Alarms already shown, kept in RAM and in `notify-state.json`'s simple
/// tab-separated cousin (`notify-state.tsv`): `fired_unix, uid, start, index`.
#[derive(Debug, Default)]
pub struct FiredSet {
    map: BTreeMap<AlarmKey, DateTime<Utc>>,
    path: Option<PathBuf>,
}

impl FiredSet {
    pub fn load(path: Option<PathBuf>) -> Self {
        let mut set = Self {
            map: BTreeMap::new(),
            path,
        };
        let Some(text) = set
            .path
            .as_deref()
            .and_then(|p| std::fs::read_to_string(p).ok())
        else {
            return set;
        };
        for line in text.lines() {
            let mut f = line.split('\t');
            let (Some(at), Some(uid), Some(start), Some(idx)) =
                (f.next(), f.next(), f.next(), f.next())
            else {
                continue;
            };
            let (Ok(at), Ok(idx)) = (at.parse::<i64>(), idx.parse::<u8>()) else {
                continue;
            };
            let Some(at) = DateTime::from_timestamp(at, 0) else {
                continue;
            };
            set.map.insert(
                AlarmKey {
                    uid: uid.into(),
                    occurrence_start: start.into(),
                    alarm_index: idx,
                },
                at,
            );
        }
        set
    }

    pub fn contains(&self, key: &AlarmKey) -> bool {
        self.map.contains_key(key)
    }

    pub fn insert(&mut self, key: AlarmKey, at: DateTime<Utc>) {
        self.map.insert(key, at);
    }

    /// Drops old entries, then writes the file (best effort).
    pub fn save(&mut self, now: DateTime<Utc>) {
        self.map.retain(|_, at| now - *at < KEEP_FIRED);
        let Some(path) = &self.path else { return };
        let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
        let text: String = self
            .map
            .iter()
            .map(|(k, at)| {
                format!(
                    "{}\t{}\t{}\t{}\n",
                    at.timestamp(),
                    clean(&k.uid),
                    k.occurrence_start,
                    k.alarm_index
                )
            })
            .collect();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Err(e) = std::fs::write(path, text) {
            tracing::warn!("notify state not saved: {e}");
        }
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.map.len()
    }
}

pub fn state_path() -> Option<PathBuf> {
    directories::ProjectDirs::from("", "", "Dayflow")
        .map(|d| d.data_local_dir().join("notify-state.tsv"))
}

/// A click on a toast: where to go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Click {
    pub occ: OccKey,
    /// Local date of the occurrence's start.
    pub day: NaiveDate,
}

type ClickBus = (
    iced::futures::channel::mpsc::UnboundedSender<Click>,
    std::sync::Mutex<Option<iced::futures::channel::mpsc::UnboundedReceiver<Click>>>,
);
static BUS: std::sync::OnceLock<ClickBus> = std::sync::OnceLock::new();

fn bus() -> &'static ClickBus {
    BUS.get_or_init(|| {
        let (tx, rx) = iced::futures::channel::mpsc::unbounded();
        (tx, std::sync::Mutex::new(Some(rx)))
    })
}

/// The toast callback (another thread) sends here; the subscription reads.
pub fn click_handler(click: Click) -> Box<dyn Fn() + Send + 'static> {
    let tx = bus().0.clone();
    Box::new(move || {
        let _ = tx.unbounded_send(click.clone());
    })
}

/// Receiver of toast clicks; only the first caller gets it.
pub fn take_click_receiver() -> Option<iced::futures::channel::mpsc::UnboundedReceiver<Click>> {
    bus().1.lock().ok().and_then(|mut r| r.take())
}

/// What the tray menu asks for (built by the Windows tray; tests build it too).
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCmd {
    Open,
    /// "Tắt nhắc 1 giờ".
    Pause,
    Quit,
}

type TrayBus = (
    iced::futures::channel::mpsc::UnboundedSender<TrayCmd>,
    std::sync::Mutex<Option<iced::futures::channel::mpsc::UnboundedReceiver<TrayCmd>>>,
);
static TRAY_BUS: std::sync::OnceLock<TrayBus> = std::sync::OnceLock::new();

fn tray_bus() -> &'static TrayBus {
    TRAY_BUS.get_or_init(|| {
        let (tx, rx) = iced::futures::channel::mpsc::unbounded();
        (tx, std::sync::Mutex::new(Some(rx)))
    })
}

/// Called from the tray's event handler thread.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn send_tray(cmd: TrayCmd) {
    let _ = tray_bus().0.unbounded_send(cmd);
}

pub fn take_tray_receiver() -> Option<iced::futures::channel::mpsc::UnboundedReceiver<TrayCmd>> {
    tray_bus().1.lock().ok().and_then(|mut r| r.take())
}

/// One shown toast, for the click handler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fired {
    pub key: AlarmKey,
    pub occ: OccKey,
    pub toast: Toast,
}

#[derive(Debug, Default)]
pub struct NotifyEngine {
    pub fired: FiredSet,
    /// Upcoming events fetched for reminders (independent of the grid's view).
    pub upcoming: Vec<EventResource>,
    /// `true` once the first fetch arrived: no tick before that.
    pub loaded: bool,
    last_tick: Option<DateTime<Utc>>,
    pub last_fetch: Option<DateTime<Utc>>,
    pub fetching: bool,
    /// `SyncState::generation` seen at the last fetch (a write bumps it).
    pub seen_generation: u64,
    /// "Tắt nhắc 1 giờ" from the tray: nothing is shown until then.
    pub paused_until: Option<DateTime<Utc>>,
}

impl NotifyEngine {
    pub fn new(fired: FiredSet) -> Self {
        Self {
            fired,
            ..Self::default()
        }
    }

    /// The window `(after, upto]` to check at `now` (PRP Q3): normally since
    /// the last tick; at start or after a sleep, the last `catch_up` only.
    pub fn window(&self, now: DateTime<Utc>, cfg: &NotifyConfig) -> DateTime<Utc> {
        match self.last_tick {
            Some(last) if now - last <= SLEEP_GAP => last,
            Some(last) => last.max(now - cfg.catch_up()),
            None => now - cfg.catch_up(),
        }
    }

    /// Shows what is due. An alarm is marked shown even when the OS refused
    /// the toast (logged), so a broken setup cannot loop every 15 seconds.
    pub fn tick(
        &mut self,
        now: DateTime<Utc>,
        cfg: &NotifyConfig,
        tz: &Tz,
        notifier: &dyn Notifier,
        on_click: &dyn Fn(&DueAlarm) -> Box<dyn Fn() + Send + 'static>,
    ) -> Vec<Fired> {
        if !self.loaded {
            return Vec::new();
        }
        let after = self.window(now, cfg);
        self.last_tick = Some(now);
        if !cfg.enabled || self.paused_until.is_some_and(|until| now < until) {
            return Vec::new();
        }
        self.paused_until = None;
        let mut shown = Vec::new();
        for due in due_alarms(&self.upcoming, after, now, tz) {
            if self.fired.contains(&due.key) {
                continue;
            }
            let toast = toast_for(&due, now, tz);
            let late = (now - due.fire_at).num_seconds();
            match notifier.show(&toast, on_click(&due)) {
                Ok(()) => tracing::info!("notify: fired uid={} late={late}s", due.key.uid),
                Err(e) => tracing::warn!("notify: toast failed for uid={}: {e}", due.key.uid),
            }
            self.fired.insert(due.key.clone(), now);
            shown.push(Fired {
                key: due.key,
                occ: due.occ,
                toast,
            });
        }
        if !shown.is_empty() {
            self.fired.save(now);
        }
        shown
    }

    /// Replaces the upcoming events after a fetch.
    pub fn set_upcoming(
        &mut self,
        events: Vec<EventResource>,
        now: DateTime<Utc>,
        generation: u64,
    ) {
        self.upcoming = events;
        self.loaded = true;
        self.fetching = false;
        self.last_fetch = Some(now);
        self.seen_generation = generation;
    }

    /// Time to fetch again: first time, five minutes passed, or a write
    /// changed the data (at most every 20 seconds).
    pub fn wants_fetch(&self, now: DateTime<Utc>, generation: u64, interval: TimeDelta) -> bool {
        if self.fetching {
            return false;
        }
        match self.last_fetch {
            None => true,
            Some(at) => {
                now - at >= interval
                    || (generation != self.seen_generation && now - at >= TimeDelta::seconds(20))
            }
        }
    }
}

#[cfg(test)]
mod tests;
