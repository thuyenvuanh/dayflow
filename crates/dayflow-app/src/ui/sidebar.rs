use dayflow_core::ServerConfig;
use iced::widget::{column, container};
use iced::{Element, Fill};

use super::kit::{surface, typography as ty};

pub fn sidebar<'a, Message: 'a>(server: Option<&ServerConfig>) -> Element<'a, Message> {
    let status = match server {
        Some(s) => format!("{}@{}", s.username, s.url.host_str().unwrap_or("?")),
        None => "Chưa cấu hình server".to_string(),
    };

    container(
        column![
            ty::title_medium("Dayflow"),
            ty::small(status).style(surface::muted),
            ty::body("Lịch"),
            ty::small("(chưa có lịch)").style(surface::muted),
        ]
        .spacing(12),
    )
    .padding(16)
    .width(kit_metrics::SIDEBAR_WIDTH)
    .height(Fill)
    .style(surface::panel)
    .into()
}

use super::kit::metrics::grid as kit_metrics;
