//! UI-11: the Settings dialog. Every change applies at once (no Save button);
//! free-text fields only apply a valid value. State lives in
//! `MainState.settings`, the view in `ui/settings.rs`.

use std::time::Duration;

use chrono_tz::{TZ_VARIANTS, Tz};
use iced::Task;

use super::{Dayflow, Message, Screen, THEME_ROWS, today_in};
use crate::autostart;
use crate::localtz;
use crate::secrets;
use crate::ui::kit::focus::{FocusChain, FocusId};

/// Default of the daily reminder when the owner switches it on.
pub const DEFAULT_REMINDER: &str = "21:00";
/// A typed time is judged this long after the last key (or on leaving the field).
const IDLE: Duration = Duration::from_millis(500);
/// The timezone list shows at most this many rows (the filter narrows it).
pub const TZ_ROWS: usize = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Appearance,
    Plan,
    Startup,
    Account,
}

impl Section {
    pub const ALL: [Section; 4] = [
        Section::Appearance,
        Section::Plan,
        Section::Startup,
        Section::Account,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Section::Appearance => "Giao diện",
            Section::Plan => "Lên kế hoạch",
            Section::Startup => "Thông báo và khởi động",
            Section::Account => "Tài khoản",
        }
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }

    /// `delta` steps from this section, stopping at the ends.
    fn step(self, delta: i64) -> Section {
        let i = (self.index() as i64 + delta).clamp(0, Self::ALL.len() as i64 - 1);
        Self::ALL[i as usize]
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    Section(Section),
    TzToggle,
    TzDismiss,
    /// Sent right after the list opens, once its filter field exists.
    TzFocus,
    TzQuery(String),
    TzPick(Option<Tz>),
    TzSubmit,
    ReminderToggle,
    ReminderInput(String),
    ReminderIdle(u64),
    ReminderSubmit,
    AutostartToggle,
    AutostartMinimizedToggle,
    NotifyToggle,
    EditAccount,
    AskForget,
    ForgetCancel,
    ForgetConfirm,
    Close,
}

/// The open timezone list.
#[derive(Debug, Clone, Default)]
pub struct TzList {
    pub query: String,
    /// Highlighted row among [`SettingsState::tz_options`].
    pub row: usize,
}

#[derive(Debug)]
pub struct SettingsState {
    pub section: Section,
    pub focus: FocusChain,
    pub tz: Option<TzList>,
    /// What the time field holds (kept when the switch is off).
    pub reminder_text: String,
    pub reminder_error: bool,
    reminder_seq: u64,
    /// `None` while the registry could not be read.
    pub autostart: Option<bool>,
    /// Sign-in launch opens the window minimized (remembered while autostart is off).
    pub autostart_minimized: bool,
    pub autostart_error: Option<String>,
    pub password_saved: bool,
    pub confirm_forget: bool,
    pub forget_error: Option<String>,
    /// The PC's own zone name ("Theo máy (...)").
    pub system_zone: String,
}

pub mod ids {
    use crate::ui::kit::focus::FocusId;
    pub const NAV: FocusId = "s-nav";
    pub const THEME: FocusId = "s-theme";
    pub const SIDEBAR: FocusId = "s-sidebar";
    pub const TZ: FocusId = "s-tz";
    pub const TZ_SYSTEM: FocusId = "s-tz-system";
    pub const REMINDER: FocusId = "s-reminder";
    pub const REMINDER_TIME: FocusId = "s-reminder-time";
    pub const AUTOSTART: FocusId = "s-autostart";
    pub const AUTOSTART_MIN: FocusId = "s-autostart-min";
    pub const NOTIFY: FocusId = "s-notify";
    pub const EDIT_ACCOUNT: FocusId = "s-edit-account";
    pub const FORGET: FocusId = "s-forget";
    pub const CLOSE: FocusId = "s-close";
    pub const X: FocusId = "s-x";
    /// Iced widget id of the time field and the timezone filter.
    pub const TIME_FIELD: &str = "settings-time";
    pub const TZ_FIELD: &str = "settings-tz-filter";
    pub const TZ_LIST: &str = "settings-tz-list";
    pub const NONE: &str = "settings-none";
}

