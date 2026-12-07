//! Application state and the Elm-style update loop.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use chrono::{NaiveDate, Timelike, Utc};
use chrono_tz::Tz;
use dayflow_caldav::{
    CalDavClient, Credentials, REFRESH_INTERVAL, SyncState, SyncStatus, TimeRange,
};
use dayflow_core::layout::{self, WeekLayout};
use dayflow_core::view::{self, ViewKind};
use dayflow_core::{AppConfig, OccKey, ServerConfig};
use iced::keyboard::{self, Key, key::Named};
use iced::widget::{canvas, column, container, row, scrollable, stack};
use iced::{Color, Element, Fill, Rectangle, Subscription, Task, Theme};
use url::Url;

use crate::display::{self, DisplayEvent};
use crate::localtz::{self, LocalZone};
use crate::secrets::{self, SecretStore, account_key};
use crate::sync_driver::{self, SyncEvent};
use crate::ui::grid::{self, GridData, GridMsg};
use crate::ui::kit::calendar::resolve_color;
use crate::ui::kit::focus::FocusChain;
use crate::ui::kit::{self, Mode, metrics};
use crate::ui::setup::{self, SetupState};
use crate::ui::{event_popover, shell};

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
    Grid(GridMsg),
    Resized(iced::Size),
    Scrolled(f32),
    Tab(bool),
    Activate,
    Escape,
}

/// Tab stops of the main screen, in order (PRP: sidebar -> gear -> header).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusStop {
    Gear,
    Prev,
    Today,
    Next,
    Day,
    Week,
    Refresh,
}

impl FocusStop {
    pub const ALL: [FocusStop; 7] = [
        FocusStop::Gear,
        FocusStop::Prev,
        FocusStop::Today,
        FocusStop::Next,
        FocusStop::Day,
        FocusStop::Week,
        FocusStop::Refresh,
    ];

    pub fn id(self) -> &'static str {
        match self {
            FocusStop::Gear => "gear",
            FocusStop::Prev => "prev",
            FocusStop::Today => "today",
            FocusStop::Next => "next",
            FocusStop::Day => "day",
            FocusStop::Week => "week",
            FocusStop::Refresh => "refresh",
        }
    }

    fn message(self) -> Message {
        match self {
            FocusStop::Gear => Message::OpenSettings,
            FocusStop::Prev => Message::Prev,
            FocusStop::Today => Message::Today,
            FocusStop::Next => Message::Next,
            FocusStop::Day => Message::SetView(ViewKind::Day),
            FocusStop::Week => Message::SetView(ViewKind::Week),
            FocusStop::Refresh => Message::Refresh,
        }
    }
}

