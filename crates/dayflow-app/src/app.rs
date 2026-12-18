//! Application state and the Elm-style update loop.

mod drag;
mod edit;
pub mod mini_month;
mod notify;
pub mod plan;
pub mod settings;
mod sidebar;
pub mod todo;
pub mod window_state;

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use chrono::{NaiveDate, NaiveDateTime, Timelike, Utc};
use chrono_tz::Tz;
use dayflow_caldav::{
    CalDavClient, Credentials, REFRESH_INTERVAL, SaveError, SaveOp, Saved, SyncState, SyncStatus,
    TimeRange,
};
use dayflow_core::layout::{self, WeekLayout};
use dayflow_core::view::{self, ViewKind};
use dayflow_core::{AppConfig, EventResource, OccKey, ServerConfig};
use iced::keyboard::{self, Key, key::Named};
use iced::widget::{canvas, column, container, row, scrollable, stack};
use iced::{Color, Element, Fill, Rectangle, Subscription, Task, Theme};
use url::Url;

use crate::display::{self, DisplayEvent};
use crate::localtz::{self, LocalZone};
use crate::notify::{FiredSet, Notifier, NotifyEngine};
use crate::secrets::{self, SecretStore, account_key};
use crate::sync_driver::{self, SyncEvent};
use crate::ui::form::{self as form_ui, FormState};
use crate::ui::grid::interaction::{Gesture, GridPoint};
use crate::ui::grid::{self, GridData, GridMsg};
use crate::ui::kit::calendar::resolve_color;
use crate::ui::kit::focus::FocusChain;
use crate::ui::kit::notice::Notices;
use crate::ui::kit::{self, Mode, metrics};
use crate::ui::setup::{self, SetupState};
use crate::ui::{dialogs, event_popover, shell};
use crate::write_driver::Writes;
use dayflow_core::ThemePref;

pub use edit::{Modal, ModalMsg, write_blocker};
pub use mini_month::{MiniMsg, MiniState};
pub use plan::{PlanMsg, PlanState, plan_days};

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
    /// The gear in the sidebar: open (or close) the Settings dialog (UI-11).
    OpenSettings,
    /// `Ctrl+,`: same, with the focus ring on the section list.
    SettingsShortcut,
    /// UI-11: something inside the Settings dialog.
    Settings(settings::Msg),
    /// P1-DARK: Windows reported its colour mode (at start and on change).
    SystemTheme(iced::theme::Mode),
    /// P1-DARK: the user picked a mode in the sidebar menu.
    SetTheme(ThemePref),
    /// P1-DARK: open/close the mode menu in the sidebar.
    ThemeMenu,
    /// UI-10: the sidebar edge was pressed / the cursor moved (window x) / released / double-clicked.
    SidebarDragStart,
    SidebarDragMove(f32),
    SidebarDragEnd,
    SidebarReset,
    /// UI-12: the sidebar's mini month.
    Mini(MiniMsg),
    Grid(GridMsg),
    Resized(iced::Size),
    /// UI-9: a caption button.
    Caption(kit::window_controls::Action),
    /// UI-9: press on the header / sidebar top (drag the window).
    WindowDrag,
    /// UI-9: press on a resize handle.
    WindowResize(iced::window::Direction),
    /// The window moved (logical position of its top-left corner).
    Moved(iced::Point),
    /// Answer to [`window_probe`]: maximized, and the position when known.
    WindowProbe(bool, Option<iced::Point>),
    /// Debounce tick: write the remembered window bounds to the config.
    SaveWindowBounds,
    /// UI-9: the window gained / lost focus.
    WindowFocus(bool),
    /// Body scrolled: (offset, viewport height).
    Scrolled(f32, f32),
    /// Alt/Ctrl/Shift changed (Alt+drag copies).
    Modifiers(keyboard::Modifiers),
    /// Animation frame while a drag sits at the top/bottom edge.
    AutoScroll,
    /// `Ctrl+D` / "Nhân bản" in the popover.
    DuplicateSelected,
    Tab(bool),
    Activate,
    /// `Space`: ticks the selected task, else acts like Enter.
    Space,
    Escape,
    /// Arrow keys: (dx, dy).
    Arrow(i64, i64),
    /// PageUp (`false`) / PageDown.
    Page(bool),
    AltDown,
    /// Ctrl+Enter: save the form.
    CtrlEnter,
    /// "Tạo" in the header.
    Create,
    /// "Sửa" / "Xoá" in the popover.
    EditSelected,
    DeleteSelected,
    Form(form_ui::Msg),
    Modal(ModalMsg),
    Saved(u64, Box<Result<Saved, SaveError>>),
    RetryWrite,
    NoticeExpired(u64),
    NoticeHover(bool),
    NoticeDismiss,
    /// Result of a focus lookup for an arrow key (time field steps).
    FocusedArrow(iced::widget::Id, i64),
    FocusedAltDown(iced::widget::Id),
    /// PRP `plan-mode`.
    Plan(PlanMsg),
    /// PRP `todos`: tasks (VTODO).
    Todo(todo::TodoMsg),
    /// P1-NOTIF / PERF-3: the wake-up timer armed for the next alarm (its id).
    NotifyTimer(u64),
    /// P1-NOTIF: the upcoming events were fetched.
    NotifyFetched(notify::Fetched),
    /// P1-NOTIF: the user clicked a toast.
    NotificationClicked(crate::notify::Click),
    /// The window's X / Alt+F4 / caption Close.
    CloseRequested,
    /// A tray menu command.
    Tray(crate::notify::TrayCmd),
    /// The window exists (boot, or reopened from the tray).
    WindowOpened,
    /// OPS-8 / SPL-3: the window drew a frame while the splash was up.
    StartupFrame,
    /// The window was closed (hidden in the tray: the renderer is gone).
    WindowClosed,
    /// OPS-7 / MEM-2: still no window a few seconds after it closed (the id
    /// says which close; a window opened since makes it stale).
    BackgroundIdle(u64),
    /// OPS-7 / MEM-4: a few seconds after a window opened, log the memory.
    LogWindowMemory,
}

/// Tab stops of the main screen, in order (PRP: sidebar -> gear -> header).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusStop {
    /// UI-12 mini month: prev / next month, the day grid, collapse.
    MiniPrev,
    MiniNext,
    MiniGrid,
    MiniToggle,
    /// Sidebar: colour mode menu (P1-DARK).
    Theme,
    Gear,
    Prev,
    Today,
    Next,
    Day,
    Week,
    /// "Lên kế hoạch" (Plan mode).
    PlanOpen,
    Create,
    Refresh,
    /// The time grid: Tab walks the events (PRP Q3).
    Grid,
    /// Plan mode: collapse/expand "Hôm nay".
    PlanToday,
    PlanTomorrow,
    PlanThree,
    PlanDone,
}

