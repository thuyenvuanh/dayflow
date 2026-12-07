//! Application state and the Elm-style update loop.

use std::path::PathBuf;
use std::time::Duration;

use chrono::{NaiveDate, Utc};
use chrono_tz::Tz;
use dayflow_caldav::{
    CalDavClient, Credentials, REFRESH_INTERVAL, SyncState, SyncStatus, TimeRange,
};
use dayflow_core::layout::{self, WeekLayout};
use dayflow_core::view::{self, ViewKind};
use dayflow_core::{AppConfig, ServerConfig};
use iced::keyboard::{self, Key, key::Named};
use iced::widget::{column, container, scrollable};
use iced::{Element, Fill, Subscription, Task, Theme};
use url::Url;

use crate::display::{self, DisplayEvent};
use crate::localtz::{self, LocalZone};
use crate::secrets::{self, SecretStore, account_key};
use crate::sync_driver::{self, SyncEvent};
use crate::ui::kit::{self, Mode, metrics};
use crate::ui::setup::{self, SetupState};

#[derive(Debug, Clone)]
pub enum Message {
    Setup(setup::Msg),
    Sync(SyncEvent),
    Prev,
    Next,
    Today,
    SetView(ViewKind),
    /// Manual refresh (button, Ctrl+R, banner).
    Refresh,
    /// Periodic refresh tick.
    AutoRefresh,
    /// Once a minute: "now" line and the date.
    Minute,
    /// Animation frame for spinners.
    Frame,
    ToggleCalendar(Url),
    OpenSettings,
    Tab(bool),
    Activate,
    Escape,
}

pub enum Screen {
    Setup(Box<SetupState>),
    Main(Box<MainState>),
}

pub struct MainState {
    pub client: CalDavClient,
    pub sync: SyncState,
    pub anchor: NaiveDate,
    pub events: Vec<DisplayEvent>,
    pub days: Vec<NaiveDate>,
    pub layout: WeekLayout<usize>,
}

pub struct Dayflow {
    pub config: AppConfig,
    config_path: Option<PathBuf>,
    secrets: Option<Box<dyn SecretStore>>,
    pub zone: LocalZone,
    pub today: NaiveDate,
    mode: Mode,
    pub screen: Screen,
    pub spinner: kit::spinner::SpinnerClock,
}

impl Dayflow {
    pub fn new() -> (Self, Task<Message>) {
        let config_path = AppConfig::default_path()
            .map_err(|e| tracing::warn!("no config path: {e}"))
            .ok();
        let config = config_path
            .as_ref()
            .map(|p| {
                AppConfig::load(p).unwrap_or_else(|e| {
                    tracing::warn!("using default config: {e}");
                    AppConfig::default()
                })
            })
            .unwrap_or_default();
        let secrets = secrets::default_store()
            .map_err(|e| tracing::warn!("{e}"))
            .ok();
        let zone = localtz::detect(config.ui.timezone.as_deref());
        let today = today_in(&zone.tz);

        let mut app = Self {
            config,
            config_path,
            secrets,
            zone,
            today,
            mode: Mode::Light,
            screen: Screen::Setup(Box::new(SetupState::new(None, false, None))),
            spinner: kit::spinner::SpinnerClock::new(),
        };
        let task = app.enter_initial_screen();
        (app, task)
    }

    /// Main when both the server and its password are known, otherwise Setup.
    fn enter_initial_screen(&mut self) -> Task<Message> {
        let Some(server) = self.config.server.clone() else {
            return Task::none();
        };
        let password = match &self.secrets {
            Some(store) => secrets::load_password(store.as_ref(), &server),
            None => Ok(None),
        };
        match password {
            Ok(Some(pw)) => self.enter_main(&server, pw),
            Ok(None) => self.show_setup(Some(&server), false, None),
            Err(e) => {
                tracing::warn!("cannot read the saved password: {e}");
                self.show_setup(
                    Some(&server),
                    false,
                    Some("Không đọc được mật khẩu đã lưu".into()),
                )
            }
        }
    }

