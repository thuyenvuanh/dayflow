//! Sizes shared by controls and, later, by the week grid.

use iced::Color;

pub const RADIUS_SMALL: f32 = 3.0;
pub const RADIUS_MEDIUM: f32 = 6.0;
pub const RADIUS_LARGE: f32 = 12.0;

/// Control heights.
pub const CONTROL_SMALL: f32 = 28.0;
pub const CONTROL_MEDIUM: f32 = 32.0;

/// App mark in the sidebar top (UI-9).
pub const ICON_APP: f32 = 20.0;

pub const SPACE_HALF: f32 = 2.0;
pub const SPACE_1: f32 = 4.0;
pub const SPACE_2: f32 = 8.0;
pub const SPACE_3: f32 = 12.0;
pub const SPACE_4: f32 = 16.0;
pub const SPACE_6: f32 = 24.0;
/// Gap between month-grid cells.
pub const GRID_GAP: f32 = 6.0;

pub const DIALOG_WIDTH: f32 = 480.0;
/// The conflict dialog's three-column table needs more room.
pub const DIALOG_WIDE: f32 = 640.0;
/// Taller dialogs scroll their body.
pub const DIALOG_MAX_HEIGHT: f32 = 760.0;

/// Event form (UI-7): the "Bắt đầu"/"Kết thúc" label column and the time field.
pub mod form {
    pub const ROW_LABEL: f32 = 72.0;
    pub const TIME_FIELD: f32 = 96.0;
    /// "Tuỳ chỉnh" travel minutes.
    pub const MINUTES_FIELD: f32 = 120.0;
    /// Date picker: day cell (square).
    pub const DAY_CELL: f32 = 32.0;
    /// Conflict table: first column.
    pub const FIELD_COLUMN: f32 = 140.0;
}
pub const NOTICE_WIDTH: f32 = 400.0;

/// ToggleSwitch (UI-11): 40x22 track, 16px knob.
pub const TOGGLE_WIDTH: f32 = 40.0;
pub const TOGGLE_HEIGHT: f32 = 22.0;
pub const TOGGLE_KNOB: f32 = 16.0;

/// Settings dialog (UI-11): at most 760x560, 180px section list.
pub mod settings {
    pub const WIDTH: f32 = 760.0;
    pub const HEIGHT: f32 = 560.0;
    /// Kept clear of the window: 32px each side, 80px above and below.
    pub const MARGIN_X: f32 = 32.0;
    pub const MARGIN_Y: f32 = 80.0;
    pub const NAV_WIDTH: f32 = 180.0;
    pub const ROW_MIN: f32 = 56.0;
    pub const SELECT_WIDTH: f32 = 280.0;
    pub const TIME_WIDTH: f32 = 88.0;
    /// Height of the timezone list in its popup.
    pub const TZ_LIST_HEIGHT: f32 = 220.0;
}

/// Week grid constants (drawn by `week-view`, defined here so they live with the tokens).
/// UI-12 mini month (sidebar): fixed block height 244 open / 52 collapsed.
pub mod mini {
    pub const HEAD: f32 = 32.0;
    pub const WEEKDAYS: f32 = 24.0;
    pub const CELL: f32 = 28.0;
    pub const TODAY_DOT: f32 = 24.0;
    pub const TOGGLE: f32 = 20.0;
    /// ‹ › buttons (IconButton small).
    pub const BUTTON: f32 = 28.0;
    /// Below this block width the title drops from 16 to 14px.
    pub const NARROW: f32 = 180.0;
    pub const NARROW_TITLE: f32 = 14.0;
    pub const NARROW_TITLE_LINE: f32 = 20.0;
}

