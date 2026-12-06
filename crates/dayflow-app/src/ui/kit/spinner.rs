//! Spinner: a rotating arc drawn on a canvas. The angle comes from [`SpinnerClock`]
//! (app state), so nothing redraws when no spinner is on screen: the app only
//! subscribes to `window::frames()` while [`SpinnerClock::needed`] is true.

use std::f32::consts::TAU;
use std::time::{Duration, Instant};

use iced::mouse;
use iced::widget::canvas::{self, Canvas, Path, Stroke, path::Arc};
use iced::{Color, Length, Point, Rectangle, Renderer, Theme};

use super::theme::tokens;

/// Seconds per revolution (`df-spin`: 0.9s linear).
const PERIOD: f32 = 0.9;

#[derive(Debug, Clone, Copy)]
pub struct SpinnerClock {
    start: Instant,
}

impl SpinnerClock {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
        }
    }

    /// Rotation in radians at `now`.
    pub fn angle(&self, now: Instant) -> f32 {
        angle_at(now.saturating_duration_since(self.start))
    }
}

impl Default for SpinnerClock {
    fn default() -> Self {
        Self::new()
    }
}

pub fn angle_at(elapsed: Duration) -> f32 {
    (elapsed.as_secs_f32() % PERIOD) / PERIOD * TAU
}

type ColorFn<'a> = Box<dyn Fn(&Theme) -> Color + 'a>;

pub struct Spinner<'a> {
    angle: f32,
    size: f32,
    color: ColorFn<'a>,
}

pub fn spinner<'a>(angle: f32, size: f32) -> Spinner<'a> {
    Spinner {
        angle,
        size,
        color: Box::new(|theme| tokens(theme).fg_muted),
    }
}

impl<'a> Spinner<'a> {
    pub fn style(mut self, f: impl Fn(&Theme) -> Color + 'a) -> Self {
        self.color = Box::new(f);
        self
    }
}

impl<'a, M> canvas::Program<M> for Spinner<'a> {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let c = Point::new(bounds.width / 2.0, bounds.height / 2.0);
        let w = (bounds.width / 8.0).max(2.0);
        let r = bounds.width / 2.0 - w / 2.0;
        let color = (self.color)(theme);
        // Faint full ring, solid quarter arc on top.
        frame.stroke(
            &Path::circle(c, r),
            Stroke::default()
                .with_width(w)
                .with_color(Color { a: 0.25, ..color }),
        );
        let arc = Path::new(|b| {
            b.arc(Arc {
                center: c,
                radius: r,
                start_angle: iced::Radians(self.angle),
                end_angle: iced::Radians(self.angle + TAU / 4.0),
            })
        });
        frame.stroke(&arc, Stroke::default().with_width(w).with_color(color));
        vec![frame.into_geometry()]
    }
}

impl<'a, M: 'a> From<Spinner<'a>> for iced::Element<'a, M> {
    fn from(s: Spinner<'a>) -> Self {
        let size = s.size;
        Canvas::new(s)
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .into()
    }
}

/// Tracks whether any spinner is visible so the app can stop requesting frames.
#[derive(Debug, Default, Clone, Copy)]
pub struct SpinnerDemand(pub u32);

impl SpinnerDemand {
    pub fn needed(&self) -> bool {
        self.0 > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_revolution_per_period() {
        assert!(angle_at(Duration::ZERO).abs() < 1e-6);
        let quarter = angle_at(Duration::from_millis(225));
        assert!((quarter - TAU / 4.0).abs() < 1e-3);
        let wrap = angle_at(Duration::from_millis(900 + 450));
        assert!((wrap - TAU / 2.0).abs() < 1e-3);
    }

    #[test]
    fn demand_flag() {
        assert!(!SpinnerDemand::default().needed());
        assert!(SpinnerDemand(1).needed());
    }
}