impl SettingsState {
    /// Counter of the time field's idle timer (tests).
    #[cfg(test)]
    pub fn reminder_seq(&self) -> u64 {
        self.reminder_seq
    }

    fn new(
        reminder: Option<&str>,
        autostart: Option<bool>,
        autostart_minimized: bool,
        password_saved: bool,
        system_zone: String,
    ) -> Self {
        Self {
            section: Section::Appearance,
            focus: FocusChain::default(),
            tz: None,
            reminder_text: reminder.unwrap_or(DEFAULT_REMINDER).to_owned(),
            reminder_error: false,
            reminder_seq: 0,
            autostart,
            autostart_minimized,
            autostart_error: None,
            password_saved,
            confirm_forget: false,
            forget_error: None,
            system_zone,
        }
    }

    /// Rows of the open timezone list: "Theo máy" first, then zones matching the filter.
    pub fn tz_options(&self) -> Vec<Option<Tz>> {
        let query = self.tz.as_ref().map(|t| t.query.as_str()).unwrap_or("");
        let mut out = vec![None];
        out.extend(matching_zones(query).into_iter().map(Some));
        out
    }
}

/// Zones whose name contains every word of `query` (case ignored, `_` read as a
/// space). Zones that contain the whole query as typed come first; capped.
pub fn matching_zones(query: &str) -> Vec<Tz> {
    let query = query.trim().to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    let mut hits: Vec<(bool, Tz)> = TZ_VARIANTS
        .iter()
        .copied()
        .filter_map(|tz| {
            let name = tz.name().to_lowercase().replace('_', " ");
            words
                .iter()
                .all(|w| name.contains(w))
                .then(|| (!name.contains(query.as_str()), tz))
        })
        .collect();
    // `false` (whole query present) sorts first; the sort is stable.
    hits.sort_by_key(|(rest, _)| *rest);
    hits.into_iter().map(|(_, tz)| tz).take(TZ_ROWS).collect()
}

/// `"9:5"` is not a time; `"9:05"` and `"09:05"` are, and read as `"09:05"`.
pub fn normalize_reminder(text: &str) -> Option<String> {
    dayflow_core::plan::parse_reminder(text).map(|t| t.format("%H:%M").to_string())
}

/// Tab stops of the dialog for the current section and state, in order.
pub fn focus_items(
    s: &SettingsState,
    has_sidebar_width: bool,
    tz_override: bool,
    reminder_on: bool,
) -> Vec<FocusId> {
    let mut v = vec![ids::NAV];
    match s.section {
        Section::Appearance => {
            v.push(ids::THEME);
            if has_sidebar_width {
                v.push(ids::SIDEBAR);
            }
            v.push(ids::TZ);
            if tz_override {
                v.push(ids::TZ_SYSTEM);
            }
        }
        Section::Plan => {
            v.push(ids::REMINDER);
            if reminder_on {
                v.push(ids::REMINDER_TIME);
            }
        }
        Section::Startup => {
            v.push(ids::AUTOSTART);
            if s.autostart == Some(true) {
                v.push(ids::AUTOSTART_MIN);
            }
            v.push(ids::NOTIFY);
        }
        Section::Account => {
            v.push(ids::EDIT_ACCOUNT);
            if s.password_saved {
                v.push(ids::FORGET);
            }
        }
    }
    v.push(ids::CLOSE);
    v.push(ids::X);
    v
}

impl Dayflow {
    pub fn settings_open(&self) -> bool {
        matches!(&self.screen, Screen::Main(m) if m.settings.is_some())
    }