pub mod grid {
    pub const HOUR_HEIGHT: f32 = 48.0;
    pub const SNAP: f32 = 12.0;
    pub const TIME_COLUMN: f32 = 56.0;
    /// Default sidebar width (UI-10: the user can drag it between MIN and MAX).
    pub const SIDEBAR_WIDTH: f32 = 240.0;
    pub const SIDEBAR_MIN: f32 = 200.0;
    pub const SIDEBAR_MAX: f32 = 360.0;
    /// Grab zone around the sidebar's right edge.
    pub const SIDEBAR_HANDLE: f32 = 6.0;
    /// The week grid always keeps at least this width.
    pub const GRID_MIN_WIDTH: f32 = 600.0;
    pub const HEADER_HEIGHT: f32 = 56.0;
    pub const DAY_HEADER_HEIGHT: f32 = 48.0;
    pub const CHIP_BAR: f32 = 3.0;
    /// Space under every chip, and between side-by-side columns.
    pub const CHIP_GAP_BELOW: f32 = 1.0;
    pub const COLUMN_GAP: f32 = 2.0;
    /// 15 minutes at `HOUR_HEIGHT`.
    pub const MIN_CHIP_HEIGHT: f32 = 12.0;
    pub const TRAVEL_MIN_HEIGHT: f32 = 12.0;
    pub const CHIP_PAD_X: f32 = 8.0;
    pub const CHIP_PAD_Y: f32 = 2.0;
    pub const CHIP_LINE: f32 = 15.0;
    pub const CHIP_TEXT: f32 = 12.0;
    pub const HOUR_LABEL_TEXT: f32 = 12.0;
    pub const WORK_START_HOUR: u16 = 8;
    pub const WORK_END_HOUR: u16 = 18;
    pub const NOW_LINE: f32 = 2.0;
    pub const NOW_DOT: f32 = 8.0;
    pub const ALL_DAY_ROW: f32 = 22.0;
    pub const ALL_DAY_PAD: f32 = 4.0;
    pub const ALL_DAY_MAX_ROWS: u8 = 3;
    pub const DAY_BADGE: f32 = 24.0;
    /// Task rows (design v6 RemSpec): row height, tick diameter and ring, hit area.
    pub const TODO_ROW: f32 = 22.0;
    pub const TODO_TICK: f32 = 14.0;
    pub const TODO_TICK_RING: f32 = 1.5;
    pub const TODO_HIT: f32 = 22.0;
    pub const TODO_PAD_L: f32 = 4.0;
    pub const TODO_PAD_R: f32 = 6.0;
    pub const TODO_GAP: f32 = 6.0;
    /// Below this row width the due time is not drawn.
    pub const TODO_TIME_MIN_WIDTH: f32 = 150.0;
    /// Dashed 30-minute line: dash and gap.
    pub const DASH: f32 = 3.0;
    /// INT-3: bottom grab zone of a chip; short (15-minute) chips get less.
    pub const EDGE_GRAB: f32 = 6.0;
    pub const EDGE_GRAB_SHORT: f32 = 4.0;
    /// INT-2: a drag this close to the top/bottom of the body scrolls it...
    pub const AUTOSCROLL_EDGE: f32 = 32.0;
    /// ...by this much per frame.
    pub const AUTOSCROLL_STEP: f32 = 8.0;
    /// Plan mode: "Hôm nay" column, its own time column included (PLAN-1 design).
    pub const PLAN_TODAY_WIDTH: f32 = 300.0;
    /// Plan mode: "Hôm nay" collapsed to a strip.
    pub const PLAN_COLLAPSED_WIDTH: f32 = 44.0;
    /// Plan mode: row of column titles above the all-day strip.
    pub const PLAN_TITLE_HEIGHT: f32 = 56.0;
}

pub fn alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

/// UI-9: window chrome drawn by the app (`decorations: false`).
pub mod window {
    /// One caption button (Thu nhỏ / Phóng to / Đóng).
    pub const BUTTON_W: f32 = 46.0;
    /// Caption glyph box.
    pub const ICON: f32 = 10.0;
    /// Invisible grab zone around the window for resizing.
    pub const RESIZE_BORDER: f32 = 6.0;
    /// Setup screen has no header: a thin strip carries the buttons.
    pub const STRIP_HEIGHT: f32 = 32.0;
    /// Smallest window the layout survives (`min_size`).
    pub const MIN_WIDTH: f32 = 960.0;
    pub const MIN_HEIGHT: f32 = 640.0;
    /// Header steps (window width, px): below each, one more control folds away.
    pub const FULL_HEADER: f32 = 1244.0;
    pub const SHORT_PLAN_BUTTON: f32 = 1137.0;
    pub const SHORT_VIEW_SWITCH: f32 = 1100.0;
}