impl FocusStop {
    /// Tab order of the week/day view.
    pub const MAIN: [FocusStop; 15] = [
        FocusStop::MiniPrev,
        FocusStop::MiniNext,
        FocusStop::MiniGrid,
        FocusStop::MiniToggle,
        FocusStop::Theme,
        FocusStop::Gear,
        FocusStop::Prev,
        FocusStop::Today,
        FocusStop::Next,
        FocusStop::Day,
        FocusStop::Week,
        FocusStop::PlanOpen,
        FocusStop::Create,
        FocusStop::Refresh,
        FocusStop::Grid,
    ];
    /// Tab order of the week/day view; the mini month's grid is skipped when
    /// it is collapsed (UI-12).
    pub fn main_ids(mini_collapsed: bool) -> Vec<&'static str> {
        FocusStop::MAIN
            .into_iter()
            .filter(|s| !(mini_collapsed && *s == FocusStop::MiniGrid))
            .map(FocusStop::id)
            .collect()
    }
    /// Tab order of Plan mode.
    pub const PLAN: [FocusStop; 5] = [
        FocusStop::PlanToday,
        FocusStop::PlanTomorrow,
        FocusStop::PlanThree,
        FocusStop::PlanDone,
        FocusStop::Grid,
    ];
    pub const ALL: [FocusStop; 19] = [
        FocusStop::MiniPrev,
        FocusStop::MiniNext,
        FocusStop::MiniGrid,
        FocusStop::MiniToggle,
        FocusStop::Theme,
        FocusStop::Gear,
        FocusStop::Prev,
        FocusStop::Today,
        FocusStop::Next,
        FocusStop::Day,
        FocusStop::Week,
        FocusStop::PlanOpen,
        FocusStop::Create,
        FocusStop::Refresh,
        FocusStop::Grid,
        FocusStop::PlanToday,
        FocusStop::PlanTomorrow,
        FocusStop::PlanThree,
        FocusStop::PlanDone,
    ];

    pub fn id(self) -> &'static str {
        match self {
            FocusStop::MiniPrev => "mini-prev",
            FocusStop::MiniNext => "mini-next",
            FocusStop::MiniGrid => "mini-grid",
            FocusStop::MiniToggle => "mini-toggle",
            FocusStop::Theme => "theme",
            FocusStop::Gear => "gear",
            FocusStop::Prev => "prev",
            FocusStop::Today => "today",
            FocusStop::Next => "next",
            FocusStop::Day => "day",
            FocusStop::Week => "week",
            FocusStop::Create => "create",
            FocusStop::Refresh => "refresh",
            FocusStop::Grid => "grid",
            FocusStop::PlanOpen => "plan-open",
            FocusStop::PlanToday => "plan-today",
            FocusStop::PlanTomorrow => "plan-1",
            FocusStop::PlanThree => "plan-3",
            FocusStop::PlanDone => "plan-done",
        }
    }

    fn message(self) -> Message {
        match self {
            FocusStop::MiniPrev => Message::Mini(MiniMsg::Month(false)),
            FocusStop::MiniNext => Message::Mini(MiniMsg::Month(true)),
            FocusStop::MiniGrid => Message::Mini(MiniMsg::Activate),
            FocusStop::MiniToggle => Message::Mini(MiniMsg::Toggle),
            FocusStop::Theme => Message::ThemeMenu,
            FocusStop::Gear => Message::OpenSettings,
            FocusStop::Prev => Message::Prev,
            FocusStop::Today => Message::Today,
            FocusStop::Next => Message::Next,
            FocusStop::Day => Message::SetView(ViewKind::Day),
            FocusStop::Week => Message::SetView(ViewKind::Week),
            FocusStop::Create => Message::Create,
            FocusStop::Refresh => Message::Refresh,
            FocusStop::Grid => Message::EditSelected,
            FocusStop::PlanOpen => Message::Plan(PlanMsg::Toggle),
            FocusStop::PlanToday => Message::Plan(PlanMsg::ToggleToday),
            FocusStop::PlanTomorrow => Message::Plan(PlanMsg::Days(1)),
            FocusStop::PlanThree => Message::Plan(PlanMsg::Days(3)),
            FocusStop::PlanDone => Message::Plan(PlanMsg::Exit),
        }
    }
}

/// Rows of the colour mode menu, top to bottom.
pub const THEME_ROWS: [ThemePref; 3] = [ThemePref::System, ThemePref::Light, ThemePref::Dark];

fn theme_row(pref: ThemePref) -> usize {
    THEME_ROWS.iter().position(|p| *p == pref).unwrap_or(0)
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
    /// Writes in flight and their optimistic layer (CORE-2).
    pub writes: Writes,
    pub form: Option<Box<FormState>>,
    pub modal: Option<Modal>,
    pub notices: Notices<Message>,
    /// "Thử lại" of the last failed write without a form.
    retry: Option<(SaveOp, Option<Box<EventResource>>)>,
    /// M4: the pointer gesture on the grid.
    pub gesture: Gesture,
    /// Last pointer position of the gesture (auto-scroll moves it).
    pub last_point: Option<GridPoint>,
    pub modifiers: keyboard::Modifiers,
    /// Height of the scrolling body (from the scrollable's viewport).
    pub viewport_h: f32,
    /// Per event of `events`: why it cannot be dragged now.
    pub locks: Vec<Option<&'static str>>,
    /// TRV-3: event index -> the event its travel runs into.
    pub warnings: HashMap<usize, usize>,
    /// Range of a create form opened from the grid (drawn while it is open).
    pub pending_create: Option<(NaiveDateTime, NaiveDateTime)>,
    /// Plan mode is open (PRP `plan-mode`).
    pub plan: Option<PlanState>,
    /// P1-DARK: the colour mode menu is open, with this row highlighted (0..3).
    pub theme_menu: Option<usize>,
    /// UI-10: dragging the sidebar edge.
    pub sidebar_drag: Option<sidebar::SidebarDrag>,
    /// UI-11: the Settings dialog is open.
    pub settings: Option<Box<settings::SettingsState>>,
    /// UI-12: month shown in the sidebar and its keyboard cursor.
    pub mini: MiniState,
    /// PRP `todos`: tasks in flight, the task form.
    pub todo: todo::TodoState,
    /// The "Tạo" split menu (Sự kiện / Tác vụ) is open.
    pub create_menu: bool,
}

