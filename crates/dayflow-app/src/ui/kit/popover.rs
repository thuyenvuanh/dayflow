//! Popover placed by a pure function from an anchor rectangle.

use iced::widget::{container, opaque, pin, stack};
use iced::{Element, Length, Padding, Point, Rectangle, Size};

use super::dialog::overlay_style;
use super::metrics::SPACE_2;

/// Where to put a popover of `size` next to `anchor` inside `viewport`:
/// right of the anchor if it fits, else left, then clamped to the viewport
/// with an 8px margin. A viewport smaller than the popover pins it to the margin.
pub fn place(anchor: Rectangle, size: Size, viewport: Size) -> Point {
    let m = SPACE_2;
    let gap = 8.0;
    let right = anchor.x + anchor.width + gap;
    let left = anchor.x - gap - size.width;
    let x = if right + size.width + m <= viewport.width {
        right
    } else if left >= m {
        left
    } else {
        right
    };
    // Vertically aligned with the anchor top, then clamped.
    let clamp = |v: f32, len: f32, max: f32| {
        let hi = (max - len - m).max(m);
        v.clamp(m, hi)
    };
    Point::new(
        clamp(x, size.width, viewport.width),
        clamp(anchor.y, size.height, viewport.height),
    )
}

/// Popover card over `base`. `size` must be the fixed size of `content`.
pub fn popover<'a, M: 'a>(
    base: impl Into<Element<'a, M>>,
    content: impl Into<Element<'a, M>>,
    anchor: Rectangle,
    size: Size,
    viewport: Size,
) -> Element<'a, M> {
    stack![base.into(), popover_layer(content, anchor, size, viewport)].into()
}

/// The positioned card alone, for a root `stack` with a fixed number of layers.
pub fn popover_layer<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    anchor: Rectangle,
    size: Size,
    viewport: Size,
) -> Element<'a, M> {
    let at = place(anchor, size, viewport);
    let card = container(content.into())
        .width(Length::Fixed(size.width))
        .padding(Padding::from(12.0))
        .style(overlay_style);
    // `opaque` stops clicks on the card from reaching the widgets underneath.
    pin(opaque(card)).position(at).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: Size = Size {
        width: 1000.0,
        height: 700.0,
    };
    const POP: Size = Size {
        width: 320.0,
        height: 200.0,
    };

    fn rect(x: f32, y: f32) -> Rectangle {
        Rectangle {
            x,
            y,
            width: 100.0,
            height: 40.0,
        }
    }

    #[test]
    fn prefers_right_of_anchor() {
        let p = place(rect(100.0, 100.0), POP, VIEW);
        assert_eq!(p, Point::new(208.0, 100.0));
    }

    #[test]
    fn flips_left_when_right_is_full() {
        let p = place(rect(800.0, 100.0), POP, VIEW);
        assert_eq!(p, Point::new(800.0 - 8.0 - 320.0, 100.0));
    }

    #[test]
    fn clamps_top_and_bottom() {
        assert_eq!(place(rect(100.0, 0.0), POP, VIEW).y, 8.0);
        assert_eq!(place(rect(100.0, 690.0), POP, VIEW).y, 700.0 - 200.0 - 8.0);
    }

    #[test]
    fn viewport_smaller_than_popover_pins_to_margin() {
        let p = place(rect(10.0, 10.0), POP, Size::new(200.0, 100.0));
        assert_eq!(p, Point::new(8.0, 8.0));
    }

    #[test]
    fn narrow_viewport_without_room_either_side_clamps_inside() {
        let p = place(rect(150.0, 50.0), POP, Size::new(400.0, 700.0));
        assert!(p.x >= 8.0 && p.x + 320.0 <= 400.0 - 8.0 + 1e-3, "{p:?}");
    }
}