    fn settings_mut(&mut self) -> Option<&mut SettingsState> {
        match &mut self.screen {
            Screen::Main(m) => m.settings.as_deref_mut(),
            Screen::Setup(_) => None,
        }
    }

    /// Re-list the Tab stops after something changed what is on screen.
    fn refresh_focus(&mut self) {
        let has_sidebar = self.config.ui.sidebar_width.is_some();
        let tz_override = self.config.ui.timezone.is_some();
        let reminder_on = self.config.plan.reminder.is_some();
        if let Some(s) = self.settings_mut() {
            let items = focus_items(s, has_sidebar, tz_override, reminder_on);
            s.focus.set_items(&items);
        }
    }

    /// Gear, `Ctrl+,`: open the dialog, or close it when it is open.
    /// `keyboard` shows the focus ring on the section list.
    pub(super) fn toggle_settings(&mut self, keyboard: bool) -> Task<Message> {
        if self.settings_open() {
            return self.close_settings();
        }
        let Screen::Main(m) = &self.screen else {
            return Task::none();
        };
        if m.modal_open() || m.plan.is_some() {
            return Task::none();
        }
        let server = self.config.server.clone();
        let saved = match (&self.secrets, &server) {
            (Some(store), Some(server)) => secrets::has_saved_password(store.as_ref(), server),
            _ => false,
        };
        let enabled = match autostart::is_enabled(self.autostart.as_ref()) {
            Ok(on) => Some(on),
            Err(e) => {
                tracing::warn!("cannot read the autostart entry: {e}");
                None
            }
        };
        let minimized = autostart::is_minimized(self.autostart.as_ref())
            .ok()
            .flatten()
            .unwrap_or(true);
        let system = localtz::detect(None);
        let system_zone = if system.fallback {
            "UTC".to_owned()
        } else {
            system.tz.name().to_owned()
        };
        let mut state = SettingsState::new(
            self.config.plan.reminder.as_deref(),
            enabled,
            minimized,
            saved,
            system_zone,
        );
        state.focus = FocusChain::new(&[]);
        if let Screen::Main(m) = &mut self.screen {
            m.popover = None;
            m.selected = None;
            m.theme_menu = None;
            m.settings = Some(Box::new(state));
        }
        self.refresh_focus();
        if let Some(s) = self.settings_mut() {
            if keyboard {
                s.focus.refocus_visible(ids::NAV);
            } else {
                s.focus.set(ids::NAV);
            }
        }
        Task::none()
    }

    fn close_settings(&mut self) -> Task<Message> {
        if let Screen::Main(m) = &mut self.screen {
            m.settings = None;
            // Focus returns to the gear that opened it.
            m.focus.set(super::FocusStop::Gear.id());
        }
        iced::widget::operation::focus(ids::NONE)
    }

    /// Messages that move the page behind the dialog are dropped while it is open.
    pub(super) fn settings_intercept(&mut self, message: &Message) -> Option<Task<Message>> {
        match message {
            Message::Settings(msg) => Some(self.update_settings(msg.clone())),
            Message::OpenSettings => Some(self.toggle_settings(false)),
            Message::SettingsShortcut => Some(self.toggle_settings(true)),
            Message::Tab(back) => Some(self.settings_tab(*back)),
            Message::Activate | Message::Space => Some(self.settings_activate()),
            Message::Escape => Some(self.settings_escape()),
            Message::Arrow(dx, dy) => Some(self.settings_arrow(*dx, *dy)),
            Message::Prev
            | Message::Next
            | Message::Today
            | Message::SetView(_)
            | Message::Grid(_)
            | Message::Create
            | Message::EditSelected
            | Message::DeleteSelected
            | Message::DuplicateSelected
            | Message::ThemeMenu
            | Message::ToggleCalendar(_)
            | Message::Plan(_)
            | Message::Page(_)
            | Message::AltDown
            | Message::CtrlEnter
            | Message::Form(_)
            | Message::Modal(_)
            | Message::FocusedArrow(..)
            | Message::FocusedAltDown(_)
            | Message::SidebarDragStart
            | Message::SidebarDragMove(_)
            | Message::SidebarDragEnd => Some(Task::none()),
            _ => None,
        }
    }

