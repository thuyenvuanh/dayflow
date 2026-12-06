// Hide the console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod logging;
mod secrets;
mod ui;

fn main() -> anyhow::Result<()> {
    let _log_guard = logging::init();

    iced::application(app::Dayflow::new, app::Dayflow::update, app::Dayflow::view)
        .title(app::Dayflow::title)
        .theme(app::Dayflow::theme)
        .window_size((1200.0, 800.0))
        .centered()
        .run()?;
    Ok(())
}
