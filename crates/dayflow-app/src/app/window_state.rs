//! Remember the window's bounds between runs (`[ui.window]`).
//!
//! Pure placement logic, tested below. The caller supplies the monitors, so
//! a window saved on a screen that is gone (laptop undocked) comes back
//! centred instead of off-screen.

use dayflow_core::WindowGeometry;
use iced::{Point, Size};

/// First-run size, also used when nothing is saved.
pub const DEFAULT_SIZE: Size = Size::new(1200.0, 800.0);
/// The title strip that must stay reachable to drag the window back.
const GRAB_HEIGHT: f32 = 32.0;
/// How much of the strip must lie on a monitor, horizontally.
const GRAB_WIDTH: f32 = 120.0;
/// Sanity bound used when the monitor list is unavailable.
const FAR: i32 = 30_000;

/// A monitor rectangle in logical px.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// What the window opens with. `position: None` = let the OS centre it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub size: Size,
    pub position: Option<Point>,
    pub maximized: bool,
}

pub fn restore(saved: Option<WindowGeometry>, screens: &[Screen], min: Size) -> Placement {
    let Some(g) = saved else {
        return Placement {
            size: DEFAULT_SIZE,
            position: None,
            maximized: false,
        };
    };
    let mut size = Size::new(
        (g.width as f32).max(min.width),
        (g.height as f32).max(min.height),
    );
    // Never larger than the biggest monitor (but never below the minimum).
    if let Some(max_w) = screens.iter().map(|s| s.w).reduce(f32::max) {
        size.width = size.width.min(max_w).max(min.width);
    }
    if let Some(max_h) = screens.iter().map(|s| s.h).reduce(f32::max) {
        size.height = size.height.min(max_h).max(min.height);
    }
    let (x, y) = (g.x as f32, g.y as f32);
    let visible = if screens.is_empty() {
        g.x.abs() < FAR && g.y.abs() < FAR
    } else {
        grab_strip_visible(x, y, size.width, screens)
    };
    Placement {
        size,
        position: visible.then(|| Point::new(x, y)),
        maximized: g.maximized,
    }
}

/// The top `GRAB_HEIGHT` px of the window overlap a monitor enough to grab.
fn grab_strip_visible(x: f32, y: f32, w: f32, screens: &[Screen]) -> bool {
    screens.iter().any(|s| {
        let overlap_w = (x + w).min(s.x + s.w) - x.max(s.x);
        overlap_w >= GRAB_WIDTH.min(w) && y >= s.y && y + GRAB_HEIGHT <= s.y + s.h
    })
}

/// Bounds to save; ignores the bogus sizes/positions Windows reports while
/// the window is minimized.
pub fn capture(
    pos: Option<Point>,
    size: Size,
    min: Size,
    maximized: bool,
) -> Option<WindowGeometry> {
    let pos = pos?;
    if size.width < min.width || size.height < min.height || pos.x <= -30_000.0 {
        return None;
    }
    Some(WindowGeometry {
        x: pos.x.round() as i32,
        y: pos.y.round() as i32,
        width: size.width.round() as u32,
        height: size.height.round() as u32,
        maximized,
    })
}

/// Monitors in logical px. Empty when they cannot be listed (not Windows).
#[cfg(windows)]
pub fn screens() -> Vec<Screen> {
    display_info::DisplayInfo::all()
        .map_err(|e| tracing::warn!("cannot list monitors: {e}"))
        .unwrap_or_default()
        .into_iter()
        .map(|d| {
            let k = if d.scale_factor > 0.0 {
                d.scale_factor
            } else {
                1.0
            };
            Screen {
                x: d.x as f32 / k,
                y: d.y as f32 / k,
                w: d.width as f32 / k,
                h: d.height as f32 / k,
            }
        })
        .collect()
}

#[cfg(not(windows))]
pub fn screens() -> Vec<Screen> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: Size = Size::new(960.0, 640.0);
    const MAIN: Screen = Screen {
        x: 0.0,
        y: 0.0,
        w: 1920.0,
        h: 1080.0,
    };
    const LEFT: Screen = Screen {
        x: -1920.0,
        y: 0.0,
        w: 1920.0,
        h: 1080.0,
    };

    fn geo(x: i32, y: i32, w: u32, h: u32, maximized: bool) -> WindowGeometry {
        WindowGeometry {
            x,
            y,
            width: w,
            height: h,
            maximized,
        }
    }

    #[test]
    fn nothing_saved_opens_centred_at_default_size() {
        let p = restore(None, &[MAIN], MIN);
        assert_eq!(p.size, DEFAULT_SIZE);
        assert_eq!(p.position, None);
        assert!(!p.maximized);
    }

    #[test]
    fn saved_bounds_on_a_monitor_are_restored() {
        let p = restore(Some(geo(100, 50, 1100, 700, true)), &[MAIN], MIN);
        assert_eq!(p.position, Some(Point::new(100.0, 50.0)));
        assert_eq!(p.size, Size::new(1100.0, 700.0));
        assert!(p.maximized);
    }

    #[test]
    fn monitor_left_of_primary_has_negative_coordinates() {
        let g = Some(geo(-1500, 100, 1000, 700, false));
        assert!(restore(g, &[LEFT, MAIN], MIN).position.is_some());
        assert_eq!(restore(g, &[MAIN], MIN).position, None, "monitor unplugged");
    }

    #[test]
    fn window_mostly_off_screen_but_grabbable_stays() {
        // Only 200px of the right edge sits on the monitor.
        let g = Some(geo(1720, 100, 1000, 700, false));
        assert!(restore(g, &[MAIN], MIN).position.is_some());
        let g = Some(geo(1850, 100, 1000, 700, false));
        assert_eq!(restore(g, &[MAIN], MIN).position, None);
    }

    #[test]
    fn title_strip_below_the_monitor_is_not_reachable() {
        let g = Some(geo(100, 1070, 1000, 700, false));
        assert_eq!(restore(g, &[MAIN], MIN).position, None);
    }

    #[test]
    fn size_is_clamped_to_min_and_to_the_largest_monitor() {
        let p = restore(Some(geo(0, 0, 100, 100, false)), &[MAIN], MIN);
        assert_eq!(p.size, MIN);
        let p = restore(Some(geo(0, 0, 5000, 4000, false)), &[MAIN], MIN);
        assert_eq!(p.size, Size::new(1920.0, 1080.0));
    }

    #[test]
    fn without_a_monitor_list_only_absurd_positions_are_dropped() {
        assert!(
            restore(Some(geo(-500, 20, 1000, 700, false)), &[], MIN)
                .position
                .is_some()
        );
        assert_eq!(
            restore(Some(geo(-32000, -32000, 1000, 700, false)), &[], MIN).position,
            None
        );
    }

    #[test]
    fn capture_skips_minimized_and_unknown_bounds() {
        let ok = capture(
            Some(Point::new(10.4, 20.6)),
            Size::new(1000.0, 700.0),
            MIN,
            false,
        );
        assert_eq!(ok, Some(geo(10, 21, 1000, 700, false)));
        assert_eq!(capture(None, Size::new(1000.0, 700.0), MIN, false), None);
        assert_eq!(
            capture(
                Some(Point::new(-32000.0, -32000.0)),
                Size::new(1000.0, 700.0),
                MIN,
                false
            ),
            None
        );
        assert_eq!(
            capture(Some(Point::new(0.0, 0.0)), Size::new(0.0, 0.0), MIN, false),
            None
        );
    }
}