    pub(super) fn update_settings(&mut self, msg: Msg) -> Task<Message> {
        let task = match msg {
            Msg::Section(section) => {
                if let Some(s) = self.settings_mut() {
                    s.section = section;
                    s.tz = None;
                    s.reminder_error = false;
                    s.focus.set(ids::NAV);
                }
                self.refresh_focus();
                iced::widget::operation::focus(ids::NONE)
            }
            Msg::TzToggle => {
                let open = self.settings_mut().is_some_and(|s| s.tz.is_some());
                if open {
                    return self.update_settings(Msg::TzDismiss);
                }
                if let Some(s) = self.settings_mut() {
                    // Start on the current zone's row so ↑/↓ begin from it.
                    s.tz = Some(TzList::default());
                    s.focus.refocus_visible(ids::TZ);
                }
                // The filter field is created by the next view: focus it after that.
                Task::done(Message::Settings(Msg::TzFocus))
            }
            Msg::TzFocus => iced::widget::operation::focus(ids::TZ_FIELD),
            Msg::TzDismiss => {
                if let Some(s) = self.settings_mut() {
                    s.tz = None;
                }
                iced::widget::operation::focus(ids::NONE)
            }
            Msg::TzQuery(q) => {
                if let Some(t) = self.settings_mut().and_then(|s| s.tz.as_mut()) {
                    t.query = q;
                    t.row = 0;
                }
                Task::none()
            }
            Msg::TzPick(tz) => {
                if let Some(s) = self.settings_mut() {
                    s.tz = None;
                }
                let t = self.set_timezone(tz);
                Task::batch([t, iced::widget::operation::focus(ids::NONE)])
            }
            Msg::TzSubmit => {
                let pick = self.settings_mut().and_then(|s| {
                    let row = s.tz.as_ref()?.row;
                    s.tz_options().get(row).copied()
                });
                match pick {
                    Some(tz) => return self.update_settings(Msg::TzPick(tz)),
                    None => Task::none(),
                }
            }
            Msg::ReminderToggle => {
                let on = self.config.plan.reminder.is_some();
                if on {
                    self.config.plan.reminder = None;
                    if let Some(s) = self.settings_mut() {
                        s.reminder_error = false;
                    }
                    self.reminder = None;
                    self.save_config()
                } else {
                    let text = self
                        .settings_mut()
                        .map(|s| s.reminder_text.clone())
                        .unwrap_or_default();
                    // A broken text falls back to the default instead of "on, but invalid".
                    let value =
                        normalize_reminder(&text).unwrap_or_else(|| DEFAULT_REMINDER.into());
                    if let Some(s) = self.settings_mut() {
                        s.reminder_text = value.clone();
                        s.reminder_error = false;
                    }
                    self.config.plan.reminder = Some(value);
                    self.save_config()
                }
            }
            Msg::ReminderInput(text) => {
                let valid = normalize_reminder(&text);
                let seq = {
                    let Some(s) = self.settings_mut() else {
                        return Task::none();
                    };
                    s.reminder_text = text;
                    s.reminder_seq += 1;
                    if valid.is_some() {
                        s.reminder_error = false;
                    }
                    s.reminder_seq
                };
                let save = match valid {
                    // Only a valid time is applied; the last valid one stays otherwise.
                    Some(v) if self.config.plan.reminder.as_deref() != Some(v.as_str()) => {
                        self.config.plan.reminder = Some(v);
                        self.save_config()
                    }
                    _ => Task::none(),
                };
                let idle = Task::perform(async { tokio::time::sleep(IDLE).await }, move |_| {
                    Message::Settings(Msg::ReminderIdle(seq))
                });
                Task::batch([save, idle])
            }
            Msg::ReminderIdle(seq) => {
                if let Some(s) = self.settings_mut()
                    && s.reminder_seq == seq
                {
                    s.reminder_error = normalize_reminder(&s.reminder_text).is_none();
                }
                Task::none()
            }
            Msg::ReminderSubmit => {
                self.judge_reminder();
                iced::widget::operation::focus(ids::NONE)
            }
            Msg::AutostartToggle => {
                let want = !self
                    .settings_mut()
                    .and_then(|s| s.autostart)
                    .unwrap_or(false);
                let minimized = self
                    .settings_mut()
                    .map(|s| s.autostart_minimized)
                    .unwrap_or(true);
                let result = std::env::current_exe().and_then(|exe| {
                    autostart::set_enabled(self.autostart.as_ref(), &exe, want, minimized)
                });
                // The registry is the truth: read it back instead of trusting `want`.
                let now = autostart::is_enabled(self.autostart.as_ref()).ok();
                if let Some(s) = self.settings_mut() {
                    s.autostart = now;
                    s.autostart_error = match result {
                        Ok(()) => None,
                        Err(e) => {
                            tracing::warn!("autostart: {e}");
                            Some(
                                "Không ghi được vào Windows. Thử lại hoặc đổi trong Task Manager."
                                    .into(),
                            )
                        }
                    };
                }
                Task::none()
            }
            Msg::AutostartMinimizedToggle => {
                let want = !self
                    .settings_mut()
                    .map(|s| s.autostart_minimized)
                    .unwrap_or(true);
                let result = std::env::current_exe()
                    .and_then(|exe| autostart::set_minimized(self.autostart.as_ref(), &exe, want));
                let now = autostart::is_minimized(self.autostart.as_ref())
                    .ok()
                    .flatten()
                    .unwrap_or(want);
                if let Some(s) = self.settings_mut() {
                    s.autostart_minimized = now;
                    s.autostart_error = result.err().map(|e| {
                        tracing::warn!("autostart: {e}");
                        "Không ghi được vào Windows. Thử lại hoặc đổi trong Task Manager.".into()
                    });
                }
                Task::none()
            }
            Msg::NotifyToggle => {
                self.config.notify.enabled = !self.config.notify.enabled;
                self.apply_notify_enabled();
                self.save_config()
            }
            Msg::EditAccount => return self.edit_account(),
            Msg::AskForget => {
                if let Some(s) = self.settings_mut() {
                    s.confirm_forget = true;
                    s.forget_error = None;
                    s.focus.open_dialog(&[
                        crate::ui::dialogs::ids::CANCEL,
                        crate::ui::dialogs::ids::CONFIRM,
                    ]);
                }
                Task::none()
            }
            Msg::ForgetCancel => {
                if let Some(s) = self.settings_mut()
                    && s.confirm_forget
                {
                    s.confirm_forget = false;
                    s.focus.close_dialog();
                }
                Task::none()
            }
            Msg::ForgetConfirm => return self.forget_password(),
            Msg::Close => return self.close_settings(),
        };
        self.refresh_focus();
        task
    }

