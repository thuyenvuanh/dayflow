//! App configuration stored in the user's config directory
//! (`%APPDATA%\Dayflow\config\config.toml` on Windows).
//!
//! Passwords are never stored here: they belong in the OS credential store
//! (Windows Credential Manager), wired up in a later milestone.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use url::Url;

use crate::view::ViewKind;

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("could not determine the user config directory")]
    NoConfigDir,
    #[error("failed to read or write {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("invalid config file: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("failed to serialise config: {0}")]
    Serialize(#[from] toml::ser::Error),
}

/// Connection settings for one CalDAV account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerConfig {
    /// Server or principal URL, e.g. `https://cal.example.com/user/`.
    pub url: Url,
    pub username: String,
}

/// P1-DARK: which colour mode the app uses. `System` follows Windows.
/// An unknown value in the file reads as `System` (never fails the whole load).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemePref {
    Light,
    Dark,
    #[default]
    #[serde(other)]
    System,
}

impl ThemePref {
    pub fn is_system(&self) -> bool {
        *self == ThemePref::System
    }
}

/// CFG-3: small UI preferences that survive restarts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiState {
    pub view: ViewKind,
    /// Calendar collection URLs the user hid.
    pub hidden_calendars: Vec<Url>,
    /// TODO-4: calendars whose tasks (VTODO) are hidden ("Tác vụ" list).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hidden_task_calendars: Vec<Url>,
    /// Sidebar sections folded: the "Lịch" list / the "Tác vụ" list.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub calendars_collapsed: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub tasks_collapsed: bool,
    /// TODO-4: show completed tasks too (default off).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub show_completed_todos: bool,
    /// IANA name overriding the PC's zone (for example `Asia/Ho_Chi_Minh`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
    /// Calendar of the last event created or moved; the default for "Tạo".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_calendar: Option<Url>,
    /// Plan mode: the read-only "Hôm nay" column is collapsed.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub plan_today_collapsed: bool,
    /// Plan mode: planned days, 1 ("Ngày mai") or 3 ("3 ngày tới"). Anything
    /// else reads as 1; use [`UiState::plan_days`].
    #[serde(skip_serializing_if = "is_zero")]
    pub plan_days: u8,
    /// P1-DARK: colour mode, `"system"` (default, not written), `"light"`, `"dark"`.
    #[serde(skip_serializing_if = "ThemePref::is_system")]
    pub theme: ThemePref,
    /// UI-10: sidebar width in px; missing = default. Clamped by the app on use.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sidebar_width: Option<u16>,
    /// UI-12: the sidebar's mini month is collapsed to its title row.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub mini_month_collapsed: bool,
    /// Last window bounds (`[ui.window]`); missing = first run, centred.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowGeometry>,
}

/// Window bounds restored at start: the normal (not maximized) rectangle in
/// logical px, plus whether the window was maximized.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowGeometry {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub maximized: bool,
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}

impl UiState {
    /// Planned days of Plan mode: 1 or 3.
    pub fn plan_days(&self) -> usize {
        if self.plan_days == 3 { 3 } else { 1 }
    }
}

/// `[plan]` section, edited by hand (no settings screen yet, owner Q4).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlanConfig {
    /// `"21:00"`: daily banner "Đến giờ lên kế hoạch cho ngày mai" while the
    /// app is open. Empty or missing: off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reminder: Option<String>,
}

impl PlanConfig {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// What Dayflow does when the window is closed while reminders are on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CloseBehavior {
    /// Ask once, then remember the answer.
    #[default]
    Ask,
    /// Hide to the tray and keep reminding.
    Background,
    /// Quit.
    Quit,
}

/// `[notify]` section (P1-NOTIF), edited by hand until there is a settings screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NotifyConfig {
    /// Show a Windows toast when an event's alarm is due.
    pub enabled: bool,
    /// On start / wake from sleep, still show alarms that were due in the last
    /// N minutes (when the event has not ended). 0 = never.
    pub catch_up_minutes: u32,
    pub close_behavior: CloseBehavior,
}

impl Default for NotifyConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            catch_up_minutes: 15,
            close_behavior: CloseBehavior::Ask,
        }
    }
}

impl NotifyConfig {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// `catch_up_minutes` clamped to a sane range (a day).
    pub fn catch_up(&self) -> chrono::TimeDelta {
        chrono::TimeDelta::minutes(i64::from(self.catch_up_minutes.min(24 * 60)))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub server: Option<ServerConfig>,
    pub ui: UiState,
    #[serde(skip_serializing_if = "PlanConfig::is_default")]
    pub plan: PlanConfig,
    #[serde(skip_serializing_if = "NotifyConfig::is_default")]
    pub notify: NotifyConfig,
}

impl AppConfig {
    /// Default location of the config file for the current user.
    pub fn default_path() -> Result<PathBuf, ConfigError> {
        directories::ProjectDirs::from("", "", "Dayflow")
            .map(|dirs| dirs.config_dir().join("config.toml"))
            .ok_or(ConfigError::NoConfigDir)
    }

