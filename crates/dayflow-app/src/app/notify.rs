//! P1-NOTIF in the app: fetch upcoming events, tick, toast click.

use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};
use dayflow_caldav::TimeRange;
use dayflow_core::EventResource;
use iced::Task;
use iced::futures::{Stream, StreamExt};

use super::{Dayflow, Message, Screen};
use crate::notify::{self, Click, TrayCmd};

/// How far ahead reminders look (alarms set up to a week before).
const AHEAD: TimeDelta = TimeDelta::days(9);
const BEHIND: TimeDelta = TimeDelta::days(1);
/// OPS-7 / MEM-2: how long the window must stay closed before background mode.
const BACKGROUND_DELAY: std::time::Duration = std::time::Duration::from_secs(3);

/// Sleeps `BACKGROUND_DELAY`; the timer is made when the task runs (inside
/// the runtime), not when `update` returns it.
async fn delay() {
    tokio::time::sleep(BACKGROUND_DELAY).await;
}

/// Result of one fetch of the upcoming events (all calendars).
pub type Fetched = Result<Arc<Vec<EventResource>>, String>;

/// Subscription: tray menu commands.
pub fn tray_commands() -> impl Stream<Item = Message> {
    match notify::take_tray_receiver() {
        Some(rx) => rx.map(Message::Tray).boxed(),
        None => iced::futures::stream::pending().boxed(),
    }
}

/// Subscription: toast clicks arrive as messages.
pub fn clicks() -> impl Stream<Item = Message> {
    match notify::take_click_receiver() {
        Some(rx) => rx.map(Message::NotificationClicked).boxed(),
        None => iced::futures::stream::pending().boxed(),
    }
}

impl Dayflow {
    /// Applies `[notify] enabled` at once (Settings toggle): checks follow the
    /// flag (`notify_tick`); the tray icon is created or removed.
    pub(super) fn apply_notify_enabled(&mut self) {
        if self.config.notify.enabled {
            if !self.tray_ok
                && self.config.notify.close_behavior != dayflow_core::CloseBehavior::Quit
            {
                self.tray_ok = crate::notify::start_tray();
            }
        } else if self.tray_ok {
            crate::notify::stop_tray();
            self.tray_ok = false;
        }
    }
    /// Autostart: when the tray icon exists, the app starts in the tray.
    /// Returns whether it did; the caller then opens the window hidden (the
    /// renderer is ready, so the first tray click shows it at once).
    pub fn start_in_tray(&mut self) -> bool {
        if self.tray_ok && self.config.notify.enabled {
            self.window_hidden = true;
            return true;
        }
        false
    }

    /// Every minute and at each alarm (PERF-3): refetch when due, show what is
    /// due, then arm a timer for the next alarm. No 15-second polling: each
    /// message makes iced redraw the window.
    pub(super) fn notify_tick(&mut self) -> Task<Message> {
        if !self.config.notify.enabled {
            return Task::none();
        }
        let now = Utc::now();
        let hidden = self.config.ui.hidden_calendars.clone();
        let Screen::Main(m) = &mut self.screen else {
            return Task::none();
        };
        let ctags: Vec<notify::CalendarTag> = m
            .sync
            .calendars
            .iter()
            .filter(|c| !hidden.contains(&c.url))
            .map(|c| (c.url.clone(), c.ctag.clone()))
            .collect();
        let fetch = if !m.sync.calendars.is_empty()
            && self.notify.wants_fetch(now, m.sync.generation(), &ctags)
        {
            self.notify.start_fetch(ctags);
            let client = m.client.clone();
            let calendars: Vec<_> = m
                .sync
                .calendars
                .iter()
                .filter(|c| !hidden.contains(&c.url))
                .map(|c| c.url.clone())
                .collect();
            let range = TimeRange::new(now - BEHIND, now + AHEAD);
            Task::perform(
                async move {
                    let mut all = Vec::new();
                    let mut last_err = None;
                    let mut ok = 0;
                    for url in calendars {
                        match client.fetch_events(&url, range).await {
                            Ok(r) => {
                                ok += 1;
                                all.extend(r.resources);
                            }
                            Err(e) => last_err = Some(e.to_string()),
                        }
                    }
                    match last_err {
                        Some(e) if ok == 0 => Err(e),
                        _ => Ok(Arc::new(all)),
                    }
                },
                Message::NotifyFetched,
            )
        } else {
            Task::none()
        };
        self.show_due(now);
        Task::batch([fetch, self.arm_notify_timer(now)])
    }

