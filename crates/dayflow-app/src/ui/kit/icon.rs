//! Octicons 16px (MIT, see `icons/LICENSE`), embedded and tinted by token color.

use iced::widget::{Svg, svg};
use iced::{Color, Length};

/// Octicons used by the design (v1). Add an icon = add a file + a variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    Plus,
    ChevronLeft,
    ChevronRight,
    ChevronUp,
    ChevronDown,
    TriangleDown,
    Check,
    CheckCircle,
    X,
    XCircle,
    Alert,
    Sync,
    Clock,
    Calendar,
    Bell,
    Gear,
    Lock,
    Eye,
    EyeClosed,
    Stop,
    ArrowUpRight,
    Location,
    Note,
    Trash,
    Pencil,
    Copy,
    Sun,
    Moon,
    DeviceDesktop,
    /// Not an Octicon (it has no vehicle): Lucide `car`, ISC (see `icons/LICENSE-LUCIDE`).
    Car,
    Person,
}

impl Icon {
    pub const ALL: [Icon; 31] = [
        Icon::Plus,
        Icon::ChevronLeft,
        Icon::ChevronRight,
        Icon::ChevronUp,
        Icon::ChevronDown,
        Icon::TriangleDown,
        Icon::Check,
        Icon::CheckCircle,
        Icon::X,
        Icon::XCircle,
        Icon::Alert,
        Icon::Sync,
        Icon::Clock,
        Icon::Calendar,
        Icon::Bell,
        Icon::Gear,
        Icon::Lock,
        Icon::Eye,
        Icon::EyeClosed,
        Icon::Stop,
        Icon::ArrowUpRight,
        Icon::Location,
        Icon::Note,
        Icon::Trash,
        Icon::Pencil,
        Icon::Copy,
        Icon::Sun,
        Icon::Moon,
        Icon::DeviceDesktop,
        Icon::Car,
        Icon::Person,
    ];

    /// Octicons name, e.g. `chevron-left`.
    pub fn name(self) -> &'static str {
        match self {
            Icon::Plus => "plus",
            Icon::ChevronLeft => "chevron-left",
            Icon::ChevronRight => "chevron-right",
            Icon::ChevronUp => "chevron-up",
            Icon::ChevronDown => "chevron-down",
            Icon::TriangleDown => "triangle-down",
            Icon::Check => "check",
            Icon::CheckCircle => "check-circle",
            Icon::X => "x",
            Icon::XCircle => "x-circle",
            Icon::Alert => "alert",
            Icon::Sync => "sync",
            Icon::Clock => "clock",
            Icon::Calendar => "calendar",
            Icon::Bell => "bell",
            Icon::Gear => "gear",
            Icon::Lock => "lock",
            Icon::Eye => "eye",
            Icon::EyeClosed => "eye-closed",
            Icon::Stop => "stop",
            Icon::ArrowUpRight => "arrow-up-right",
            Icon::Location => "location",
            Icon::Note => "note",
            Icon::Trash => "trash",
            Icon::Pencil => "pencil",
            Icon::Copy => "copy",
            Icon::Sun => "sun",
            Icon::Moon => "moon",
            Icon::DeviceDesktop => "device-desktop",
            Icon::Car => "car",
            Icon::Person => "person",
        }
    }

    pub(crate) fn bytes(self) -> &'static [u8] {
        match self {
            Icon::Plus => include_bytes!("icons/plus.svg"),
            Icon::ChevronLeft => include_bytes!("icons/chevron-left.svg"),
            Icon::ChevronRight => include_bytes!("icons/chevron-right.svg"),
            Icon::ChevronUp => include_bytes!("icons/chevron-up.svg"),
            Icon::ChevronDown => include_bytes!("icons/chevron-down.svg"),
            Icon::TriangleDown => include_bytes!("icons/triangle-down.svg"),
            Icon::Check => include_bytes!("icons/check.svg"),
            Icon::CheckCircle => include_bytes!("icons/check-circle.svg"),
            Icon::X => include_bytes!("icons/x.svg"),
            Icon::XCircle => include_bytes!("icons/x-circle.svg"),
            Icon::Alert => include_bytes!("icons/alert.svg"),
            Icon::Sync => include_bytes!("icons/sync.svg"),
            Icon::Clock => include_bytes!("icons/clock.svg"),
            Icon::Calendar => include_bytes!("icons/calendar.svg"),
            Icon::Bell => include_bytes!("icons/bell.svg"),
            Icon::Gear => include_bytes!("icons/gear.svg"),
            Icon::Lock => include_bytes!("icons/lock.svg"),
            Icon::Eye => include_bytes!("icons/eye.svg"),
            Icon::EyeClosed => include_bytes!("icons/eye-closed.svg"),
            Icon::Stop => include_bytes!("icons/stop.svg"),
            Icon::ArrowUpRight => include_bytes!("icons/arrow-up-right.svg"),
            Icon::Location => include_bytes!("icons/location.svg"),
            Icon::Note => include_bytes!("icons/note.svg"),
            Icon::Trash => include_bytes!("icons/trash.svg"),
            Icon::Pencil => include_bytes!("icons/pencil.svg"),
            Icon::Copy => include_bytes!("icons/copy.svg"),
            Icon::Sun => include_bytes!("icons/sun.svg"),
            Icon::Moon => include_bytes!("icons/moon.svg"),
            Icon::DeviceDesktop => include_bytes!("icons/device-desktop.svg"),
            Icon::Car => include_bytes!("icons/car.svg"),
            Icon::Person => include_bytes!("icons/person.svg"),
        }
    }
}

/// `size` is 12 (chips, travel) or 16. `color` is a token color.
pub fn icon<'a>(icon: Icon, size: f32, color: Color) -> Svg<'a> {
    svg(svg::Handle::from_memory(icon.bytes()))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_, _| svg::Style { color: Some(color) })
}

/// Icon tinted by a token of the active theme (follows light/dark).
pub fn tinted<'a>(icon: Icon, size: f32, token: fn(&super::tokens::Tokens) -> Color) -> Svg<'a> {
    svg(svg::Handle::from_memory(icon.bytes()))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |t: &iced::Theme, _| svg::Style {
            color: Some(token(super::theme::tokens(t))),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_a_16px_svg() {
        for i in Icon::ALL {
            let s = std::str::from_utf8(i.bytes()).expect("utf8 svg");
            assert!(
                s.contains("<svg") && s.contains("viewBox=\"0 0 16 16\""),
                "{}",
                i.name()
            );
        }
    }
}
