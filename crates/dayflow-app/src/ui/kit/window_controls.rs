//! UI-9: caption buttons, drag area and resize frame for the borderless window.
//!
//! The kit only draws and reports intent ([`Action`], a drag, a resize
//! [`Direction`]); `app` turns those into `iced::window` tasks.

use iced::widget::{Canvas, button, canvas, column, container, mouse_area, row, space};
use iced::window::Direction;
use iced::{Background, Border, Element, Length, Point, Rectangle, Renderer, Size, Theme, mouse};

use super::metrics::window as w;
use super::theme::tokens;
use super::tooltip;

/// What a caption button asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Minimize,
    ToggleMaximize,
    Close,
}

/// Window state that changes how the buttons look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowState {
    pub maximized: bool,
    pub focused: bool,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            maximized: false,
            focused: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Glyph {
    Minimize,
    Maximize,
    Restore,
    Close,
}

struct GlyphCanvas {
    glyph: Glyph,
    focused: bool,
}

impl<M> canvas::Program<M> for GlyphCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let t = tokens(theme);
        let color = if self.glyph == Glyph::Close && cursor.is_over(bounds) {
            t.fg_on_emphasis
        } else if self.focused {
            t.fg_default
        } else {
            t.fg_muted
        };
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        // Whole pixels so 1px strokes stay crisp (+0.5 puts them on pixel centers).
        let ox = ((bounds.width - w::ICON) / 2.0).floor();
        let oy = ((bounds.height - w::ICON) / 2.0).floor();
        let p = |x: f32, y: f32| Point::new(ox + x, oy + y);
        let stroke = canvas::Stroke::default().with_width(1.0).with_color(color);
        let rect =
            |x: f32, y: f32, wd: f32, ht: f32| canvas::Path::rectangle(p(x, y), Size::new(wd, ht));
        match self.glyph {
            Glyph::Minimize => frame.stroke(&canvas::Path::line(p(0.0, 5.5), p(10.0, 5.5)), stroke),
            Glyph::Maximize => frame.stroke(&rect(0.5, 0.5, 9.0, 9.0), stroke),
            Glyph::Restore => {
                frame.stroke(&rect(0.5, 2.5, 7.0, 7.0), stroke);
                let back = canvas::Path::new(|b| {
                    b.move_to(p(2.5, 2.0));
                    b.line_to(p(2.5, 0.5));
                    b.line_to(p(9.5, 0.5));
                    b.line_to(p(9.5, 7.5));
                    b.line_to(p(8.0, 7.5));
                });
                frame.stroke(&back, stroke);
            }
            Glyph::Close => {
                frame.stroke(&canvas::Path::line(p(0.5, 0.5), p(9.5, 9.5)), stroke);
                frame.stroke(&canvas::Path::line(p(9.5, 0.5), p(0.5, 9.5)), stroke);
            }
        }
        vec![frame.into_geometry()]
    }
}

fn caption<'a, M: Clone + 'a>(
    glyph: Glyph,
    label: &'a str,
    state: WindowState,
    height: f32,
    on_press: M,
) -> Element<'a, M> {
    let close = glyph == Glyph::Close;
    let icon = Canvas::new(GlyphCanvas {
        glyph,
        focused: state.focused,
    })
    .width(Length::Fill)
    .height(Length::Fill);
    let b = button(icon)
        .padding(0)
        .width(w::BUTTON_W)
        .height(height)
        .on_press(on_press)
        .style(move |theme: &Theme, status| {
            let t = tokens(theme);
            let bg = match (status, close) {
                (button::Status::Hovered, true) => Some(t.bg_danger_emphasis),
                (button::Status::Pressed, true) => Some(if t.is_dark {
                    t.danger_bg_hover
                } else {
                    t.danger_bg_active
                }),
                (button::Status::Hovered, false) => Some(t.bg_neutral_muted),
                (button::Status::Pressed, false) => Some(t.control_bg_active),
                _ => None,
            };
            button::Style {
                background: bg.map(Background::Color),
                text_color: t.fg_default,
                border: Border::default(),
                ..button::Style::default()
            }
        });
    tooltip::tip(b, label)
}

/// The three caption buttons, `height` tall (header height, or the setup strip).
pub fn window_controls<'a, M: Clone + 'a>(
    state: WindowState,
    height: f32,
    on: impl Fn(Action) -> M,
) -> Element<'a, M> {
    let (max_glyph, max_label) = if state.maximized {
        (Glyph::Restore, "Khôi phục")
    } else {
        (Glyph::Maximize, "Phóng to")
    };
    row![
        caption(
            Glyph::Minimize,
            "Thu nhỏ",
            state,
            height,
            on(Action::Minimize)
        ),
        caption(
            max_glyph,
            max_label,
            state,
            height,
            on(Action::ToggleMaximize)
        ),
        caption(Glyph::Close, "Đóng", state, height, on(Action::Close)),
    ]
    .into()
}

