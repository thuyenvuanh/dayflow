//! "Primer for iced": the only place that may pick colors, type sizes, borders
//! and shadows. Views elsewhere compose these components.
//!
//! Pattern: component = function/builder returning `Element`; state (focus,
//! open menus, spinner clock, notices) lives in `app`. Style closures read
//! tokens through [`tokens`]`(&Theme)`.

// The kit is a library for screens that land in later PRPs (`week-view`,
// `event-form`); unused items are expected until then.
#![allow(dead_code)]

pub mod action_list;
pub mod anchored;
pub mod banner;
pub mod blankslate;
pub mod button;
pub mod calendar;
pub mod checkbox;
pub mod date_picker;
pub mod dialog;
pub mod focus;
pub mod icon;
pub mod input;
pub mod label;
pub mod logo;
pub mod metrics;
pub mod mini_month;
pub mod nav_list;
pub mod notice;
pub mod popover;
pub mod segmented;
pub mod select;
pub mod spinner;
pub mod splash;
pub mod surface;
pub mod table;
pub mod theme;
pub mod toggle;
pub mod tokens;
pub mod tooltip;
pub mod typography;
pub mod window_controls;

#[cfg(test)]
mod export_test;

#[cfg(debug_assertions)]
pub mod gallery;

pub use theme::{Mode, theme};
