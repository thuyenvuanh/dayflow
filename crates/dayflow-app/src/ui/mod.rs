//! View helpers. Each function returns a widget tree; state lives in `app`.
//! Colors, type sizes and control metrics come from [`kit`] only.

pub mod kit;
mod month;
mod sidebar;

pub use month::{header, month_grid};
pub use sidebar::sidebar;