const SCROLL_ID: &str = "grid-scroll";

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
    pub colors: HashMap<Url, Color>,
    pub selected: Option<OccKey>,
    /// Window-space rectangle of the selected chip while its popover is open.
    pub popover: Option<Rectangle>,
    /// All-day strip expanded past three rows ("+N").
    pub expanded: bool,
    /// The initial scroll was applied (the grid does not exist yet when Main is created).
    scrolled: bool,
    pub scroll_y: f32,
    pub cache: canvas::Cache,
    pub focus: FocusChain,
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
    pub tz_label: String,
    window: iced::Size,
    /// The Main screen kept while Setup is open from the gear, so Cancel restores it as it was.
    suspended: Option<Box<MainState>>,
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
            screen: Screen::Setup(Box::new(SetupState::new(None, false, None, Vec::new()))),
            suspended: None,
            spinner: kit::spinner::SpinnerClock::new(),
            tz_label: String::new(),
            window: iced::Size::new(1200.0, 800.0),
        };
        app.tz_label = app.compute_tz_label();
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
        self.suspended = None;
        let hidden = self.config.ui.hidden_calendars.clone();
        self.screen = Screen::Setup(Box::new(SetupState::new(
            server, can_cancel, notice, hidden,
        )));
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
            colors: HashMap::new(),
            selected: None,
            popover: None,
            expanded: false,
            scrolled: false,
            scroll_y: 0.0,
            cache: canvas::Cache::new(),
            focus: FocusChain::new(&FocusStop::ALL.map(FocusStop::id)),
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
                Key::Character(c) if modifiers.command() && c.eq_ignore_ascii_case("r") => {
                    Some(Message::Refresh)
                }
                // Plain letters only: Ctrl+D etc. belong to later features.
                Key::Character(c) if !modifiers.command() && !modifiers.alt() => {
                    match c.to_ascii_lowercase().as_str() {
                        "t" => Some(Message::Today),
                        "d" => Some(Message::SetView(ViewKind::Day)),
                        "w" => Some(Message::SetView(ViewKind::Week)),
                        _ => None,
                    }
                }
                _ => None,
            },
            _ => None,
        });
        let mut subs = vec![
            keys,
            iced::window::resize_events().map(|(_, size)| Message::Resized(size)),
        ];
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
                    let nav = self.after_navigation();
                    return Task::batch([nav, self.scroll_to_default()]);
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
                let hidden = self.config.ui.hidden_calendars.clone();
                let setup = Screen::Setup(Box::new(SetupState::new(
                    server.as_ref(),
                    true,
                    None,
                    hidden,
                )));
                if let Screen::Main(m) = std::mem::replace(&mut self.screen, setup) {
                    self.suspended = Some(m);
                }
            }
            Message::Grid(msg) => {
                if let Screen::Main(m) = &mut self.screen {
                    match msg {
                        GridMsg::Select(Some((i, rect))) => {
                            if let Some(e) = m.events.get(i) {
                                m.selected = Some(e.key.clone());
                                m.popover = Some(rect);
                            }
                        }
                        GridMsg::Select(None) => {
                            m.selected = None;
                            m.popover = None;
                        }
                        GridMsg::ExpandAllDay => m.expanded = true,
                        GridMsg::CollapseAllDay => m.expanded = false,
                    }
                }
            }
            Message::Resized(size) => self.window = size,
            Message::Scrolled(y) => {
                if let Screen::Main(m) = &mut self.screen {
                    // The popover is anchored in window space: it would stay behind.
                    if (m.scroll_y - y).abs() > 0.5 && m.popover.is_some() {
                        m.popover = None;
                        m.selected = None;
                    }
                    m.scroll_y = y;
                }
            }
            Message::Tab(back) => {
                if let Screen::Main(m) = &mut self.screen {
                    if back {
                        m.focus.prev();
                    } else {
                        m.focus.next();
                    }
                }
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
                if let Screen::Main(m) = &self.screen
                    && let Some(stop) = FocusStop::ALL.into_iter().find(|s| m.focus.ring(s.id()))
                {
                    let task = self.update(stop.message());
                    if let Screen::Main(m) = &mut self.screen {
                        m.focus.refocus_visible(stop.id());
                    }
                    return task;
                }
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
                if let Screen::Main(m) = &mut self.screen {
                    if m.popover.is_some() {
                        m.popover = None;
                        m.selected = None;
                    } else {
                        m.focus.clear();
                    }
                }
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
            setup::Action::Cancel => match self.suspended.take() {
                Some(mut m) => {
                    // Same week, same cache; just catch up on what changed meanwhile.
                    let actions = m.sync.refresh(false);
                    let task = sync_driver::run(actions, &m.client, Message::Sync);
                    self.screen = Screen::Main(m);
                    self.rebuild();
                    task
                }
                None => self.enter_initial_screen(),
            },
            setup::Action::Finish(out) => self.finish_setup(out),
        }
    }

    fn finish_setup(&mut self, out: setup::Outcome) -> Task<Message> {
        self.suspended = None;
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
        let first = !std::mem::replace(&mut m.scrolled, true);
        self.rebuild();
        if first {
            return Task::batch([task, self.scroll_to_default()]);
        }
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
        m.popover = None;
        m.selected = None;
        m.expanded = false;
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
        m.colors = m
            .sync
            .calendars
            .iter()
            .map(|c| {
                (
                    c.url.clone(),
                    resolve_color(c.color.as_deref(), c.url.as_str()),
                )
            })
            .collect();
        if let Some(key) = &m.selected
            && !m.events.iter().any(|e| &e.key == key)
        {
            m.selected = None;
            m.popover = None;
        }
        m.cache.clear();
    }

    /// 08:00 at the top, or one hour before "now" when it is already past 17:00 (PRP Q3).
    fn scroll_to_default(&self) -> Task<Message> {
        let now = Utc::now().with_timezone(&self.zone.tz);
        let hour = now.hour();
        let top_hour = if hour > 17 { hour - 1 } else { 8 };
        iced::widget::operation::scroll_to(
            SCROLL_ID,
            iced::widget::scrollable::AbsoluteOffset {
                x: None,
                y: Some(top_hour as f32 * metrics::grid::HOUR_HEIGHT),
            },
        )
    }

    pub fn main_ring(&self, stop: FocusStop) -> bool {
        match &self.screen {
            Screen::Main(m) => m.focus.ring(stop.id()),
            Screen::Setup(_) => false,
        }
    }

    fn compute_tz_label(&self) -> String {
        if self.zone.fallback {
            "UTC".into()
        } else {
            view::utc_offset_label(&self.zone.tz, Utc::now())
        }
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

    fn view_main<'a>(&'a self, m: &'a MainState) -> Element<'a, Message> {
        use crate::ui::kit::typography as ty;
        let now = Utc::now().with_timezone(&self.zone.tz).naive_local();
        let data = GridData {
            events: &m.events,
            layout: &m.layout,
            days: &m.days,
            colors: &m.colors,
            today: self.today,
            now,
            selected: m.selected.as_ref(),
            tz_label: &self.tz_label,
            expanded: m.expanded,
            viewport_h: self.window.height,
            scroll_y: m.scroll_y,
        };
        let body = scrollable(grid::body(data, &m.cache).map(Message::Grid))
            .id(SCROLL_ID)
            .on_scroll(|v| Message::Scrolled(v.absolute_offset().y))
            .height(Fill);

        let loading = matches!(m.sync.status, SyncStatus::Connecting | SyncStatus::Loading);
        let overlay: Option<Element<'a, Message>> = if !m.events.is_empty() {
            None
        } else if loading {
            Some(
                row![
                    kit::spinner::spinner(self.spinner.angle(std::time::Instant::now()), 16.0),
                    ty::body("Đang tải lịch…").style(kit::surface::muted),
                ]
                .spacing(metrics::SPACE_2)
                .align_y(iced::Center)
                .into(),
            )
        } else if matches!(m.sync.status, SyncStatus::Synced { .. }) {
            let (title, desc) = match self.config.ui.view {
                ViewKind::Week => ("Tuần này chưa có gì", "Không có event nào trong tuần này."),
                ViewKind::Day => ("Ngày này chưa có gì", "Không có event nào trong ngày này."),
            };
            Some(kit::blankslate::blankslate::<Message>(
                kit::icon::Icon::Calendar,
                title,
                desc,
                None,
            ))
        } else {
            None
        };
        // Always a stack: a changing tree shape would reset the scroll offset.
        let body: Element<'a, Message> = stack![
            body,
            container(overlay.unwrap_or_else(|| iced::widget::space().into())).center(Fill)
        ]
        .into();

        let mut main = column![shell::header(self, m)];
        if let Some(b) = shell::status_banner(self, m) {
            main = main.push(b);
        }
        let main = main
            .push(grid::header(data).map(Message::Grid))
            .push(body)
            .width(Fill)
            .height(Fill);

        let base: Element<'a, Message> =
            container(row![shell::sidebar(self, m), main].height(Fill))
                .style(kit::surface::page)
                .into();

        // Same two-child stack with and without a popover, so scroll state survives.
        let popup = match (&m.selected, m.popover) {
            (Some(key), Some(anchor)) => m.events.iter().find(|e| &e.key == key).map(|ev| {
                let cal = m.sync.calendars.iter().find(|c| c.url == ev.calendar);
                let color = m
                    .colors
                    .get(&ev.calendar)
                    .copied()
                    .unwrap_or_else(|| resolve_color(None, ev.calendar.as_str()));
                let (content, size) = event_popover::view::<Message>(ev, cal, color);
                (content, anchor, size)
            }),
            _ => None,
        };
        match popup {
            Some((content, anchor, size)) => {
                kit::popover::popover(base, content, anchor, size, self.window)
            }
            None => stack![base, iced::widget::space()].into(),
        }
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