    fn show_setup(
        &mut self,
        server: Option<&ServerConfig>,
        can_cancel: bool,
        notice: Option<String>,
    ) -> Task<Message> {
        self.screen = Screen::Setup(Box::new(SetupState::new(server, can_cancel, notice)));
        Task::none()
    }

    fn enter_main(&mut self, server: &ServerConfig, password: String) -> Task<Message> {
        let client = match CalDavClient::new(
            server.url.clone(),
            Credentials {
                username: server.username.clone(),
                password,
            },
        ) {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!("cannot build the client: {e}");
                return self.show_setup(Some(server), false, Some(e.to_string()));
            }
        };
        let anchor = self.today;
        let days = view::visible_days(self.config.ui.view, anchor);
        let range = time_range(&days, &self.zone.tz);
        let mut sync = SyncState::new(range);
        let actions = sync.start();
        let task = sync_driver::run(actions, &client, Message::Sync);
        self.screen = Screen::Main(Box::new(MainState {
            client,
            sync,
            anchor,
            events: Vec::new(),
            days,
            layout: layout::layout(&[], &[]),
        }));
        task
    }

    pub fn title(&self) -> String {
        "Dayflow".into()
    }

    pub fn theme(&self) -> Theme {
        kit::theme(self.mode)
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let keys = keyboard::listen().filter_map(|event| match event {
            keyboard::Event::KeyPressed { key, modifiers, .. } => match key.as_ref() {
                Key::Named(Named::Tab) => Some(Message::Tab(modifiers.shift())),
                Key::Named(Named::Enter | Named::Space) => Some(Message::Activate),
                Key::Named(Named::Escape) => Some(Message::Escape),
                Key::Named(Named::ArrowLeft) if !modifiers.command() => Some(Message::Prev),
                Key::Named(Named::ArrowRight) if !modifiers.command() => Some(Message::Next),
                Key::Character("t") => Some(Message::Today),
                Key::Character("d") => Some(Message::SetView(ViewKind::Day)),
                Key::Character("w") => Some(Message::SetView(ViewKind::Week)),
                Key::Character("r") if modifiers.command() => Some(Message::Refresh),
                _ => None,
            },
            _ => None,
        });
        let mut subs = vec![keys];
        if let Screen::Main(m) = &self.screen {
            if m.sync.status != SyncStatus::AuthFailed {
                subs.push(iced::time::every(REFRESH_INTERVAL).map(|_| Message::AutoRefresh));
            }
            subs.push(iced::time::every(Duration::from_secs(60)).map(|_| Message::Minute));
        }
        if self.is_busy() {
            subs.push(iced::time::every(Duration::from_millis(50)).map(|_| Message::Frame));
        }
        Subscription::batch(subs)
    }

    /// Something is spinning.
    pub fn is_busy(&self) -> bool {
        match &self.screen {
            Screen::Setup(s) => s.is_checking(),
            Screen::Main(m) => {
                matches!(m.sync.status, SyncStatus::Connecting | SyncStatus::Loading)
            }
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Setup(msg) => return self.update_setup(msg),
            Message::Sync(ev) => return self.update_sync(ev),
            Message::Prev | Message::Next => {
                let forward = matches!(message, Message::Next);
                if let Screen::Main(m) = &mut self.screen {
                    m.anchor = view::step(self.config.ui.view, m.anchor, forward);
                    return self.after_navigation();
                }
            }
            Message::Today => {
                self.today = today_in(&self.zone.tz);
                if let Screen::Main(m) = &mut self.screen {
                    m.anchor = self.today;
                    return self.after_navigation();
                }
            }
            Message::SetView(v) => {
                if matches!(self.screen, Screen::Main(_)) && self.config.ui.view != v {
                    self.config.ui.view = v;
                    let save = self.save_config();
                    return Task::batch([self.after_navigation(), save]);
                }
            }
            Message::Refresh | Message::AutoRefresh => {
                let manual = matches!(message, Message::Refresh);
                if let Screen::Main(m) = &mut self.screen {
                    let actions = m.sync.refresh(manual);
                    return sync_driver::run(actions, &m.client, Message::Sync);
                }
            }
            Message::Minute => self.today = today_in(&self.zone.tz),
            Message::Frame => {}
            Message::ToggleCalendar(url) => {
                let hidden = &mut self.config.ui.hidden_calendars;
                match hidden.iter().position(|u| *u == url) {
                    Some(i) => {
                        hidden.remove(i);
                    }
                    None => hidden.push(url),
                }
                self.rebuild();
                return self.save_config();
            }
            Message::OpenSettings => {
                let server = self.config.server.clone();
                return self.show_setup(server.as_ref(), true, None);
            }
            Message::Tab(back) => {
                if let Screen::Setup(s) = &mut self.screen {
                    let id = if back { s.focus.prev() } else { s.focus.next() };
                    // Focusing an id that is not a text field blurs the fields.
                    let field = match id {
                        Some("url") => "setup-url",
                        Some("user") => "setup-user",
                        Some("pass") => "setup-pass",
                        _ => "setup-none",
                    };
                    return iced::widget::operation::focus(field);
                }
            }
            Message::Activate => {
                if let Screen::Setup(s) = &self.screen {
                    let msg = match s.focus.current().filter(|id| s.focus.ring(id)) {
                        Some("eye") => Some(setup::Msg::ToggleShow),
                        Some("check") => Some(setup::Msg::Check),
                        Some("continue") => Some(setup::Msg::Continue),
                        Some("cancel") => Some(setup::Msg::Cancel),
                        _ => None,
                    };
                    if let Some(msg) = msg {
                        return self.update_setup(msg);
                    }
                }
            }
            Message::Escape => {
                if let Screen::Setup(s) = &mut self.screen {
                    if s.can_cancel {
                        return self.update_setup(setup::Msg::Cancel);
                    }
                    s.focus.clear();
                }
            }
        }
        Task::none()
    }

    fn update_setup(&mut self, msg: setup::Msg) -> Task<Message> {
        let Screen::Setup(state) = &mut self.screen else {
            return Task::none();
        };
        match state.update(msg) {
            setup::Action::None => Task::none(),
            setup::Action::Check {
                attempt,
                server,
                password,
            } => Task::perform(setup::check_connection(server, password), move |r| {
                Message::Setup(setup::Msg::Checked(attempt, r))
            }),
            setup::Action::Cancel => {
                // Back to the running Main screen: rebuild it from the stored credentials.
                self.enter_initial_screen()
            }
            setup::Action::Finish(out) => self.finish_setup(out),
        }
    }

    fn finish_setup(&mut self, out: setup::Outcome) -> Task<Message> {
        let Some(store) = &self.secrets else {
            return self.show_setup(
                Some(&out.server),
                false,
                Some("Không truy cập được kho mật khẩu của Windows".into()),
            );
        };
        if let Err(e) = store.set(&account_key(&out.server), &out.password) {
            tracing::warn!("cannot save the password: {e}");
            return self.show_setup(
                Some(&out.server),
                false,
                Some("Không lưu được mật khẩu vào Windows Credential Manager".into()),
            );
        }
        // Changing account removes the old password (CFG-2).
        if let Some(old) = &self.config.server
            && account_key(old) != account_key(&out.server)
            && let Err(e) = store.delete(&account_key(old))
        {
            tracing::warn!("cannot delete the old password: {e}");
        }
        self.config.server = Some(out.server.clone());
        self.config.ui.hidden_calendars = out.hidden;
        let save = self.save_config();
        let enter = self.enter_main(&out.server, out.password);
        Task::batch([save, enter])
    }

    fn update_sync(&mut self, ev: SyncEvent) -> Task<Message> {
        let Screen::Main(m) = &mut self.screen else {
            return Task::none();
        };
        let now = Utc::now();
        let actions = match ev {
            SyncEvent::Discovered { generation, result } => match result {
                Ok(d) => m.sync.on_discovered((*d).clone(), generation, now),
                Err(e) => {
                    m.sync.on_error(None, generation, &e, now);
                    Vec::new()
                }
            },
            SyncEvent::Calendars { generation, result } => match result {
                Ok(c) => m.sync.on_calendars(c, generation, now),
                Err(e) => {
                    m.sync.on_error(None, generation, &e, now);
                    Vec::new()
                }
            },
            SyncEvent::Events {
                generation,
                calendar,
                range,
                result,
            } => {
                match result {
                    Ok(r) => {
                        for s in &r.skipped {
                            tracing::warn!(
                                "skipped {}: {}",
                                dayflow_core::redact_url(&s.href),
                                s.reason
                            );
                        }
                        m.sync
                            .on_events(&calendar, range, generation, r.resources.clone(), now);
                    }
                    Err(e) => m.sync.on_error(Some(&calendar), generation, &e, now),
                }
                Vec::new()
            }
        };
        let task = sync_driver::run(actions, &m.client, Message::Sync);
        self.rebuild();
        task
    }

    /// The anchor or view changed: new range for sync, new layout.
    fn after_navigation(&mut self) -> Task<Message> {
        let tz = self.zone.tz;
        let view = self.config.ui.view;
        let Screen::Main(m) = &mut self.screen else {
            return Task::none();
        };
        m.days = view::visible_days(view, m.anchor);
        let actions = m.sync.set_view(time_range(&m.days, &tz));
        let task = sync_driver::run(actions, &m.client, Message::Sync);
        self.rebuild();
        task
    }

    /// Recompute occurrences and layout from the cache (cheap: a few hundred events).
    fn rebuild(&mut self) {
        let tz = self.zone.tz;
        let hidden = self.config.ui.hidden_calendars.clone();
        let Screen::Main(m) = &mut self.screen else {
            return;
        };
        let Some(range) = view::utc_range(&m.days, &tz) else {
            return;
        };
        m.events = display::build(m.sync.resources(), &hidden, range, &tz);
        let items: Vec<_> = m
            .events
            .iter()
            .enumerate()
            .map(|(i, e)| e.layout_item(i))
            .collect();
        m.layout = layout::layout(&items, &m.days);
    }

    /// Writes `config.toml` off the UI thread; failures are logged only.
    fn save_config(&self) -> Task<Message> {
        let Some(path) = self.config_path.clone() else {
            return Task::none();
        };
        let mut config = self.config.clone();
        // Forget hidden calendars that no longer exist on the server.
        if let Screen::Main(m) = &self.screen
            && !m.sync.calendars.is_empty()
        {
            config
                .ui
                .hidden_calendars
                .retain(|u| m.sync.calendars.iter().any(|c| &c.url == u));
        }
        Task::future(async move {
            let result = tokio::task::spawn_blocking(move || config.save(&path)).await;
            match result {
                Ok(Ok(())) => {}
                Ok(Err(e)) => tracing::warn!("cannot write the config: {e}"),
                Err(e) => tracing::warn!("config writer failed: {e}"),
            }
        })
        .discard()
    }

    pub fn view(&self) -> Element<'_, Message> {
        match &self.screen {
            Screen::Setup(s) => s.view().map(Message::Setup),
            Screen::Main(m) => self.view_main(m),
        }
    }

    /// Temporary data check (PR A): one text line per occurrence.
    fn view_main<'a>(&'a self, m: &'a MainState) -> Element<'a, Message> {
        use crate::ui::kit::typography as ty;
        let mut list = column![
            ty::title_medium(format!("{:?}", m.sync.status)),
            ty::small(format!("{} occurrences · {}", m.events.len(), self.zone.tz)),
        ]
        .spacing(metrics::SPACE_2);
        for e in &m.events {
            list = list.push(ty::body(format!(
                "{} · {}{}",
                e.start.format("%a %d/%m %H:%M"),
                e.data.summary,
                e.data
                    .travel_time
                    .map(|t| format!(" (travel {} min)", t.num_minutes()))
                    .unwrap_or_default()
            )));
        }
        container(scrollable(list))
            .padding(metrics::SPACE_6)
            .width(Fill)
            .height(Fill)
            .style(kit::surface::page)
            .into()
    }
}

fn today_in(tz: &Tz) -> NaiveDate {
    Utc::now().with_timezone(tz).date_naive()
}

fn time_range(days: &[NaiveDate], tz: &Tz) -> TimeRange {
    let (s, e) = view::utc_range(days, tz).unwrap_or_else(|| {
        let now = Utc::now();
        (now, now + chrono::TimeDelta::days(1))
    });
    TimeRange::new(s, e)
}