    /// One timer to the next alarm; an older one is ignored by its id. Alarms
    /// further than a minute away are left to the minute tick.
    fn arm_notify_timer(&mut self, now: DateTime<Utc>) -> Task<Message> {
        let tz = self.zone.tz;
        let Some(at) = self.notify.next_fire(now, &tz) else {
            return Task::none();
        };
        let wait = at - now;
        if wait > TimeDelta::seconds(60) {
            return Task::none();
        }
        self.notify.timer += 1;
        let id = self.notify.timer;
        // A little after `fire_at`, so the check sees it as due.
        let wait = (wait + TimeDelta::milliseconds(250))
            .to_std()
            .unwrap_or_default();
        Task::perform(tokio::time::sleep(wait), move |()| Message::NotifyTimer(id))
    }

    pub(super) fn notify_fetched(&mut self, result: Fetched) -> Task<Message> {
        let now = Utc::now();
        let generation = match &self.screen {
            Screen::Main(m) => m.sync.generation(),
            Screen::Setup(_) => 0,
        };
        match result {
            Ok(events) => {
                self.notify
                    .set_upcoming(events.as_ref().clone(), now, generation);
                self.show_due(now);
                return self.arm_notify_timer(now);
            }
            Err(e) => {
                tracing::warn!("notify: cannot fetch upcoming events: {e}");
                self.notify.fetch_failed(now);
            }
        }
        Task::none()
    }

    /// A write changed the data: refetch at the next tick.
    pub(super) fn notify_invalidate(&mut self) {
        self.notify.last_fetch = self.notify.last_fetch.map(|_| DateTime::UNIX_EPOCH);
    }

    fn show_due(&mut self, now: DateTime<Utc>) {
        let tz = self.zone.tz;
        let cfg = self.config.notify.clone();
        let notifier = Arc::clone(&self.notifier);
        let _ = self.notify.tick(now, &cfg, &tz, notifier.as_ref(), &|due| {
            notify::click_handler(Click {
                occ: due.occ.clone(),
                day: due.start.with_timezone(&tz).date_naive(),
            })
        });
    }

    /// Toast click: bring the window up on the event's day and select it.
    pub(super) fn notification_clicked(&mut self, click: Click) -> Task<Message> {
        let Screen::Main(m) = &mut self.screen else {
            return self.focus_window();
        };
        let in_plan = m.plan.is_some();
        let exit = if in_plan {
            self.update(Message::Plan(super::plan::PlanMsg::Exit))
        } else {
            Task::none()
        };
        let Screen::Main(m) = &mut self.screen else {
            return exit;
        };
        m.anchor = click.day;
        let nav = self.after_navigation();
        if let Screen::Main(m) = &mut self.screen {
            m.selected = Some(click.occ);
        }
        self.rebuild();
        Task::batch([exit, nav, self.scroll_to_default(), self.focus_window()])
    }

    /// OPS-7 / MEM-2: the window is gone (closed to the tray, or the app
    /// started in the tray). After a few seconds without a new one, enter
    /// background mode. The wait lets the renderer's teardown finish before
    /// the trim, and skips it when the window comes straight back.
    pub fn schedule_background(&mut self) -> Task<Message> {
        self.background_id += 1;
        let id = self.background_id;
        Task::perform(delay(), move |()| Message::BackgroundIdle(id))
    }

    /// OPS-7 / MEM-2: the delay after a close has passed.
    pub(super) fn background_idle(&mut self, id: u64) {
        let unseen = !self.window_open || self.window_hidden;
        if id == self.background_id && unseen && !self.in_background {
            self.in_background = true;
            crate::memory::enter_background();
        }
    }

    /// OPS-7 / MEM-2: a window is wanted: back to normal priorities and stop a
    /// pending trim.
    fn leave_background(&mut self) {
        self.background_id += 1;
        if std::mem::take(&mut self.in_background) {
            crate::memory::leave_background();
        }
    }