pub struct Dayflow {
    pub config: AppConfig,
    config_path: Option<PathBuf>,
    secrets: Option<Box<dyn SecretStore>>,
    pub zone: LocalZone,
    pub today: NaiveDate,
    /// What Windows says (P1-DARK); `Light` until the first answer.
    system: Mode,
    pub screen: Screen,
    pub spinner: kit::spinner::SpinnerClock,
    pub tz_label: String,
    window: iced::Size,
    /// UI-9: maximized / focused, for the caption buttons.
    pub win: kit::window_controls::WindowState,
    /// Last known top-left of the window (logical px).
    window_pos: Option<iced::Point>,
    /// Normal (not maximized) bounds to remember, `[ui.window]`.
    bounds: Option<dayflow_core::WindowGeometry>,
    /// `bounds` changed since the last write to the config.
    bounds_dirty: bool,
    /// The Main screen kept while Setup is open from the gear, so Cancel restores it as it was.
    suspended: Option<Box<MainState>>,
    /// PLAN-4: the reminder banner is shown (the local date it fired on).
    pub reminder: Option<NaiveDate>,
    /// Last local date the reminder fired (once a day).
    reminder_day: Option<NaiveDate>,
    /// UI-11: the `Run` registry entry (a fake off Windows).
    autostart: Box<dyn crate::autostart::RunKey>,
    /// P1-NOTIF: upcoming events, shown alarms.
    notify: NotifyEngine,
    notifier: std::sync::Arc<dyn Notifier>,
    /// There is a tray icon, so the window may hide instead of quitting.
    tray_ok: bool,
    /// The window exists (it may be hidden in the tray).
    window_open: bool,
    /// OPS-7: the window is hidden in the tray (kept, with its renderer, so a
    /// tray click shows it at once).
    window_hidden: bool,
    /// OPS-7 / MEM-2: id of the latest close; `BackgroundIdle` with an older id
    /// is ignored.
    background_id: u64,
    /// OPS-7 / MEM-2: background priorities are on (no window).
    in_background: bool,
}