/// Small app mark: calendar glyph on an accent square (sidebar top, UI-9).
pub fn app_mark<'a, M: 'a>(size: f32) -> Element<'a, M> {
    container(super::icon::tinted(
        super::icon::Icon::Calendar,
        size - 6.0,
        |t| t.fg_on_emphasis,
    ))
    .center(size)
    .style(|theme: &Theme| container::Style {
        background: Some(Background::Color(tokens(theme).bg_accent_emphasis)),
        border: Border {
            radius: super::metrics::RADIUS_SMALL.into(),
            ..Border::default()
        },
        ..container::Style::default()
    })
    .into()
}

/// Everything inside is a grab handle: press drags the window, double-click
/// toggles maximize. Controls placed inside capture their own clicks first.
pub fn drag_area<'a, M: Clone + 'a>(
    content: impl Into<Element<'a, M>>,
    on_drag: M,
    on_double_click: M,
) -> Element<'a, M> {
    mouse_area(content)
        .on_press(on_drag)
        .on_double_click(on_double_click)
        .into()
}

/// Empty grab handle that stretches (the gap between header controls).
pub fn drag_gap<'a, M: Clone + 'a>(on_drag: M, on_double_click: M) -> Element<'a, M> {
    drag_area(
        container(space::horizontal())
            .width(Length::Fill)
            .height(Length::Fill),
        on_drag,
        on_double_click,
    )
}

/// Which resize handle `(x, y)` falls on, for a window of `size` (tests, and
/// the single source of the border width).
pub fn resize_direction(size: Size, x: f32, y: f32) -> Option<Direction> {
    let b = w::RESIZE_BORDER;
    let (left, right) = (x < b, x >= size.width - b);
    let (top, bottom) = (y < b, y >= size.height - b);
    match (left, right, top, bottom) {
        (true, _, true, _) => Some(Direction::NorthWest),
        (_, true, true, _) => Some(Direction::NorthEast),
        (true, _, _, true) => Some(Direction::SouthWest),
        (_, true, _, true) => Some(Direction::SouthEast),
        (_, _, true, _) => Some(Direction::North),
        (_, _, _, true) => Some(Direction::South),
        (true, ..) => Some(Direction::West),
        (_, true, ..) => Some(Direction::East),
        _ => None,
    }
}

fn cursor_for(d: Direction) -> mouse::Interaction {
    match d {
        Direction::North | Direction::South => mouse::Interaction::ResizingVertically,
        Direction::East | Direction::West => mouse::Interaction::ResizingHorizontally,
        Direction::NorthWest | Direction::SouthEast => mouse::Interaction::ResizingDiagonallyDown,
        Direction::NorthEast | Direction::SouthWest => mouse::Interaction::ResizingDiagonallyUp,
    }
}

/// Transparent frame of 8 handles for the topmost stack layer; the middle is
/// empty so it never blocks the app below.
pub fn resize_frame<'a, M: Clone + 'a>(on: impl Fn(Direction) -> M) -> Element<'a, M> {
    let b = w::RESIZE_BORDER;
    let handle = |d: Direction, wd: Length, ht: Length| -> Element<'a, M> {
        mouse_area(container(space()).width(wd).height(ht))
            .on_press(on(d))
            .interaction(cursor_for(d))
            .into()
    };
    let fixed = Length::Fixed(b);
    let top = row![
        handle(Direction::NorthWest, fixed, fixed),
        handle(Direction::North, Length::Fill, fixed),
        handle(Direction::NorthEast, fixed, fixed),
    ];
    let middle = row![
        handle(Direction::West, fixed, Length::Fill),
        space::horizontal(),
        handle(Direction::East, fixed, Length::Fill),
    ]
    .height(Length::Fill);
    let bottom = row![
        handle(Direction::SouthWest, fixed, fixed),
        handle(Direction::South, Length::Fill, fixed),
        handle(Direction::SouthEast, fixed, fixed),
    ];
    column![top, middle, bottom].into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_glyph_is_readable_on_the_red_hover() {
        use crate::ui::kit::calendar::{AA, contrast};
        use crate::ui::kit::tokens::{DARK, LIGHT};
        for t in [&LIGHT, &DARK] {
            assert!(contrast(t.fg_on_emphasis, t.bg_danger_emphasis) >= AA);
        }
    }

    const SIZE: Size = Size::new(1000.0, 700.0);

    #[test]
    fn corners_edges_and_inside() {
        let d = |x, y| resize_direction(SIZE, x, y);
        assert!(matches!(d(0.0, 0.0), Some(Direction::NorthWest)));
        assert!(matches!(d(999.0, 0.0), Some(Direction::NorthEast)));
        assert!(matches!(d(0.0, 699.0), Some(Direction::SouthWest)));
        assert!(matches!(d(999.0, 699.0), Some(Direction::SouthEast)));
        assert!(matches!(d(500.0, 2.0), Some(Direction::North)));
        assert!(matches!(d(500.0, 698.0), Some(Direction::South)));
        assert!(matches!(d(3.0, 300.0), Some(Direction::West)));
        assert!(matches!(d(997.0, 300.0), Some(Direction::East)));
        assert!(d(6.0, 6.0).is_none());
        assert!(d(500.0, 300.0).is_none());
    }
}