    /// Judge the time field now: a wrong one shows its error, a right one clears it.
    fn judge_reminder(&mut self) {
        if let Some(s) = self.settings_mut() {
            s.reminder_error = normalize_reminder(&s.reminder_text).is_none();
            if !s.reminder_error {
                s.reminder_text = normalize_reminder(&s.reminder_text).unwrap_or_default();
            }
        }
    }

    /// Apply a timezone at once: `None` follows the PC.
    pub(super) fn set_timezone(&mut self, tz: Option<Tz>) -> Task<Message> {
        let name = tz.map(|t| t.name().to_owned());
        if self.config.ui.timezone == name {
            return Task::none();
        }
        self.config.ui.timezone = name;
        self.zone = localtz::detect(self.config.ui.timezone.as_deref());
        self.tz_label = self.compute_tz_label();
        self.today = today_in(&self.zone.tz);
        let nav = self.after_navigation();
        Task::batch([nav, self.save_config()])
    }

    fn edit_account(&mut self) -> Task<Message> {
        let server = self.config.server.clone();
        let hidden = self.config.ui.hidden_calendars.clone();
        let setup = Screen::Setup(Box::new(crate::ui::setup::SetupState::new(
            server.as_ref(),
            true,
            None,
            hidden,
        )));
        if let Screen::Main(mut m) = std::mem::replace(&mut self.screen, setup) {
            m.settings = None;
            self.suspended = Some(m);
        }
        Task::none()
    }

