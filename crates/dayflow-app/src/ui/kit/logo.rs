//! Brand mark (design `docs/design/icons/`, direction A). Full-color SVG, so it
//! is not tinted like [`super::icon`]. Hand-tuned per size: 24 and 48 px.

use iced::Length;
use iced::widget::{Svg, svg};

/// Logo at `size` px (24 for the sidebar head, 32-48 for the setup card).
pub fn logo<'a>(size: f32) -> Svg<'a> {
    let bytes: &'static [u8] = if size <= 28.0 {
        include_bytes!("../../../assets/icon/dayflow-24.svg")
    } else {
        include_bytes!("../../../assets/icon/dayflow-48.svg")
    };
    svg(svg::Handle::from_memory(bytes))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
}
