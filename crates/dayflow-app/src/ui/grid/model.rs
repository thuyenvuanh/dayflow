//! Grid geometry and hit-testing. Pure: no iced widgets, no colors.

use dayflow_core::layout::{AllDayLayout, DayLayout, TimedBox};
use iced::{Point, Rectangle};

use crate::ui::kit::metrics::grid as g;

/// Width split of one canvas: a time column, then `ndays` equal day columns.
#[derive(Debug, Clone, Copy)]
pub struct Cols {
    pub width: f32,
    pub ndays: usize,
}

impl Cols {
    pub fn day_width(&self) -> f32 {
        ((self.width - g::TIME_COLUMN) / self.ndays.max(1) as f32).max(1.0)
    }
    pub fn day_x(&self, i: usize) -> f32 {
        g::TIME_COLUMN + self.day_width() * i as f32
    }
}

pub fn minute_y(min: u16) -> f32 {
    f32::from(min) / 60.0 * g::HOUR_HEIGHT
}

/// The chip rectangle (no travel strip), local to the canvas.
pub fn chip_rect(c: Cols, day: usize, b: &TimedBox<usize>) -> Rectangle {
    let col_w = c.day_width() / f32::from(b.cols.max(1));
    let x = c.day_x(day) + col_w * f32::from(b.col);
    let top = minute_y(b.top_min);
    let h = (minute_y(b.bottom_min) - top - g::CHIP_GAP_BELOW).max(g::MIN_CHIP_HEIGHT);
    let inner_gap = if b.cols > 1 { g::COLUMN_GAP } else { 0.0 };
    Rectangle {
        x,
        y: top,
        width: (col_w - inner_gap).max(1.0),
        height: h,
    }
}

/// The travel strip above a chip, if any: same width, height = travel (min 12px).
pub fn travel_rect(c: Cols, day: usize, b: &TimedBox<usize>) -> Option<Rectangle> {
    let from = b.travel_top_min?;
    let chip = chip_rect(c, day, b);
    let h = (chip.y - minute_y(from)).max(g::TRAVEL_MIN_HEIGHT);
    Some(Rectangle {
        y: chip.y - h,
        height: h,
        ..chip
    })
}

/// Chips of all days in paint order (later = on top).
pub fn timed_rects(c: Cols, days: &[DayLayout<usize>]) -> Vec<(usize, usize, Rectangle)> {
    let mut out = Vec::new();
    for (d, day) in days.iter().enumerate() {
        for b in &day.timed {
            out.push((b.key, d, chip_rect(c, d, b)));
        }
    }
    out
}

/// Topmost rectangle containing `p`.
pub fn hit<T: Copy>(rects: &[(T, Rectangle)], p: Point) -> Option<T> {
    rects
        .iter()
        .rev()
        .find(|(_, r)| r.contains(p))
        .map(|(k, _)| *k)
}

#[derive(Debug, Clone, PartialEq)]
pub struct AllDayPaint {
    /// `(event index, rectangle, clipped_before, clipped_after)`.
    pub bars: Vec<(usize, Rectangle, bool, bool)>,
    /// `(day index, hidden count, rectangle)` for "+N".
    pub overflow: Vec<(usize, usize, Rectangle)>,
    /// Rows drawn (0..=3, or all when expanded).
    pub rows_shown: u8,
}

/// Rows the all-day strip may show: 3 collapsed; expanded, as many as fit in 40% of the
/// window (never fewer than 3), the rest stays behind "+N" so the body keeps its room.
pub fn all_day_row_limit(expanded: bool, viewport_h: f32) -> u8 {
    if !expanded {
        return g::ALL_DAY_MAX_ROWS;
    }
    let fit = ((viewport_h * 0.4 - g::ALL_DAY_PAD * 2.0) / g::ALL_DAY_ROW).floor();
    // Bounded to u8 range first, so the cast cannot truncate.
    (fit.clamp(0.0, 255.0) as u8).max(g::ALL_DAY_MAX_ROWS)
}

