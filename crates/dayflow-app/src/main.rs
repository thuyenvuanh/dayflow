// Hide the console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod autostart;
mod cli;
mod display;
mod localtz;
mod logging;
mod memory;
mod notify;
#[cfg(windows)]
mod notify_win;
mod secrets;
mod single_instance;
#[cfg(windows)]
mod splash_win;
mod startup;
mod sync_driver;
#[cfg(windows)]
mod tray_win;
mod ui;
mod write_driver;

fn main() -> anyhow::Result<()> {
    prefer_low_power_gpu();
    startup::begin();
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
        cli::Launch::Normal if single_instance::another_is_running(true) => Ok(()),
        cli::Launch::Minimized if single_instance::another_is_running(false) => Ok(()),
        cli::Launch::Normal => run_app(false),
        cli::Launch::Minimized => run_app(true),
    }
}

/// OPS-6 / PERF-8 (ADR D12): iced asks wgpu for the high-performance adapter,
/// which wakes the discrete GPU of a dual-GPU laptop for a calendar. wgpu reads
/// `WGPU_POWER_PREF` when the window's renderer starts; a value the user set
/// wins.
fn prefer_low_power_gpu() {
    const VAR: &str = "WGPU_POWER_PREF";
    if std::env::var_os(VAR).is_none() {
        // SAFETY: first statement of `main`; no other thread exists yet (the
        // log writer, tokio and iced start after), so nothing reads the
        // environment concurrently.
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var(VAR, "low");
        }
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

/// `minimized`: autostart at sign-in (OPS-4). With the tray icon the app starts
/// without a window; otherwise the window opens, then is minimized to the
/// taskbar right away. Sync starts as usual.
fn run_app(minimized: bool) -> anyhow::Result<()> {
    let config = dayflow_core::AppConfig::default_path()
        .ok()
        .and_then(|p| dayflow_core::AppConfig::load(&p).ok())
        .unwrap_or_default();
    // OPS-8: the window stays invisible until the GPU renderer is ready; show
    // the splash meanwhile. Not for autostart (nobody is looking).
    if !minimized {
        startup::show_splash(config.ui.theme);
    }
    // A daemon, not an application: hiding to the tray closes the window,
    // which drops the GPU renderer (most of the memory); the app keeps running
    // and a tray click opens a new window.
    let boot = move || {
        let (mut app, task) = app::Dayflow::new();
        // Autostart with a tray icon: stay in the tray with the window opened
        // hidden, so the first tray click shows it at once (OPS-7). Without a
        // tray, minimize to the taskbar.
        if minimized && app.start_in_tray() {
            let settings = iced::window::Settings {
                visible: false,
                ..window_settings(&config.ui)
            };
            let (_, open) = iced::window::open(settings);
            let open = open.map(|_| app::Message::WindowOpened);
            let background = app.schedule_background();
            return (app, iced::Task::batch([open, task, background]));
        }
        let (id, open) = iced::window::open(window_settings(&config.ui));
        let mut open = open.map(|_| app::Message::WindowOpened);
        if minimized {
            open = open.chain(iced::window::minimize::<app::Message>(id, true));
        }
        (app, iced::Task::batch([open, task]))
    };
    iced::daemon(boot, app::Dayflow::update, daemon_view)
        .title(daemon_title)
        .theme(daemon_theme)
        .subscription(app::Dayflow::subscription)
        .default_font(ui::kit::typography::default_font())
        .run()?;
    Ok(())
}

fn daemon_view(app: &app::Dayflow, _: iced::window::Id) -> iced::Element<'_, app::Message> {
    app.view()
}

fn daemon_title(app: &app::Dayflow, _: iced::window::Id) -> String {
    app.title()
}

fn daemon_theme(app: &app::Dayflow, _: iced::window::Id) -> iced::Theme {
    app.theme()
}

/// UI-9: borderless window; the header draws the caption buttons. Bounds come
/// from `[ui.window]` (last run), kept on a monitor that still exists.
pub(crate) fn window_settings(ui: &dayflow_core::UiState) -> iced::window::Settings {
    use ui::kit::metrics::window as w;
    let min = iced::Size::new(w::MIN_WIDTH, w::MIN_HEIGHT);
    let place = app::window_state::restore(ui.window, &app::window_state::screens(), min);
    let settings = iced::window::Settings {
        size: place.size,
        min_size: Some(min),
        position: place.position.map_or(
            iced::window::Position::Centered,
            iced::window::Position::Specific,
        ),
        maximized: place.maximized,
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
