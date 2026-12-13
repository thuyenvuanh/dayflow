// Hide the console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod cli;
mod display;
mod localtz;
mod logging;
mod notify;
#[cfg(windows)]
mod notify_win;
mod secrets;
mod sync_driver;
#[cfg(windows)]
mod tray_win;
mod ui;
mod write_driver;

fn main() -> anyhow::Result<()> {
    let _log_guard = logging::init();

    let (launch, unknown) = cli::parse(std::env::args().skip(1));
    if !unknown.is_empty() {
        // No console in release builds: the log is the only place to say so.
        tracing::warn!("ignoring unknown arguments: {unknown:?}");
    }

    match launch {
        cli::Launch::ForgetCredentials => {
            forget_credentials();
            Ok(())
        }
        cli::Launch::Gallery => run_gallery(),
        cli::Launch::Normal => run_app(false),
        cli::Launch::Minimized => run_app(true),
    }
}

/// OPS-4: called by the uninstaller when the owner chooses to remove their
/// data. Always exits successfully so a broken store never blocks uninstall.
fn forget_credentials() {
    let config = dayflow_core::AppConfig::default_path()
        .and_then(|p| dayflow_core::AppConfig::load(&p))
        .map_err(|e| tracing::warn!("forget-credentials: no config: {e}"))
        .unwrap_or_default();
    let result = secrets::default_store()
        .and_then(|store| secrets::forget(store.as_ref(), config.server.as_ref()));
    match result {
        Ok(true) => tracing::info!("forget-credentials: saved password removed"),
        Ok(false) => tracing::info!("forget-credentials: no server configured"),
        Err(e) => tracing::warn!("forget-credentials: {e}"),
    }
}

#[cfg(debug_assertions)]
fn run_gallery() -> anyhow::Result<()> {
    use ui::kit::gallery::Gallery;
    iced::application(Gallery::new, Gallery::update, Gallery::view)
        .title(Gallery::title)
        .theme(Gallery::theme)
        .subscription(Gallery::subscription)
        .default_font(ui::kit::typography::default_font())
        .window_size((1280.0, 1760.0))
        .centered()
        .run()?;
    Ok(())
}

/// The gallery is a dev tool; release builds start the app instead.
#[cfg(not(debug_assertions))]
fn run_gallery() -> anyhow::Result<()> {
    run_app(false)
}

/// `minimized`: autostart at sign-in (OPS-4). The window opens, then is
/// minimized to the taskbar right away; sync starts as usual.
fn run_app(minimized: bool) -> anyhow::Result<()> {
    let boot = move || {
        let (app, task) = app::Dayflow::new();
        if !minimized {
            return (app, task);
        }
        let minimize =
            iced::window::latest().and_then(|id| iced::window::minimize::<app::Message>(id, true));
        (app, iced::Task::batch([minimize, task]))
    };
    iced::application(boot, app::Dayflow::update, app::Dayflow::view)
        .title(app::Dayflow::title)
        .theme(app::Dayflow::theme)
        .subscription(app::Dayflow::subscription)
        .default_font(ui::kit::typography::default_font())
        .window(window_settings())
        .run()?;
    Ok(())
}

/// UI-9: borderless window; the header draws the caption buttons.
fn window_settings() -> iced::window::Settings {
    use ui::kit::metrics::window as w;
    let settings = iced::window::Settings {
        size: iced::Size::new(1200.0, 800.0),
        min_size: Some(iced::Size::new(w::MIN_WIDTH, w::MIN_HEIGHT)),
        position: iced::window::Position::Centered,
        decorations: false,
        // PRP notifications: the app decides (hide to the tray or quit).
        exit_on_close_request: false,
        icon: window_icon(),
        ..Default::default()
    };
    #[cfg(windows)]
    let settings = iced::window::Settings {
        // PRP titlebar Q2: let DWM draw the shadow and Windows 11 corners.
        platform_specific: iced::window::settings::PlatformSpecific {
            undecorated_shadow: true,
            corner_preference: iced::window::settings::platform::CornerPreference::Round,
            ..Default::default()
        },
        ..settings
    };
    settings
}

/// OPS-3: title bar / taskbar icon (64x64 RGBA from `scripts/gen-app-icon.sh`).
fn window_icon() -> Option<iced::window::Icon> {
    const RGBA: &[u8] = include_bytes!("../assets/dayflow-64.rgba");
    iced::window::icon::from_rgba(RGBA.to_vec(), 64, 64)
        .map_err(|e| tracing::warn!("window icon: {e}"))
        .ok()
}
