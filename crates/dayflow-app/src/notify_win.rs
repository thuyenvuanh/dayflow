//! Windows toast (WinRT) for an unpackaged exe (PRP `notifications`, S1).
//!
//! Windows shows a toast's app name and icon from the AppUserModelID's
//! registry entry (`HKCU\Software\Classes\AppUserModelId\<id>`), so the app
//! registers it itself at start: this also works for the portable zip, which
//! has no Start menu shortcut.

use std::path::PathBuf;

use tauri_winrt_notification::Toast as WinToast;
use windows_registry::CURRENT_USER;

use crate::notify::{APP_ID, Notifier, Toast};

/// The 256px app icon, written next to the logs so the registry can point at a file.
const ICON_PNG: &[u8] = include_bytes!("../assets/dayflow.png");

pub struct WindowsNotifier;

impl WindowsNotifier {
    pub fn new() -> Self {
        if let Err(e) = register_app_id() {
            tracing::warn!("toast app id not registered (toasts may show another name): {e}");
        }
        Self
    }
}

fn icon_path() -> Option<PathBuf> {
    directories::ProjectDirs::from("", "", "Dayflow").map(|d| d.data_local_dir().join("icon.png"))
}

fn register_app_id() -> Result<(), String> {
    let key = CURRENT_USER
        .create(format!(r"SOFTWARE\Classes\AppUserModelId\{APP_ID}"))
        .map_err(|e| e.to_string())?;
    key.set_string("DisplayName", "Dayflow")
        .map_err(|e| e.to_string())?;
    key.set_string("IconBackgroundColor", "0")
        .map_err(|e| e.to_string())?;
    if let Some(path) = icon_path() {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let same = std::fs::metadata(&path).is_ok_and(|m| m.len() == ICON_PNG.len() as u64);
        if !same {
            std::fs::write(&path, ICON_PNG).map_err(|e| e.to_string())?;
        }
        key.set_string("IconUri", path.to_string_lossy().as_ref())
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

impl Notifier for WindowsNotifier {
    fn show(&self, toast: &Toast, on_click: Box<dyn Fn() + Send + 'static>) -> Result<(), String> {
        WinToast::new(APP_ID)
            .title(&toast.title)
            .text1(&toast.line1)
            .text2(&toast.line2)
            .on_activated(move |_action| {
                on_click();
                Ok(())
            })
            .show()
            .map_err(|e| e.to_string())
    }
}