    fn forget_password(&mut self) -> Task<Message> {
        let result = match (&self.secrets, &self.config.server) {
            (Some(store), server) => secrets::forget(store.as_ref(), server.as_ref())
                .map(|_| ())
                .map_err(|e| e.to_string()),
            (None, _) => Err("Windows Credential Manager không dùng được".into()),
        };
        match result {
            Ok(()) => {
                tracing::info!("settings: saved password removed");
                // Back to the connection screen, which asks for the password again.
                let server = self.config.server.clone();
                self.show_setup(
                    server.as_ref(),
                    false,
                    Some("Đã quên mật khẩu. Nhập lại để kết nối.".into()),
                )
            }
            Err(e) => {
                tracing::warn!("settings: cannot forget the password: {e}");
                if let Some(s) = self.settings_mut() {
                    s.confirm_forget = false;
                    s.focus.close_dialog();
                    s.forget_error = Some("Không xoá được mật khẩu. Thử lại sau.".into());
                }
                Task::none()
            }
        }
    }

    fn settings_tab(&mut self, back: bool) -> Task<Message> {
        // Leaving the time field judges it.
        let leaving_time = self
            .settings_mut()
            .is_some_and(|s| s.focus.current() == Some(ids::REMINDER_TIME));
        if leaving_time {
            self.judge_reminder();
        }
        let Some(s) = self.settings_mut() else {
            return Task::none();
        };
        // Tab leaves an open timezone list (it closes, like any popup).
        s.tz = None;
        let id = if back { s.focus.prev() } else { s.focus.next() };
        let field = match id {
            Some(i) if i == ids::REMINDER_TIME => ids::TIME_FIELD,
            _ => ids::NONE,
        };
        iced::widget::operation::focus(field)
    }

    fn settings_escape(&mut self) -> Task<Message> {
        let Some(s) = self.settings_mut() else {
            return Task::none();
        };
        // Innermost first: the confirmation, the open list, then the dialog.
        if s.confirm_forget {
            return self.update_settings(Msg::ForgetCancel);
        }
        if s.tz.is_some() {
            return self.update_settings(Msg::TzDismiss);
        }
        self.close_settings()
    }

    fn settings_arrow(&mut self, dx: i64, dy: i64) -> Task<Message> {
        let Some(s) = self.settings_mut() else {
            return Task::none();
        };
        if s.confirm_forget {
            return Task::none();
        }
        if s.tz.is_some() {
            let len = s.tz_options().len();
            let mut row = 0;
            if let Some(t) = s.tz.as_mut() {
                t.row = (t.row as i64 + dy.signum()).clamp(0, len as i64 - 1) as usize;
                row = t.row;
            }
            // Keep the highlighted row in view (rows are 32px, the list shows ~7).
            return iced::widget::operation::scroll_to(
                ids::TZ_LIST,
                iced::widget::scrollable::AbsoluteOffset {
                    x: None,
                    y: Some((row as f32 * 32.0 - 96.0).max(0.0)),
                },
            );
        }
        match s.focus.current() {
            Some(i) if i == ids::NAV && dy != 0 => {
                let to = s.section.step(dy.signum());
                if to != s.section {
                    return self.update_settings(Msg::Section(to));
                }
                Task::none()
            }
            Some(i) if i == ids::THEME && dx != 0 => {
                let cur = THEME_ROWS
                    .iter()
                    .position(|p| *p == self.config.ui.theme)
                    .unwrap_or(0) as i64;
                let to = (cur + dx.signum()).clamp(0, THEME_ROWS.len() as i64 - 1) as usize;
                self.update(Message::SetTheme(THEME_ROWS[to]))
            }
            _ => Task::none(),
        }
    }

