// Hide the console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod ui;

use tracing_subscriber::EnvFilter;

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    iced::application(app::Dayflow::new, app::Dayflow::update, app::Dayflow::view)
        .title(app::Dayflow::title)
        .theme(app::Dayflow::theme)
        .window_size((1200.0, 800.0))
        .centered()
        .run()?;
    Ok(())
}
