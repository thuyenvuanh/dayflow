use dayflow_core::ServerConfig;
use iced::widget::{column, container, text};
use iced::{Element, Fill};

use super::style;

pub fn sidebar<'a, Message: 'a>(server: Option<&ServerConfig>) -> Element<'a, Message> {
    let status = match server {
        Some(s) => format!("{}@{}", s.username, s.url.host_str().unwrap_or("?")),
        None => "Chưa cấu hình server".to_string(),
    };

    container(
        column![
            text("Dayflow").size(24),
            text(status).size(13).color(style::MUTED_TEXT),
            text("Lịch").size(14),
            text("(chưa có lịch)").size(13).color(style::MUTED_TEXT),
        ]
        .spacing(12),
    )
    .padding(20)
    .width(240)
    .height(Fill)
    .style(style::sidebar_panel)
    .into()
}
