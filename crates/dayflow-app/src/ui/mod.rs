//! View helpers. Each function returns a widget tree; state lives in `app`.

mod month;
mod sidebar;
mod style;

pub use month::{header, month_grid};
pub use sidebar::sidebar;
pub use style::{app_background, theme};
