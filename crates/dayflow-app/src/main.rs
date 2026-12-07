// Hide the console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod display;
mod localtz;
mod logging;
mod secrets;
mod sync_driver;
mod ui;

fn main() -> anyhow::Result<()> {
    let _log_guard = logging::init();

    #[cfg(debug_assertions)]
    if std::env::args().any(|a| a == "--gallery") {
        use ui::kit::gallery::Gallery;
        iced::application(Gallery::new, Gallery::update, Gallery::view)
            .title(Gallery::title)
            .theme(Gallery::theme)
            .subscription(Gallery::subscription)
            .default_font(ui::kit::typography::default_font())
            .window_size((1280.0, 1760.0))
            .centered()
            .run()?;
        return Ok(());
    }

    iced::application(app::Dayflow::new, app::Dayflow::update, app::Dayflow::view)
        .title(app::Dayflow::title)
        .theme(app::Dayflow::theme)
        .subscription(app::Dayflow::subscription)
        .default_font(ui::kit::typography::default_font())
        .window_size((1200.0, 800.0))
        .centered()
        .run()?;
    Ok(())
}
