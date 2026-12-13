//! P1-NOTIF in the app: fetch upcoming events, tick, toast click.

use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};
use dayflow_caldav::TimeRange;
use dayflow_core::EventResource;
use iced::Task;
use iced::futures::{Stream, StreamExt};

use super::{Dayflow, Message, Screen};
use crate::notify::{self, Click};

/// How far ahead reminders look (alarms set up to a week before).
const AHEAD: TimeDelta = TimeDelta::days(9);
const BEHIND: TimeDelta = TimeDelta::days(1);

/// Result of one fetch of the upcoming events (all calendars).
pub type Fetched = Result<Arc<Vec<EventResource>>, String>;

/// Subscription: toast clicks arrive as messages.
pub fn clicks() -> impl Stream<Item = Message> {
    match notify::take_click_receiver() {
        Some(rx) => rx.map(Message::NotificationClicked).boxed(),
        None => iced::futures::stream::pending().boxed(),
    }
}

impl Dayflow {
    /// Every 15 seconds: refetch when due, then show what is due.
    pub(super) fn notify_tick(&mut self) -> Task<Message> {
        if !self.config.notify.enabled {
            return Task::none();
        }
        let now = Utc::now();
        let hidden = self.config.ui.hidden_calendars.clone();
        let Screen::Main(m) = &mut self.screen else {
            return Task::none();
        };
        let fetch = if !m.sync.calendars.is_empty()
            && self
                .notify
                .wants_fetch(now, m.sync.generation(), TimeDelta::minutes(5))
        {
            self.notify.fetching = true;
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
        fetch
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
            }
            Err(e) => {
                tracing::warn!("notify: cannot fetch upcoming events: {e}");
                self.notify.fetching = false;
                // Try again in about a minute, not in 15 seconds.
                self.notify.last_fetch = Some(now - TimeDelta::minutes(4));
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

    fn focus_window(&self) -> Task<Message> {
        iced::window::latest().and_then(|id| {
            Task::batch([
                iced::window::minimize(id, false),
                iced::window::gain_focus(id),
            ])
        })
    }
}
