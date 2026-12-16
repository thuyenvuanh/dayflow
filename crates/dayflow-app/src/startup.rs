//! OPS-8 (PRP `splash`): startup timings in the log (SPL-1) and the splash
//! shown until the window's first frame (SPL-2, SPL-3).
//!
//! iced keeps a new window invisible until its GPU renderer is ready, which
//! can take about a second on a cold Windows start. The splash is a plain
//! Win32 window (`splash_win`), so it shows before wgpu starts; the app closes
//! it once the window has presented its first frame.
//!
//! Every log line starts with `startup:` and carries `ms` since `main` began.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use dayflow_core::ThemePref;

static START: OnceLock<Instant> = OnceLock::new();
static SPLASH_OPEN: AtomicBool = AtomicBool::new(false);
static WINDOW_LOGGED: AtomicBool = AtomicBool::new(false);
static EVENTS_LOGGED: AtomicBool = AtomicBool::new(false);
static SPLASH: Mutex<Option<Splash>> = Mutex::new(None);

#[cfg(windows)]
type Splash = crate::splash_win::Splash;
/// No splash off Windows (dev only).
#[cfg(not(windows))]
struct Splash;

/// Marks the start of the process; call first thing in `main`.
pub fn begin() {
    START.get_or_init(Instant::now);
}

fn ms() -> String {
    let elapsed = START.get().map(Instant::elapsed).unwrap_or_default();
    format!("{:.0}", elapsed.as_secs_f64() * 1000.0)
}

/// Logs once per flag.
fn log_once(flag: &AtomicBool, what: &str) {
    if !flag.swap(true, Ordering::Relaxed) {
        tracing::info!(ms = ms(), "startup: {what}");
    }
}

/// SPL-2: shows the splash (Windows only) in the app's theme; `System` asks
/// Windows (`AppsUseLightTheme`).
pub fn show_splash(theme: ThemePref) {
    let dark = is_dark(theme, system_light);
    #[cfg(windows)]
    let splash = crate::splash_win::Splash::show(dark);
    #[cfg(not(windows))]
    let splash: Option<Splash> = {
        let _ = dark;
        None
    };
    let Some(splash) = splash else {
        tracing::info!(ms = ms(), "startup: no splash");
        return;
    };
    if let Ok(mut slot) = SPLASH.lock() {
        *slot = Some(splash);
        SPLASH_OPEN.store(true, Ordering::Relaxed);
        tracing::info!(ms = ms(), "startup: splash shown");
    }
}

/// The splash is still up: the app listens for the first frame.
pub fn splash_open() -> bool {
    SPLASH_OPEN.load(Ordering::Relaxed)
}

/// The window was created and made visible (iced `Opened`).
pub fn window_shown() {
    log_once(&WINDOW_LOGGED, "window shown");
}

/// SPL-3: the window drew its first frame; close the splash now (not before,
/// so there is never an empty moment).
pub fn first_frame() {
    if !SPLASH_OPEN.swap(false, Ordering::Relaxed) {
        return;
    }
    // Dropping the splash closes its window and joins its thread.
    if let Ok(mut slot) = SPLASH.lock() {
        *slot = None;
    }
    tracing::info!(ms = ms(), "startup: first frame, splash closed");
}

/// The first rebuild that has events to show.
pub fn events_shown() {
    log_once(&EVENTS_LOGGED, "events shown");
}

/// Dark splash for the saved theme; `System` asks Windows (light when unknown).
fn is_dark(theme: ThemePref, system_light: impl FnOnce() -> Option<bool>) -> bool {
    match theme {
        ThemePref::Light => false,
        ThemePref::Dark => true,
        ThemePref::System => !system_light().unwrap_or(true),
    }
}

/// `HKCU\...\Themes\Personalize\AppsUseLightTheme` (1 = light, 0 = dark).
#[cfg(windows)]
fn system_light() -> Option<bool> {
    windows_registry::CURRENT_USER
        .open(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|key| key.get_u32("AppsUseLightTheme"))
        .ok()
        .map(|v| v != 0)
}

#[cfg(not(windows))]
fn system_light() -> Option<bool> {
    None
}

/// Physical rectangle `(x, y, width, height)`.
#[cfg_attr(not(windows), allow(dead_code))]
pub type Rect = (i32, i32, i32, i32);

/// Where the splash goes: centred in `work` (the monitor's work area, without
/// the taskbar), `scale` x the logical splash size.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn splash_rect(work: Rect, scale: f32) -> Rect {
    use crate::ui::kit::splash::{HEIGHT, WIDTH};
    let w = (WIDTH * scale).round() as i32;
    let h = (HEIGHT * scale).round() as i32;
    let (x, y, ww, wh) = work;
    (x + (ww - w) / 2, y + (wh - h) / 2, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_choice() {
        assert!(!is_dark(ThemePref::Light, || Some(false)));
        assert!(is_dark(ThemePref::Dark, || Some(true)));
        assert!(is_dark(ThemePref::System, || Some(false)));
        assert!(!is_dark(ThemePref::System, || Some(true)));
        assert!(!is_dark(ThemePref::System, || None));
    }

    #[test]
    fn centred_in_the_work_area() {
        // Design: 1920 x 1080 at 100 %, taskbar 48 px -> (780, 406).
        assert_eq!(splash_rect((0, 0, 1920, 1032), 1.0), (780, 406, 360, 220));
        // Second monitor left of the main one, 150 %.
        assert_eq!(
            splash_rect((-2560, 0, 2560, 1392), 1.5),
            (-2560 + 1010, 531, 540, 330)
        );
    }

    #[test]
    fn first_frame_without_splash_is_harmless() {
        first_frame();
        assert!(!splash_open());
    }
}