/// All-day strip: bars of the first `limit` rows; with more rows than that, the last
/// visible row of every day becomes the "+N" cell.
pub fn all_day_rects(c: Cols, layout: &AllDayLayout<usize>, limit: u8) -> AllDayPaint {
    let overflowing = layout.rows > limit;
    let keep_rows = if overflowing { limit - 1 } else { layout.rows };
    let rows_shown = if overflowing { limit } else { layout.rows };
    let row_y = |row: u8| g::ALL_DAY_PAD + f32::from(row) * g::ALL_DAY_ROW;
    let mut bars = Vec::new();
    let mut hidden = vec![0usize; c.ndays];
    for b in &layout.bars {
        if b.row < keep_rows {
            bars.push((
                b.key,
                Rectangle {
                    x: c.day_x(usize::from(b.first_day)) + 1.0,
                    y: row_y(b.row),
                    width: c.day_width() * f32::from(b.span) - 2.0,
                    height: g::ALL_DAY_ROW - 2.0,
                },
                b.clipped_before,
                b.clipped_after,
            ));
        } else {
            for d in usize::from(b.first_day)..usize::from(b.first_day + b.span) {
                if let Some(h) = hidden.get_mut(d) {
                    *h += 1;
                }
            }
        }
    }
    let overflow = hidden
        .iter()
        .enumerate()
        .filter(|(_, n)| **n > 0)
        .map(|(d, n)| {
            (
                d,
                *n,
                Rectangle {
                    x: c.day_x(d) + 1.0,
                    y: row_y(keep_rows),
                    width: c.day_width() - 2.0,
                    height: g::ALL_DAY_ROW - 2.0,
                },
            )
        })
        .collect();
    AllDayPaint {
        bars,
        overflow,
        rows_shown,
    }
}

/// Height of the all-day strip for `rows_shown` rows (at least one empty row).
pub fn all_day_height(rows_shown: u8) -> f32 {
    g::ALL_DAY_PAD * 2.0 + f32::from(rows_shown.max(1)) * g::ALL_DAY_ROW
}

#[cfg(test)]
mod tests {
    use super::*;
    use dayflow_core::layout::{AllDayBar, MINUTES_PER_DAY};

    fn b(top: u16, bottom: u16, col: u8, cols: u8) -> TimedBox<usize> {
        TimedBox {
            key: 0,
            top_min: top,
            bottom_min: bottom,
            travel_top_min: None,
            col,
            cols,
            continues_before: false,
            continues_after: false,
        }
    }
    const C: Cols = Cols {
        width: 56.0 + 700.0,
        ndays: 7,
    };

    #[test]
    fn chip_sits_in_its_column_with_a_gap_below() {
        let r = chip_rect(C, 1, &b(9 * 60, 10 * 60, 0, 1));
        assert_eq!(r.x, 56.0 + 100.0);
        assert_eq!(r.y, 9.0 * 48.0);
        assert_eq!(r.height, 47.0);
        assert_eq!(r.width, 100.0);
    }

    #[test]
    fn side_by_side_chips_share_the_column_with_a_2px_gap() {
        let a = chip_rect(C, 0, &b(540, 600, 0, 2));
        let c2 = chip_rect(C, 0, &b(540, 600, 1, 2));
        assert_eq!(a.width, 48.0);
        assert_eq!(c2.x, 56.0 + 50.0);
        assert!(a.x + a.width + 2.0 <= c2.x + 0.001);
    }

    #[test]
    fn short_chip_has_a_minimum_height() {
        assert_eq!(chip_rect(C, 0, &b(540, 545, 0, 1)).height, 12.0);
        assert_eq!(minute_y(MINUTES_PER_DAY), 1152.0);
    }

