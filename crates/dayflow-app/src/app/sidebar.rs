//! UI-10 (`sidebar-resize`): the sidebar width the user drags between
//! `SIDEBAR_MIN` and `SIDEBAR_MAX`. Pure functions, tested below.

use crate::ui::kit::metrics::grid as g;

/// Drag in progress. The first move records where inside the grab zone the
/// pointer took hold, so the edge does not jump under it.
#[derive(Debug, Clone, Copy, Default)]
pub struct SidebarDrag {
    offset: Option<f32>,
}

impl SidebarDrag {
    /// Width for a cursor at window x `x`, given the current width.
    pub fn width_at(&mut self, x: f32, current: f32, window_w: f32) -> f32 {
        let offset = *self.offset.get_or_insert(x - current);
        clamp(x - offset, window_w)
    }
}

/// Upper limit: `SIDEBAR_MAX`, and the grid keeps `GRID_MIN_WIDTH` (PRP Q2).
fn max_for(window_w: f32) -> f32 {
    g::SIDEBAR_MAX
        .min(window_w - g::GRID_MIN_WIDTH)
        .max(g::SIDEBAR_MIN)
}

pub fn clamp(w: f32, window_w: f32) -> f32 {
    if !w.is_finite() {
        return g::SIDEBAR_WIDTH.clamp(g::SIDEBAR_MIN, max_for(window_w));
    }
    w.clamp(g::SIDEBAR_MIN, max_for(window_w))
}

/// Effective width from the stored config value.
pub fn width(stored: Option<u16>, window_w: f32) -> f32 {
    clamp(stored.map_or(g::SIDEBAR_WIDTH, f32::from), window_w)
}

/// Config value to store: nothing when it equals the default.
pub fn to_config(w: f32) -> Option<u16> {
    let px = w.round() as u16;
    (f32::from(px) != g::SIDEBAR_WIDTH).then_some(px)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_and_limits() {
        assert_eq!(width(None, 1200.0), 240.0);
        assert_eq!(width(Some(50), 1200.0), 200.0);
        assert_eq!(width(Some(900), 1200.0), 360.0);
        assert_eq!(width(Some(300), 1200.0), 300.0);
    }

    #[test]
    fn window_keeps_the_grid_wide() {
        // 760 - 600 = 160 < MIN: MIN wins.
        assert_eq!(width(Some(360), 760.0), 200.0);
        assert_eq!(width(Some(360), 900.0), 300.0);
        assert_eq!(width(Some(360), 960.0), 360.0);
    }

    #[test]
    fn garbage_is_default() {
        assert_eq!(clamp(f32::NAN, 1200.0), 240.0);
    }

    #[test]
    fn default_is_not_stored() {
        assert_eq!(to_config(240.0), None);
        assert_eq!(to_config(301.4), Some(301));
    }

    #[test]
    fn drag_keeps_grab_offset() {
        let mut d = SidebarDrag::default();
        // Grabbed 3px left of the edge of a 240px sidebar.
        assert_eq!(d.width_at(237.0, 240.0, 1200.0), 240.0);
        assert_eq!(d.width_at(277.0, 240.0, 1200.0), 280.0);
        assert_eq!(d.width_at(900.0, 280.0, 1200.0), 360.0);
        assert_eq!(d.width_at(10.0, 360.0, 1200.0), 200.0);
    }
}
