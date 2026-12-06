//! Sizes shared by controls and, later, by the week grid.

use iced::Color;

pub const RADIUS_SMALL: f32 = 3.0;
pub const RADIUS_MEDIUM: f32 = 6.0;
pub const RADIUS_LARGE: f32 = 12.0;

/// Control heights.
pub const CONTROL_SMALL: f32 = 28.0;
pub const CONTROL_MEDIUM: f32 = 32.0;

pub const SPACE_1: f32 = 4.0;
pub const SPACE_2: f32 = 8.0;
pub const SPACE_3: f32 = 12.0;
pub const SPACE_4: f32 = 16.0;
pub const SPACE_6: f32 = 24.0;
/// Gap between month-grid cells.
pub const GRID_GAP: f32 = 6.0;

pub const DIALOG_WIDTH: f32 = 480.0;
pub const NOTICE_WIDTH: f32 = 400.0;

/// Week grid constants (drawn by `week-view`, defined here so they live with the tokens).
pub mod grid {
    pub const HOUR_HEIGHT: f32 = 48.0;
    pub const SNAP: f32 = 12.0;
    pub const TIME_COLUMN: f32 = 56.0;
    pub const SIDEBAR_WIDTH: f32 = 240.0;
    pub const HEADER_HEIGHT: f32 = 56.0;
    pub const DAY_HEADER_HEIGHT: f32 = 48.0;
    pub const CHIP_BAR: f32 = 3.0;
}

pub fn alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}