    /// The window exists (boot or reopened). MEM-4: log its memory once the
    /// renderer has drawn. A window opened hidden (autostart in the tray)
    /// keeps the pending background mode.
    pub(super) fn window_opened(&mut self) -> Task<Message> {
        self.window_open = true;
        if self.window_hidden {
            return Task::none();
        }
        self.leave_background();
        Task::perform(delay(), |()| Message::LogWindowMemory)
    }

    /// Shows the window again: unhides it when it is in the tray, reopens it
    /// if it was closed, otherwise restores and focuses it.
    pub(super) fn focus_window(&mut self) -> Task<Message> {
        if self.window_open && std::mem::take(&mut self.window_hidden) {
            self.leave_background();
            let log = Task::perform(delay(), |()| Message::LogWindowMemory);
            let show = iced::window::latest().and_then(|id| {
                iced::window::set_mode::<Message>(id, iced::window::Mode::Windowed)
                    .chain(iced::window::minimize(id, false))
                    .chain(iced::window::gain_focus(id))
            });
            return Task::batch([show, log]);
        }
        if !self.window_open {
            self.leave_background();
            // Same place and size as before it was closed (kept in `bounds`).
            let mut ui = self.config.ui.clone();
            ui.window = self.bounds.or(ui.window);
            let settings = crate::window_settings(&ui);
            let (id, open) = iced::window::open(settings);
            self.window_open = true;
            if let Screen::Main(m) = &mut self.screen {
                m.cache.clear();
            }
            return open
                .map(|_| Message::WindowOpened)
                .chain(iced::window::gain_focus(id));
        }
        iced::window::latest().and_then(|id| {
            Task::batch([
                iced::window::minimize(id, false),
                iced::window::gain_focus(id),
            ])
        })
    }

    /// DE007: hide first so the user never sees the white window background
    /// DWM paints once the wgpu surface is torn down, then exit.
    pub(super) fn quit_app(&self) -> Task<Message> {
        iced::window::latest()
            .and_then(|id| iced::window::set_mode::<Message>(id, iced::window::Mode::Hidden))
            .chain(iced::exit())
    }

    /// Hides the window (OPS-7: no longer closes it). Closing dropped the
    /// renderer and saved RAM, but reopening rebuilt it, which took about a
    /// second; the owner prefers an instant tray click. Background mode
    /// (MEM-2) then trims the hidden window's memory.
    pub(super) fn hide_to_tray(&mut self) -> Task<Message> {
        self.window_hidden = true;
        let hide = iced::window::latest()
            .and_then(|id| iced::window::set_mode::<Message>(id, iced::window::Mode::Hidden));
        Task::batch([hide, self.schedule_background()])
    }

    /// The window's X, Alt+F4 or the caption Close button.
    pub(super) fn close_requested(&mut self) -> Task<Message> {
        use dayflow_core::CloseBehavior;
        let background_possible = self.tray_ok && self.config.notify.enabled;
        let Screen::Main(m) = &self.screen else {
            return self.quit_app();
        };
        if !background_possible {
            return self.quit_app();
        }
        if m.modal.is_some() {
            return Task::none();
        }
        match self.config.notify.close_behavior {
            CloseBehavior::Quit => self.quit_app(),
            CloseBehavior::Background => self.hide_to_tray(),
            CloseBehavior::Ask => self.open_modal(super::edit::Modal::CloseAsk),
        }
    }

    /// The answer of the first-close dialog (remembered in the config).
    pub(super) fn close_answered(&mut self, background: bool) -> Task<Message> {
        use dayflow_core::CloseBehavior;
        self.config.notify.close_behavior = if background {
            CloseBehavior::Background
        } else {
            CloseBehavior::Quit
        };
        let save = self.save_config();
        let next = if background {
            self.hide_to_tray()
        } else {
            self.quit_app()
        };
        Task::batch([save, next])
    }

    pub(super) fn tray_command(&mut self, cmd: TrayCmd) -> Task<Message> {
        match cmd {
            TrayCmd::Open => self.focus_window(),
            TrayCmd::Pause => {
                self.notify.paused_until = Some(Utc::now() + TimeDelta::hours(1));
                tracing::info!("notify: paused for one hour from the tray");
                Task::none()
            }
            TrayCmd::Quit => self.quit_app(),
        }
    }
}