    fn settings_activate(&mut self) -> Task<Message> {
        let Some(s) = self.settings_mut() else {
            return Task::none();
        };
        let Some(id) = s.focus.current().filter(|i| s.focus.ring(i)) else {
            return Task::none();
        };
        if s.confirm_forget {
            return match id {
                i if i == crate::ui::dialogs::ids::CONFIRM => {
                    self.update_settings(Msg::ForgetConfirm)
                }
                i if i == crate::ui::dialogs::ids::CANCEL => {
                    self.update_settings(Msg::ForgetCancel)
                }
                _ => Task::none(),
            };
        }
        let msg = match id {
            i if i == ids::SIDEBAR => return self.update(Message::SidebarReset),
            i if i == ids::TZ => Msg::TzToggle,
            i if i == ids::TZ_SYSTEM => Msg::TzPick(None),
            i if i == ids::REMINDER => Msg::ReminderToggle,
            i if i == ids::AUTOSTART => Msg::AutostartToggle,
            i if i == ids::AUTOSTART_MIN => Msg::AutostartMinimizedToggle,
            i if i == ids::NOTIFY => Msg::NotifyToggle,
            i if i == ids::EDIT_ACCOUNT => Msg::EditAccount,
            i if i == ids::FORGET => Msg::AskForget,
            i if i == ids::CLOSE || i == ids::X => Msg::Close,
            _ => return Task::none(),
        };
        self.update_settings(msg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reminder_text_is_normalised_or_rejected() {
        assert_eq!(normalize_reminder("21:00").as_deref(), Some("21:00"));
        assert_eq!(normalize_reminder(" 9:05 ").as_deref(), Some("09:05"));
        for bad in ["", "25:00", "9", "9:5x", "21.00", "abc"] {
            assert_eq!(normalize_reminder(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn the_zone_filter_matches_words_ignoring_case_and_underscores() {
        let names = |q: &str| {
            matching_zones(q)
                .iter()
                .map(|t| t.name())
                .collect::<Vec<_>>()
        };
        assert!(names("tokyo").contains(&"Asia/Tokyo"));
        assert!(names("ho chi").contains(&"Asia/Ho_Chi_Minh"));
        assert!(names("ASIA saigon").contains(&"Asia/Saigon"));
        assert_eq!(names("ho chi").first(), Some(&"Asia/Ho_Chi_Minh"));
        assert!(names("zzzz").is_empty());
        assert_eq!(matching_zones("").len(), TZ_ROWS, "capped");
    }

    #[test]
    fn tab_stops_follow_what_is_on_screen() {
        let mut s = SettingsState::new(None, Some(false), true, false, "UTC".into());
        assert_eq!(
            focus_items(&s, false, false, false),
            [ids::NAV, ids::THEME, ids::TZ, ids::CLOSE, ids::X]
        );
        assert_eq!(
            focus_items(&s, true, true, false),
            [
                ids::NAV,
                ids::THEME,
                ids::SIDEBAR,
                ids::TZ,
                ids::TZ_SYSTEM,
                ids::CLOSE,
                ids::X
            ]
        );
        s.section = Section::Plan;
        assert_eq!(focus_items(&s, false, false, true).len(), 5);
        assert_eq!(focus_items(&s, false, false, false).len(), 4);
        s.section = Section::Account;
        s.password_saved = true;
        assert!(focus_items(&s, false, false, false).contains(&ids::FORGET));
    }
}