    #[test]
    fn travel_strip_is_above_the_chip_and_not_part_of_it() {
        let mut t = b(13 * 60, 14 * 60, 0, 1);
        t.travel_top_min = Some(12 * 60);
        let chip = chip_rect(C, 0, &t);
        let tr = travel_rect(C, 0, &t).expect("strip");
        assert_eq!(tr.y + tr.height, chip.y);
        assert_eq!(tr.height, 48.0);
        // Hit-testing only knows chips: a click in the strip hits nothing.
        let rects = [(7usize, chip)];
        assert_eq!(hit(&rects, Point::new(chip.x + 5.0, tr.y + 5.0)), None);
        assert_eq!(hit(&rects, Point::new(chip.x + 5.0, chip.y + 5.0)), Some(7));
        // 5 minutes of travel still draws a 12px strip.
        t.travel_top_min = Some(13 * 60 - 5);
        assert_eq!(travel_rect(C, 0, &t).expect("strip").height, 12.0);
    }

    #[test]
    fn gap_between_chips_hits_nothing_and_topmost_wins() {
        let a = Rectangle {
            x: 0.0,
            y: 0.0,
            width: 10.0,
            height: 10.0,
        };
        let o = Rectangle {
            x: 5.0,
            y: 5.0,
            width: 10.0,
            height: 10.0,
        };
        let rects = [(1, a), (2, o)];
        assert_eq!(hit(&rects, Point::new(6.0, 6.0)), Some(2));
        assert_eq!(hit(&rects, Point::new(1.0, 1.0)), Some(1));
        assert_eq!(hit(&rects, Point::new(20.0, 20.0)), None);
    }

    fn bar(key: usize, first: u8, span: u8, row: u8) -> AllDayBar<usize> {
        AllDayBar {
            key,
            first_day: first,
            span,
            row,
            clipped_before: false,
            clipped_after: false,
        }
    }

    #[test]
    fn all_day_collapses_to_three_rows_with_plus_n() {
        let layout = AllDayLayout {
            bars: vec![
                bar(0, 0, 1, 0),
                bar(1, 0, 1, 1),
                bar(2, 0, 1, 2),
                bar(3, 0, 1, 3),
                bar(4, 2, 2, 0),
            ],
            rows: 4,
        };
        let p = all_day_rects(C, &layout, 3);
        assert_eq!(p.rows_shown, 3);
        assert_eq!(p.bars.len(), 3, "rows 0 and 1 of Monday + the Wed-Thu bar");
        assert_eq!(p.overflow.len(), 1);
        assert_eq!(
            (p.overflow[0].0, p.overflow[0].1),
            (0, 2),
            "rows 2 and 3 hidden on Monday"
        );
        let all = all_day_rects(C, &layout, 4);
        assert_eq!(
            (all.rows_shown, all.bars.len(), all.overflow.len()),
            (4, 5, 0)
        );
    }

    #[test]
    fn expanded_strip_is_capped_to_the_viewport() {
        assert_eq!(all_day_row_limit(false, 900.0), 3);
        assert_eq!(all_day_row_limit(true, 100.0), 3, "never below 3");
        // 40% of 900 = 360 -> (360 - 8) / 22 = 16 rows.
        assert_eq!(all_day_row_limit(true, 900.0), 16);
        let layout = AllDayLayout {
            bars: (0..6).map(|r| bar(r.into(), 0, 1, r)).collect(),
            rows: 6,
        };
        let p = all_day_rects(C, &layout, 4);
        assert_eq!((p.rows_shown, p.bars.len()), (4, 3));
        assert_eq!(p.overflow[0].1, 3, "rows 3..6 hidden behind +N");
    }

    #[test]
    fn three_rows_or_fewer_never_overflow() {
        let layout = AllDayLayout {
            bars: vec![bar(0, 0, 1, 2)],
            rows: 3,
        };
        let p = all_day_rects(C, &layout, 3);
        assert!(p.overflow.is_empty());
        assert_eq!(p.bars.len(), 1);
        assert_eq!(all_day_height(0), all_day_height(1));
    }
}