/// Asks the window for its maximized state and position in one go.
fn window_probe() -> Task<Message> {
    iced::window::latest().and_then(|id| {
        iced::window::is_maximized(id).then(move |maximized| {
            iced::window::position(id).map(move |pos| Message::WindowProbe(maximized, pos))
        })
    })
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
            system: Mode::Light,
            screen: Screen::Setup(Box::new(SetupState::new(None, false, None, Vec::new()))),
            suspended: None,
            spinner: kit::spinner::SpinnerClock::new(),
            tz_label: String::new(),
            window: iced::Size::new(1200.0, 800.0),
            win: kit::window_controls::WindowState::default(),
            window_pos: None,
            bounds: None,
            bounds_dirty: false,
            reminder: None,
            reminder_day: None,
            autostart: crate::autostart::system(),
            notify: NotifyEngine::new(FiredSet::load(crate::notify::state_path())),
            notifier: crate::notify::default_notifier(),
            tray_ok: false,
            window_open: true,
            window_hidden: false,
            background_id: 0,
            in_background: false,
        };
        if let Some(r) = app.config.plan.reminder.as_deref()
            && !r.trim().is_empty()
            && dayflow_core::plan::parse_reminder(r).is_none()
        {
            tracing::warn!("ignoring [plan] reminder {r:?}: expected HH:MM");
        }
        app.tray_ok = app.config.notify.enabled
            && app.config.notify.close_behavior != dayflow_core::CloseBehavior::Quit
            && crate::notify::start_tray();
        app.tz_label = app.compute_tz_label();
        app.bounds = app.config.ui.window;
        let task = Task::batch([
            app.enter_initial_screen(),
            iced::system::theme().map(Message::SystemTheme),
            window_probe(),
        ]);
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
            focus: FocusChain::new(&FocusStop::MAIN.map(FocusStop::id)),
            writes: Writes::default(),
            form: None,
            modal: None,
            notices: Notices::default(),
            retry: None,
            gesture: Gesture::Idle,
            last_point: None,
            modifiers: keyboard::Modifiers::default(),
            viewport_h: 0.0,
            locks: Vec::new(),
            warnings: HashMap::new(),
            pending_create: None,
            plan: None,
            theme_menu: None,
            sidebar_drag: None,
            settings: None,
            mini: MiniState::new(anchor, self.today),
            todo: todo::TodoState::default(),
            create_menu: false,
        }));
        if self.config.ui.mini_month_collapsed
            && let Screen::Main(m) = &mut self.screen
        {
            m.focus.set_items(&FocusStop::main_ids(true));
        }
        self.check_reminder();
        task
    }

    pub fn title(&self) -> String {
        "Dayflow".into()
    }

    pub fn theme(&self) -> Theme {
        kit::theme(self.mode())
    }

    /// The colour mode on screen: the user's choice, or Windows' when it is `System`.
    pub fn mode(&self) -> Mode {
        kit::theme::resolve(self.config.ui.theme, self.system)
    }

    /// The canvas cache holds painted colours: redraw after a mode change.
    fn mode_changed(&mut self, before: Mode) {
        if self.mode() != before
            && let Screen::Main(m) = &mut self.screen
        {
            m.cache.clear();
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let keys = keyboard::listen().filter_map(|event| match event {
            keyboard::Event::ModifiersChanged(m) => Some(Message::Modifiers(m)),
            keyboard::Event::KeyPressed { key, modifiers, .. } => match key.as_ref() {
                Key::Named(Named::Delete | Named::Backspace) => Some(Message::DeleteSelected),
                Key::Named(Named::Tab) => Some(Message::Tab(modifiers.shift())),
                Key::Named(Named::Enter) if modifiers.command() => Some(Message::CtrlEnter),
                Key::Named(Named::Space) => Some(Message::Space),
                Key::Named(Named::Enter) => Some(Message::Activate),
                Key::Named(Named::Escape) => Some(Message::Escape),
                Key::Named(Named::F5) => Some(Message::Refresh),
                Key::Named(Named::ArrowDown) if modifiers.alt() => Some(Message::AltDown),
                Key::Named(Named::ArrowLeft) if !modifiers.command() => Some(Message::Arrow(-1, 0)),
                Key::Named(Named::ArrowRight) if !modifiers.command() => Some(Message::Arrow(1, 0)),
                Key::Named(Named::ArrowUp) => Some(Message::Arrow(0, -1)),
                Key::Named(Named::ArrowDown) => Some(Message::Arrow(0, 1)),
                Key::Named(Named::PageUp) => Some(Message::Page(false)),
                Key::Named(Named::PageDown) => Some(Message::Page(true)),
                Key::Character(",") if modifiers.command() => Some(Message::SettingsShortcut),
                Key::Character(c) if modifiers.command() && c.eq_ignore_ascii_case("r") => {
                    Some(Message::Refresh)
                }
                Key::Character(c) if modifiers.command() && c.eq_ignore_ascii_case("d") => {
                    Some(Message::DuplicateSelected)
                }
                // Plain letters only.
                Key::Character(c) if !modifiers.command() && !modifiers.alt() => {
                    match c.to_ascii_lowercase().as_str() {
                        "t" => Some(Message::Today),
                        "d" => Some(Message::SetView(ViewKind::Day)),
                        "w" => Some(Message::SetView(ViewKind::Week)),
                        "n" => Some(Message::Create),
                        "r" => Some(Message::Todo(todo::TodoMsg::Create)),
                        "p" => Some(Message::Plan(PlanMsg::Toggle)),
                        "1" => Some(Message::Plan(PlanMsg::Days(1))),
                        "3" => Some(Message::Plan(PlanMsg::Days(3))),
                        "[" => Some(Message::Plan(PlanMsg::ToggleToday)),
                        _ => None,
                    }
                }
                _ => None,
            },
            _ => None,
        });
        let mut subs = vec![
            keys,
            iced::system::theme_changes().map(Message::SystemTheme),
            iced::window::resize_events().map(|(_, size)| Message::Resized(size)),
            iced::window::events().filter_map(|(_, e)| match e {
                iced::window::Event::Moved(p) => Some(Message::Moved(p)),
                _ => None,
            }),
            iced::event::listen_with(|event, _, _| match event {
                iced::Event::Window(iced::window::Event::Focused) => {
                    Some(Message::WindowFocus(true))
                }
                iced::Event::Window(iced::window::Event::Unfocused) => {
                    Some(Message::WindowFocus(false))
                }
                _ => None,
            }),
        ];
        subs.push(Subscription::run(notify::clicks));
        subs.push(Subscription::run(notify::tray_commands));
        subs.push(iced::window::close_requests().map(|_| Message::CloseRequested));
        subs.push(iced::window::close_events().map(|_| Message::WindowClosed));
        // OPS-8 / SPL-3: frames are reported after they are presented, so the
        // first one after the window opened closes the splash.
        if crate::startup::splash_open() && self.window_open && !self.window_hidden {
            subs.push(iced::window::frames().map(|_| Message::StartupFrame));
        }
        if self.bounds_dirty {
            subs.push(iced::time::every(Duration::from_secs(1)).map(|_| Message::SaveWindowBounds));
        }
        if let Screen::Main(m) = &self.screen {
            if m.sync.status != SyncStatus::AuthFailed {
                subs.push(iced::time::every(REFRESH_INTERVAL).map(|_| Message::AutoRefresh));
            }
            subs.push(iced::time::every(Duration::from_secs(60)).map(|_| Message::Minute));
            if m.autoscroll_dir() != 0 {
                subs.push(iced::window::frames().map(|_| Message::AutoScroll));
            }
            if m.sidebar_drag.is_some() {
                subs.push(iced::event::listen_with(|event, _, _| match event {
                    iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                        Some(Message::SidebarDragMove(position.x))
                    }
                    iced::Event::Mouse(iced::mouse::Event::ButtonReleased(
                        iced::mouse::Button::Left,
                    )) => Some(Message::SidebarDragEnd),
                    _ => None,
                }));
            }
            if m.modal_open() || m.settings.is_some() {
                // A text field swallows Esc (it only blurs); the dialog still closes.
                subs.push(iced::event::listen_with(|event, status, _| match event {
                    iced::Event::Keyboard(keyboard::Event::KeyPressed {
                        key: Key::Named(Named::Escape),
                        ..
                    }) if status == iced::event::Status::Captured => Some(Message::Escape),
                    _ => None,
                }));
            }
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
                    || m.form.as_ref().is_some_and(|f| f.saving)
                    || m.todo.form.as_ref().is_some_and(|f| f.saving)
            }
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        // UI-11: while Settings is open it owns the keyboard and the page does not move.
        if self.settings_open()
            && let Some(task) = self.settings_intercept(&message)
        {
            return task;
        }
        // While the form or a dialog is open, the page behind it does not move.
        if let Screen::Main(m) = &self.screen
            && m.modal_open()
            && matches!(
                message,
                Message::Prev
                    | Message::Next
                    | Message::Today
                    | Message::SetView(_)
                    | Message::Grid(_)
                    | Message::Create
                    | Message::EditSelected
                    | Message::DeleteSelected
                    | Message::DuplicateSelected
                    | Message::OpenSettings
                    | Message::ThemeMenu
                    | Message::ToggleCalendar(_)
                    | Message::Plan(_)
                    | Message::Mini(_)
                    | Message::Todo(todo::TodoMsg::Create | todo::TodoMsg::EditSelected)
                    | Message::Todo(todo::TodoMsg::DeleteSelected | todo::TodoMsg::CreateMenu)
                    | Message::Todo(todo::TodoMsg::Tick(_) | todo::TodoMsg::TickSelected)
                    | Message::Todo(todo::TodoMsg::ToggleCalendar(_))
            )
        {
            return Task::none();
        }
        // Plan mode does not navigate weeks (PRP Y6).
        if let Screen::Main(m) = &self.screen
            && m.plan.is_some()
            && matches!(
                message,
                Message::Prev | Message::Next | Message::Today | Message::SetView(_)
            )
        {
            return Task::none();
        }
        match message {
            Message::Arrow(dx, dy) => {
                if let Screen::Main(m) = &self.screen {
                    if m.modal_open() {
                        return self.form_arrow(dx, dy);
                    }
                    if let Some(row) = m.theme_menu {
                        let next = (row as i64 + dy.signum()).clamp(0, 2) as usize;
                        if let Screen::Main(m) = &mut self.screen {
                            m.theme_menu = Some(next);
                        }
                        return Task::none();
                    }
                    if m.focus.ring("mini-grid") && m.plan.is_none() {
                        return self.update(Message::Mini(MiniMsg::Arrow(dx, dy)));
                    }
                    if dy == 0 {
                        return self.update(if dx < 0 { Message::Prev } else { Message::Next });
                    }
                }
            }
            Message::Page(forward) => {
                if let Screen::Main(m) = &self.screen
                    && m.modal.is_none()
                    && m.form.is_none()
                    && m.plan.is_none()
                    && let Some(id) = ["mini-prev", "mini-next", "mini-grid", "mini-toggle"]
                        .into_iter()
                        .find(|id| m.focus.ring(id))
                {
                    let task = self.update(Message::Mini(MiniMsg::Month(forward)));
                    if let Screen::Main(m) = &mut self.screen {
                        m.focus.refocus_visible(id);
                    }
                    return task;
                }
                if let Screen::Main(m) = &mut self.screen
                    && m.modal.is_none()
                    && let Some(f) = m.form.as_mut()
                {
                    f.page(forward);
                }
            }
            Message::AltDown => {
                if let Screen::Main(m) = &self.screen
                    && m.form.is_some()
                    && m.modal.is_none()
                {
                    return self.form_alt_down();
                }
            }
            Message::CtrlEnter => {
                if let Screen::Main(m) = &self.screen
                    && m.todo.form.is_some()
                    && m.modal.is_none()
                {
                    return self.todo_ctrl_enter().unwrap_or_else(Task::none);
                }
                if let Screen::Main(m) = &self.screen
                    && m.form.is_some()
                    && m.modal.is_none()
                {
                    return self.update_form(form_ui::Msg::Save);
                }
            }
            Message::Todo(msg) => return self.update_todo(msg),
            Message::Create => return self.open_create(),
            Message::EditSelected => return self.open_edit(),
            Message::DeleteSelected => return self.ask_delete(false),
            Message::DuplicateSelected => return self.duplicate_selected(),
            Message::AutoScroll => return self.auto_scroll(),
            Message::Modifiers(mods) => {
                if let Screen::Main(m) = &mut self.screen {
                    m.modifiers = mods;
                    m.gesture.set_copy(drag::copy_held(mods));
                }
            }
            Message::Form(msg) => {
                if let Screen::Main(m) = &self.screen
                    && m.modal.is_some()
                {
                    return Task::none();
                }
                return self.update_form(msg);
            }
            Message::Modal(ModalMsg::Cancel) => return self.modal_cancel(),
            Message::Modal(ModalMsg::Confirm) => return self.modal_confirm(),
            Message::Modal(ModalMsg::Quit) => return self.update_modal(ModalMsg::Quit),
            Message::Saved(id, result) => {
                self.notify_invalidate();
                return self.on_saved(id, *result);
            }
            Message::NotifyTimer(id) if id == self.notify.timer => return self.notify_tick(),
            Message::NotifyTimer(_) => {} // re-armed since
            Message::NotifyFetched(result) => return self.notify_fetched(result),
            Message::NotificationClicked(click) => return self.notification_clicked(click),
            Message::CloseRequested => return self.close_requested(),
            Message::WindowOpened => {
                crate::startup::window_shown();
                return self.window_opened();
            }
            Message::StartupFrame => crate::startup::first_frame(),
            Message::WindowClosed => {
                self.window_open = false;
                return self.schedule_background();
            }
            Message::BackgroundIdle(id) => self.background_idle(id),
            Message::LogWindowMemory => {
                if self.window_open && !self.window_hidden {
                    crate::memory::log_usage("window open");
                }
            }
            Message::Tray(cmd) => return self.tray_command(cmd),
            Message::RetryWrite => return self.retry_write(),
            Message::NoticeExpired(id) => {
                if let Screen::Main(m) = &mut self.screen
                    && m.notices.expire(id)
                {
                    return Task::perform(
                        tokio::time::sleep(crate::ui::kit::notice::TTL),
                        move |_| Message::NoticeExpired(id),
                    );
                }
            }
            Message::NoticeHover(h) => {
                if let Screen::Main(m) = &mut self.screen {
                    m.notices.set_hovered(h);
                }
            }
            Message::NoticeDismiss => {
                if let Screen::Main(m) = &mut self.screen {
                    m.notices.dismiss();
                    m.retry = None;
                }
            }
            Message::FocusedArrow(id, dy) => return self.form_focused_arrow(id, dy),
            Message::FocusedAltDown(id) => return self.form_focused_alt_down(id),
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
            Message::Minute => {
                self.today = today_in(&self.zone.tz);
                self.check_reminder();
                // P1-NOTIF: refetch when due, catch up after sleep, re-arm.
                return self.notify_tick();
            }
            Message::Plan(msg) => return self.update_plan(msg),
            Message::Frame => {}
            Message::SystemTheme(reported) => {
                let before = self.mode();
                self.system = kit::theme::from_system(reported, self.system);
                self.mode_changed(before);
            }
            Message::SetTheme(pref) => {
                let before = self.mode();
                if let Screen::Main(m) = &mut self.screen {
                    m.theme_menu = None;
                }
                if self.config.ui.theme != pref {
                    self.config.ui.theme = pref;
                    self.mode_changed(before);
                    return self.save_config();
                }
            }
            Message::SidebarDragStart => {
                if let Screen::Main(m) = &mut self.screen {
                    m.sidebar_drag = Some(sidebar::SidebarDrag::default());
                }
            }
            Message::SidebarDragMove(x) => {
                let now = self.sidebar_width();
                let win = self.window.width;
                if let Screen::Main(m) = &mut self.screen
                    && let Some(d) = &mut m.sidebar_drag
                {
                    let w = d.width_at(x, now, win);
                    self.config.ui.sidebar_width = sidebar::to_config(w);
                }
            }
            Message::SidebarDragEnd => {
                if let Screen::Main(m) = &mut self.screen
                    && m.sidebar_drag.take().is_some()
                {
                    return self.save_config();
                }
            }
            Message::Mini(msg) => return self.update_mini(msg),
            Message::SidebarReset => {
                if let Screen::Main(m) = &mut self.screen {
                    m.sidebar_drag = None;
                }
                self.config.ui.sidebar_width = None;
                return self.save_config();
            }
            Message::ThemeMenu => {
                if let Screen::Main(m) = &mut self.screen {
                    m.theme_menu = match m.theme_menu {
                        Some(_) => None,
                        None => {
                            m.popover = None;
                            m.selected = None;
                            Some(theme_row(self.config.ui.theme))
                        }
                    };
                }
            }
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
            Message::OpenSettings => return self.toggle_settings(false),
            Message::SettingsShortcut => return self.toggle_settings(true),
            // Only reaches here when the dialog is closed: nothing to do.
            Message::Settings(_) => {}
            Message::Grid(msg) => return self.on_grid(msg),
            Message::Resized(size) => {
                self.window = size;
                return window_probe();
            }
            Message::Moved(p) => {
                self.window_pos = Some(p);
                return window_probe();
            }
            Message::WindowProbe(maximized, pos) => {
                self.win.maximized = maximized;
                if pos.is_some() {
                    self.window_pos = pos;
                }
                self.remember_bounds();
            }
            Message::SaveWindowBounds => {
                self.bounds_dirty = false;
                if self.config.ui.window != self.bounds {
                    self.config.ui.window = self.bounds;
                    return self.save_config();
                }
            }
            Message::Caption(action) => {
                use kit::window_controls::Action;
                return match action {
                    Action::Minimize => iced::window::latest()
                        .and_then(|id| iced::window::minimize::<Message>(id, true)),
                    Action::ToggleMaximize => {
                        iced::window::latest().and_then(iced::window::toggle_maximize::<Message>)
                    }
                    Action::Close => return self.close_requested(),
                };
            }
            Message::WindowDrag => {
                return iced::window::latest().and_then(iced::window::drag::<Message>);
            }
            Message::WindowResize(dir) => {
                return iced::window::latest()
                    .and_then(move |id| iced::window::drag_resize::<Message>(id, dir));
            }
            Message::WindowFocus(on) => self.win.focused = on,
            Message::Scrolled(y, h) => {
                if let Screen::Main(m) = &mut self.screen {
                    m.viewport_h = h;
                    // The popover is anchored in window space: it would stay behind.
                    if (m.scroll_y - y).abs() > 0.5 && m.popover.is_some() {
                        m.popover = None;
                        m.selected = None;
                    }
                    m.scroll_y = y;
                }
            }
            Message::Tab(back) => {
                if let Some(t) = self.form_tab(back) {
                    return t;
                }
                if self.grid_tab(back) {
                    return Task::none();
                }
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
            Message::Space => {
                if let Screen::Main(m) = &self.screen
                    && !m.modal_open()
                    && m.theme_menu.is_none()
                    && FocusStop::ALL.into_iter().all(|s| !m.focus.ring(s.id()))
                    && m.selected.as_ref().is_some_and(|k| m.is_todo(k))
                {
                    return self.update_todo(todo::TodoMsg::TickSelected);
                }
                return self.update(Message::Activate);
            }
            Message::Activate => {
                if let Screen::Main(m) = &self.screen
                    && let Some(row) = m.theme_menu
                {
                    return self.update(Message::SetTheme(THEME_ROWS[row]));
                }
                if let Screen::Main(m) = &self.screen
                    && m.modal_open()
                {
                    return self.form_activate().unwrap_or_else(Task::none);
                }
                if let Screen::Main(m) = &self.screen
                    && let Some(stop) = FocusStop::ALL.into_iter().find(|s| m.focus.ring(s.id()))
                {
                    let task = self.update(stop.message());
                    if let Screen::Main(m) = &mut self.screen {
                        m.focus.refocus_visible(stop.id());
                    }
                    return task;
                }
                // INT-1: Enter on a selected event opens the form.
                if let Screen::Main(m) = &self.screen
                    && let Some(key) = &m.selected
                {
                    return if m.is_todo(key) {
                        self.open_todo_edit()
                    } else {
                        self.open_edit()
                    };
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
                if let Screen::Main(m) = &self.screen
                    && m.modal_open()
                {
                    return self.form_escape().unwrap_or_else(Task::none);
                }
                if let Screen::Main(m) = &mut self.screen {
                    // Innermost first: a drag, the popover, the selection, focus.
                    if !m.gesture.is_idle() {
                        m.gesture.cancel();
                        m.last_point = None;
                    } else if m.theme_menu.is_some() {
                        m.theme_menu = None;
                    } else if m.popover.is_some() {
                        m.popover = None;
                    } else if m.selected.is_some() {
                        m.selected = None;
                    } else if m.plan.is_some() {
                        return self.update_plan(PlanMsg::Exit);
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
        // PERF-6: while a round still waits for other calendars, show the first
        // data at once but skip the rebuilds in between; the last result rebuilds.
        let partial = matches!(ev, SyncEvent::Events { .. });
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
                        m.sync.on_todos(&calendar, generation, r.todos.clone());
                    }
                    Err(e) => m.sync.on_error(Some(&calendar), generation, &e, now),
                }
                Vec::new()
            }
        };
        let task = sync_driver::run(actions, &m.client, Message::Sync);
        let round_open = matches!(m.sync.status, SyncStatus::Loading | SyncStatus::Connecting);
        let skip = partial && round_open && !m.events.is_empty();
        let first = !std::mem::replace(&mut m.scrolled, true);
        if !skip {
            self.rebuild();
        }
        // P1-NOTIF: the first check needs the calendar list; do not wait for
        // the minute tick (PERF-3 dropped the 15-second one).
        let notify = if self.notify.last_fetch.is_none() && !self.notify.fetching {
            self.notify_tick()
        } else {
            Task::none()
        };
        if first {
            return Task::batch([task, notify, self.scroll_to_default()]);
        }
        Task::batch([task, notify])
    }

    /// The anchor or view changed: new range for sync, new layout.
    fn after_navigation(&mut self) -> Task<Message> {
        let tz = self.zone.tz;
        let today = self.today;
        let view = self.config.ui.view;
        let (collapsed, n) = (
            self.config.ui.plan_today_collapsed,
            self.config.ui.plan_days(),
        );
        let Screen::Main(m) = &mut self.screen else {
            return Task::none();
        };
        m.days = match &m.plan {
            Some(p) => plan_days(p.today, collapsed, n),
            None => view::visible_days(view, m.anchor),
        };
        m.popover = None;
        m.selected = None;
        m.expanded = false;
        m.mini.sync(m.anchor, today);
        let actions = m.sync.set_view(time_range(&m.days, &tz));
        let task = sync_driver::run(actions, &m.client, Message::Sync);
        self.rebuild();
        task
    }

    /// Recompute occurrences and layout from the cache (cheap: a few hundred events).
    fn rebuild(&mut self) {
        let started = std::time::Instant::now();
        let tz = self.zone.tz;
        let hidden = self.config.ui.hidden_calendars.clone();
        let hidden_tasks = self.config.ui.hidden_task_calendars.clone();
        let show_done = self.config.ui.show_completed_todos;
        let now = Utc::now().with_timezone(&tz).naive_local();
        let Screen::Main(m) = &mut self.screen else {
            return;
        };
        let Some(range) = view::utc_range(&m.days, &tz) else {
            return;
        };
        m.events = display::build(
            m.writes.pending.overlay(m.sync.resources()),
            &hidden,
            range,
            &tz,
        );
        // Tasks: the cache, with the writes in flight laid over it.
        let shown: Vec<dayflow_core::TodoResource> = m
            .sync
            .todos()
            .filter_map(|t| match m.todo.overlay.get(&t.href) {
                Some(todo::Overlay::Deleted) => None,
                Some(todo::Overlay::Upsert(u)) => Some((**u).clone()),
                None => Some(t.clone()),
            })
            .collect();
        let recent = &m.todo.recent_done;
        m.events.extend(display::build_todos(
            shown.iter(),
            &hidden_tasks,
            show_done,
            &|h| recent.contains(h),
            range,
            &tz,
            now,
        ));
        display::sort(&mut m.events);
        let items: Vec<_> = m
            .events
            .iter()
            .enumerate()
            .map(|(i, e)| e.layout_item(i))
            .collect();
        m.layout = layout::layout(&items, &m.days);
        // A task is not a place to be: travel never "runs into" one.
        let events: Vec<_> = items
            .iter()
            .filter(|it| m.events.get(it.key).is_some_and(|e| e.todo.is_none()))
            .cloned()
            .collect();
        m.warnings = layout::travel_conflicts(&events).into_iter().collect();
        let fallback = self.zone.fallback;
        let locks = m
            .events
            .iter()
            .map(|e| {
                if fallback {
                    Some(drag::NO_ZONE)
                } else {
                    m.edit_blocker(&e.key)
                }
            })
            .collect();
        m.locks = locks;
        if let Some(k) = m.gesture.dragged()
            && !m.events.iter().any(|e| &e.key == k)
        {
            m.gesture.cancel();
        }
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
        if !m.events.is_empty() {
            crate::startup::events_shown();
        }
        // OPS-6 / PERF-7: runs on the UI thread; above ~8 ms it costs frames.
        tracing::debug!(
            events = m.events.len(),
            ms = format!("{:.2}", started.elapsed().as_secs_f64() * 1000.0),
            "rebuild"
        );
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

    /// Keeps the normal bounds while not maximized; while maximized only the
    /// flag changes, so un-maximizing returns to the earlier rectangle.
    fn remember_bounds(&mut self) {
        let min = iced::Size::new(metrics::window::MIN_WIDTH, metrics::window::MIN_HEIGHT);
        let next = if self.win.maximized {
            self.bounds.map(|b| dayflow_core::WindowGeometry {
                maximized: true,
                ..b
            })
        } else {
            window_state::capture(self.window_pos, self.window, min, false).or(self.bounds)
        };
        if next != self.bounds {
            self.bounds = next;
            self.bounds_dirty = true;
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

    /// UI-10: the sidebar's current width (stored value kept inside its limits).
    pub fn window_size(&self) -> iced::Size {
        self.window
    }

    pub fn sidebar_width(&self) -> f32 {
        sidebar::width(self.config.ui.sidebar_width, self.window.width)
    }

    /// UI-10: the window width the header would have with the default sidebar:
    /// header steps (`header_layout`) are tuned for 240px.
    pub fn header_width(&self) -> f32 {
        self.window.width - (self.sidebar_width() - metrics::grid::SIDEBAR_WIDTH)
    }

    pub fn view(&self) -> Element<'_, Message> {
        use kit::window_controls as wc;
        let screen: Element<'_, Message> = match &self.screen {
            Screen::Setup(s) => column![self.caption_strip(), s.view().map(Message::Setup)].into(),
            Screen::Main(m) => self.view_main(m),
        };
        // Top layer: resize handles (none while maximized).
        let frame: Element<'_, Message> = if self.win.maximized {
            iced::widget::space().into()
        } else {
            wc::resize_frame(Message::WindowResize)
        };
        stack![screen, frame].into()
    }

    /// UI-9: the Setup screen has no header; a thin strip carries the caption buttons.
    fn caption_strip(&self) -> Element<'_, Message> {
        use kit::window_controls as wc;
        let bar = row![
            iced::widget::space::horizontal(),
            wc::window_controls(self.win, metrics::window::STRIP_HEIGHT, Message::Caption),
        ]
        .height(metrics::window::STRIP_HEIGHT);
        container(wc::drag_area(
            bar,
            Message::WindowDrag,
            Message::Caption(wc::Action::ToggleMaximize),
        ))
        .style(kit::surface::strip)
        .into()
    }

    /// UI-9 / Q1: while a form or dialog is open its scrim would cover the
    /// caption buttons; this layer keeps them (and the drag area) usable.
    fn caption_overlay(&self) -> Element<'_, Message> {
        use kit::window_controls as wc;
        let bar = row![
            iced::widget::space::horizontal(),
            wc::window_controls(self.win, metrics::grid::HEADER_HEIGHT, Message::Caption),
        ]
        .height(metrics::grid::HEADER_HEIGHT);
        column![
            wc::drag_area(
                bar,
                Message::WindowDrag,
                Message::Caption(wc::Action::ToggleMaximize)
            ),
            iced::widget::space::vertical(),
        ]
        .into()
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
            hour_h: metrics::grid::HOUR_HEIGHT,
            scroll_y: m.scroll_y,
            gesture: &m.gesture,
            locks: &m.locks,
            warnings: &m.warnings,
            pending_create: m.pending_create,
            plan: m.plan.as_ref().map(|_| {
                if self.plan_collapsed() {
                    0.0
                } else {
                    metrics::grid::PLAN_TODAY_WIDTH
                }
            }),
        };
        // DE005: the hour height follows the room the body gets (measured by
        // `responsive`): never below `HOUR_HEIGHT`, more when the 24 h grid is
        // shorter than the window, so no blank strip is left below 24:00.
        let cache = &m.cache;
        let body = iced::widget::responsive(move |size| {
            let hour_h = grid::model::hour_height(size.height);
            let fits = hour_h * 24.0 <= size.height + 0.5;
            let data = GridData {
                hour_h,
                // A grid that fits cannot scroll, whatever offset was last reported.
                scroll_y: if fits { 0.0 } else { data.scroll_y },
                ..data
            };
            scrollable(grid::body(data, cache).map(Message::Grid))
                .id(SCROLL_ID)
                .on_scroll(|v| Message::Scrolled(v.absolute_offset().y, v.bounds().height))
                .height(Fill)
                .into()
        })
        .height(Fill);

        let loading = matches!(m.sync.status, SyncStatus::Connecting | SyncStatus::Loading);
        let overlay: Option<Element<'a, Message>> =
            if !m.events.is_empty() || (m.plan.is_some() && !loading) {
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
                    ViewKind::Week => (
                        "Tuần này chưa có gì",
                        "Không có event nào trong tuần này. Kéo vào lưới để tạo event.",
                    ),
                    ViewKind::Day => (
                        "Ngày này chưa có gì",
                        "Không có event nào trong ngày này. Kéo vào lưới để tạo event.",
                    ),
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
        let hint: Element<'a, Message> = if m.selected.is_some() && m.form.is_none() {
            container(shell::shortcut_hint(
                m.selected.as_ref().is_some_and(|k| m.plan_read_only(k)),
            ))
            .padding(iced::Padding {
                left: metrics::grid::TIME_COLUMN + metrics::SPACE_2,
                ..iced::Padding::new(metrics::SPACE_2)
            })
            .align_bottom(Fill)
            .align_left(Fill)
            .into()
        } else {
            iced::widget::space().into()
        };
        let body: Element<'a, Message> = stack![
            body,
            container(overlay.unwrap_or_else(|| iced::widget::space().into())).center(Fill),
            hint
        ]
        .into();

        let base: Element<'a, Message> = if let Some(p) = &m.plan {
            let mut top = column![
                crate::ui::plan::header(self, m, p),
                kit::surface::divider_h()
            ];
            if let Some(b) = shell::status_banner(self, m) {
                top = top.push(container(b).padding(iced::Padding {
                    top: metrics::SPACE_2,
                    ..iced::Padding::ZERO
                }));
            }
            let grid_area = column![
                crate::ui::plan::titles(self, m, p),
                grid::header(data).map(Message::Grid),
                body
            ]
            .width(Fill)
            .height(Fill);
            let mut cols = row![];
            if self.plan_collapsed() {
                cols = cols.push(crate::ui::plan::collapsed_strip(self, p));
            }
            container(top.push(cols.push(grid_area).height(Fill)))
                .style(kit::surface::page)
                .into()
        } else {
            let mut main = column![shell::header(self, m)];
            if let Some(b) = shell::status_banner(self, m) {
                main = main.push(b);
            }
            if self.reminder.is_some() {
                main = main.push(crate::ui::plan::reminder_banner());
            }
            let main = main
                .push(grid::header(data).map(Message::Grid))
                .push(body)
                .width(Fill)
                .height(Fill);
            container(shell::with_sidebar(self, m, main.into()))
                .style(kit::surface::page)
                .into()
        };

        // Fixed four-layer stack (page, popover/form, dialog, notice): a changing
        // tree shape would reset the grid's scroll offset (V16).
        let layer1: Element<'a, Message> = if let Some(f) = &m.form {
            let ctx = form_ui::view::Ctx {
                calendars: &m.sync.calendars,
                colors: &m.colors,
                focus: &m.focus,
                today: self.today,
                spinner: self.spinner.angle(std::time::Instant::now()),
            };
            kit::dialog::dialog_layer(
                form_ui::view::title(f),
                form_ui::view::body(f, &ctx).map(Message::Form),
                form_ui::view::footer(f, &ctx).map(Message::Form),
                (!f.saving).then_some(Message::Form(form_ui::Msg::Cancel)),
                false,
                metrics::DIALOG_WIDTH,
                self.window.height,
            )
        } else if let Some(f) = &m.todo.form {
            let ctx = crate::ui::todo_form::Ctx {
                calendars: m.task_calendars(),
                colors: &m.colors,
                focus: &m.focus,
                today: self.today,
                spinner: self.spinner.angle(std::time::Instant::now()),
            };
            kit::dialog::dialog_layer(
                crate::ui::todo_form::title(f),
                crate::ui::todo_form::body(f, &ctx).map(|x| Message::Todo(todo::TodoMsg::Form(x))),
                crate::ui::todo_form::footer(f, &ctx)
                    .map(|x| Message::Todo(todo::TodoMsg::Form(x))),
                (!f.saving).then_some(Message::Todo(todo::TodoMsg::Form(
                    crate::ui::todo_form::Msg::Cancel,
                ))),
                false,
                metrics::DIALOG_WIDTH,
                self.window.height,
            )
        } else if let Some(st) = &m.settings {
            crate::ui::settings::view(self, st)
        } else if let Some(row) = m.theme_menu {
            self.theme_menu_layer(row)
        } else {
            self.popover_layer(m)
                .unwrap_or_else(|| iced::widget::space().into())
        };
        let layer2: Element<'a, Message> = match &m.modal {
            None if m.settings.as_ref().is_some_and(|s| s.confirm_forget) => {
                crate::ui::settings::confirm_forget(
                    &m.settings.as_ref().expect("checked").focus,
                    self.window.height,
                )
            }
            None => iced::widget::space().into(),
            Some(modal) => {
                let cancel = Message::Modal(ModalMsg::Cancel);
                let confirm = Message::Modal(ModalMsg::Confirm);
                let (d, width) = match modal {
                    Modal::Delete { title, day, .. } => (
                        dialogs::confirm_delete(
                            title.clone(),
                            day.as_deref(),
                            &m.focus,
                            cancel.clone(),
                            confirm,
                        ),
                        metrics::DIALOG_WIDTH,
                    ),
                    Modal::DeleteTodo { title, .. } => (
                        dialogs::confirm_delete_todo(
                            title.clone(),
                            &m.focus,
                            cancel.clone(),
                            confirm,
                        ),
                        metrics::DIALOG_WIDTH,
                    ),
                    Modal::Discard => (
                        dialogs::discard(&m.focus, cancel.clone(), confirm),
                        metrics::DIALOG_WIDTH,
                    ),
                    Modal::Conflict { summary, rows, .. } => (
                        dialogs::conflict(summary, rows, &m.focus, cancel.clone(), confirm),
                        metrics::DIALOG_WIDE,
                    ),
                    Modal::Deleted => (
                        dialogs::conflict_deleted(&m.focus, cancel.clone(), confirm),
                        metrics::DIALOG_WIDTH,
                    ),
                    Modal::CloseAsk => (
                        dialogs::close_ask(&m.focus, Message::Modal(ModalMsg::Quit), confirm),
                        metrics::DIALOG_WIDTH,
                    ),
                };
                kit::dialog::dialog_layer(
                    d.title,
                    d.body,
                    d.footer,
                    Some(cancel),
                    false,
                    width,
                    self.window.height,
                )
            }
        };
        let layer3 = kit::notice::layer(&m.notices, Message::NoticeDismiss, Message::NoticeHover);
        let layer4: Element<'a, Message> = if m.modal_open() {
            self.caption_overlay()
        } else {
            iced::widget::space().into()
        };
        stack![base, layer1, layer2, layer3, layer4].into()
    }

    /// P1-DARK: the "Giao diện" menu next to the sidebar button.
    fn theme_menu_layer<'a>(&'a self, row: usize) -> Element<'a, Message> {
        let (content, size) = shell::theme_menu(self.config.ui.theme, row);
        // The button sits left of the gear at the bottom of the sidebar.
        let anchor = iced::Rectangle {
            x: self.sidebar_width() - metrics::SPACE_3 - 2.0 * metrics::CONTROL_MEDIUM,
            y: self.window.height - metrics::SPACE_3 - metrics::CONTROL_MEDIUM,
            width: metrics::CONTROL_MEDIUM,
            height: metrics::CONTROL_MEDIUM,
        };
        kit::popover::popover_layer(content, anchor, size, self.window)
    }

    fn popover_layer<'a>(&'a self, m: &'a MainState) -> Option<Element<'a, Message>> {
        let (key, anchor) = (m.selected.as_ref()?, m.popover?);
        let ev = m.events.iter().find(|e| &e.key == key)?;
        let cal = m.sync.calendars.iter().find(|c| c.url == ev.calendar);
        let color = m
            .colors
            .get(&ev.calendar)
            .copied()
            .unwrap_or_else(|| resolve_color(None, ev.calendar.as_str()));
        let reason = m.edit_blocker(key);
        let read_only = m.plan_read_only(key);
        let is_task = ev.todo.is_some();
        let actions = event_popover::Actions {
            tick: (is_task && reason.is_none())
                .then_some(Message::Todo(todo::TodoMsg::TickSelected)),
            edit: (reason.is_none() && !read_only).then_some(if is_task {
                Message::Todo(todo::TodoMsg::EditSelected)
            } else {
                Message::EditSelected
            }),
            delete: (reason.is_none() && !read_only).then_some(if is_task {
                Message::Todo(todo::TodoMsg::DeleteSelected)
            } else {
                Message::DeleteSelected
            }),
            duplicate: (reason.is_none() && !self.zone.fallback)
                .then_some(Message::DuplicateSelected),
            duplicate_label: if read_only {
                "Nhân bản sang mai"
            } else {
                "Nhân bản"
            },
            read_only,
            reason,
        };
        let (content, size) =
            event_popover::view::<Message>(ev, cal, color, Some(actions), self.window.height);
        Some(kit::popover::popover_layer(
            content,
            anchor,
            size,
            self.window,
        ))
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

#[cfg(test)]
mod tests;