    /// Loads the config, returning the default when the file does not exist.
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        match std::fs::read_to_string(path) {
            Ok(text) => Ok(toml::from_str(&text)?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(source) => Err(ConfigError::Io {
                path: path.to_owned(),
                source,
            }),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        let io_err = |source| ConfigError::Io {
            path: path.to_owned(),
            source,
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(io_err)?;
        }
        std::fs::write(path, toml::to_string_pretty(self)?).map_err(io_err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notify_defaults_and_round_trip() {
        let c = AppConfig::default();
        assert!(c.notify.enabled);
        assert_eq!(c.notify.catch_up_minutes, 15);
        assert!(!toml::to_string(&c).unwrap().contains("notify"));
        let c: AppConfig = toml::from_str(
            "[notify]\nenabled = false\ncatch_up_minutes = 0\nclose_behavior = \"background\"\n",
        )
        .unwrap();
        assert!(!c.notify.enabled);
        assert_eq!(c.notify.close_behavior, CloseBehavior::Background);
        let back: AppConfig = toml::from_str(&toml::to_string(&c).unwrap()).unwrap();
        assert_eq!(back, c);
        let junk: AppConfig = toml::from_str("[notify]\ncatch_up_minutes = 999999\n").unwrap();
        assert_eq!(junk.notify.catch_up(), chrono::TimeDelta::minutes(1440));
    }

    #[test]
    fn missing_file_gives_default() {
        let path = std::env::temp_dir().join("dayflow-test-missing/config.toml");
        assert_eq!(AppConfig::load(&path).unwrap(), AppConfig::default());
    }

    #[test]
    fn old_file_without_ui_section_still_loads() {
        let config: AppConfig = toml::from_str(
            "[server]\nurl = \"https://cal.example.com/alice/\"\nusername = \"alice\"\n",
        )
        .unwrap();
        assert_eq!(config.ui, UiState::default());
        assert_eq!(config.ui.view, ViewKind::Week);
        assert!(config.server.is_some());
        assert_eq!(config.plan.reminder, None);
        assert_eq!(config.ui.plan_days(), 1);
    }

    #[test]
    fn plan_section_reads_and_default_is_not_written() {
        let config: AppConfig =
            toml::from_str("[plan]\nreminder = \"21:00\"\n[ui]\nplan_days = 7\n").unwrap();
        assert_eq!(config.plan.reminder.as_deref(), Some("21:00"));
        assert_eq!(config.ui.plan_days(), 1);
        let text = toml::to_string_pretty(&AppConfig::default()).unwrap();
        assert!(!text.contains("plan"), "{text}");
    }

    #[test]
    fn theme_pref_reads_defaults_and_is_not_written_when_system() {
        let config: AppConfig = toml::from_str("[ui]\ntheme = \"dark\"\n").unwrap();
        assert_eq!(config.ui.theme, ThemePref::Dark);
        let text = toml::to_string_pretty(&config).unwrap();
        assert!(text.contains("theme = \"dark\""), "{text}");
        let none: AppConfig = toml::from_str("[ui]\nplan_days = 3\n").unwrap();
        assert_eq!(none.ui.theme, ThemePref::System);
        let odd: AppConfig = toml::from_str("[ui]\ntheme = \"sepia\"\n").unwrap();
        assert_eq!(odd.ui.theme, ThemePref::System);
        let text = toml::to_string_pretty(&AppConfig::default()).unwrap();
        assert!(!text.contains("theme"), "{text}");
    }

    #[test]
    fn round_trip() {
        let dir = std::env::temp_dir().join(format!("dayflow-test-{}", std::process::id()));
        let path = dir.join("config.toml");
        let config = AppConfig {
            server: Some(ServerConfig {
                url: Url::parse("https://cal.example.com/alice/").unwrap(),
                username: "alice".into(),
            }),
            ui: UiState {
                view: ViewKind::Day,
                hidden_calendars: vec![
                    Url::parse("https://cal.example.com/alice/holidays/").unwrap(),
                ],
                hidden_task_calendars: vec![
                    Url::parse("https://cal.example.com/alice/todos/").unwrap(),
                ],
                show_completed_todos: true,
                calendars_collapsed: true,
                tasks_collapsed: true,
                timezone: Some("Asia/Ho_Chi_Minh".into()),
                last_calendar: Some(Url::parse("https://cal.example.com/alice/work/").unwrap()),
                plan_today_collapsed: true,
                plan_days: 3,
                theme: ThemePref::Dark,
                sidebar_width: Some(300),
                mini_month_collapsed: true,
                window: Some(WindowGeometry {
                    x: -1200,
                    y: 40,
                    width: 1100,
                    height: 760,
                    maximized: true,
                }),
            },
            plan: PlanConfig {
                reminder: Some("21:00".into()),
            },
            notify: NotifyConfig {
                enabled: false,
                catch_up_minutes: 5,
                close_behavior: CloseBehavior::Background,
            },
        };
        config.save(&path).unwrap();
        assert_eq!(AppConfig::load(&path).unwrap(), config);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn mini_month_collapsed_is_not_written_by_default() {
        let text = toml::to_string(&AppConfig::default()).unwrap();
        assert!(!text.contains("mini_month_collapsed"), "{text}");
        let on: AppConfig = toml::from_str("[ui]\nmini_month_collapsed = true\n").unwrap();
        assert!(on.ui.mini_month_collapsed);
    }
}
