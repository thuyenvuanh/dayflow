//! Grid geometry and hit-testing. Pure: no iced widgets, no colors.

use chrono::{NaiveDate, NaiveDateTime, NaiveTime, TimeDelta};
use dayflow_core::layout::{AllDayLayout, DayLayout, TimedBox};
use iced::{Point, Rectangle};

use super::interaction::GridPoint;
use crate::ui::kit::metrics::grid as g;

/// Width split of one canvas. Week/day view: a time column, then `ndays`
/// equal day columns. Plan mode (`split > 0`): the first day takes `split`
/// pixels (its own time column included) and is read-only; the other days
/// share the rest behind a second time column.
#[derive(Debug, Clone, Copy)]
pub struct Cols {
    pub width: f32,
    pub ndays: usize,
    pub split: f32,
    /// Pixels per hour: `HOUR_HEIGHT`, or more when the window is taller than
    /// the 24 h grid (DE005).
    pub hour: f32,
}

/// Hour height that fills a body of `body_height` (never below `HOUR_HEIGHT`).
pub fn hour_height(body_height: f32) -> f32 {
    (body_height / 24.0).max(g::HOUR_HEIGHT)
}

impl Cols {
    pub const fn uniform(width: f32, ndays: usize) -> Self {
        Self {
            width,
            ndays: if ndays == 0 { 1 } else { ndays },
            split: 0.0,
            hour: g::HOUR_HEIGHT,
        }
    }

    /// Plan mode: `ndays` includes the fixed first column.
    pub fn plan(width: f32, ndays: usize, first: f32) -> Self {
        if ndays < 2 {
            return Self::uniform(width, ndays);
        }
        Self {
            width,
            ndays,
            split: first.min(width / 2.0),
            hour: g::HOUR_HEIGHT,
        }
    }

    pub const fn with_hour(mut self, hour: f32) -> Self {
        self.hour = hour;
        self
    }

    /// Canvas y of minute-of-day `min`.
    pub fn minute_y(&self, min: u16) -> f32 {
        f32::from(min) / 60.0 * self.hour
    }

    /// Height of the whole 24 h grid.
    pub fn height(&self) -> f32 {
        self.hour * 24.0
    }

    pub fn is_split(&self) -> bool {
        self.split > 0.0 && self.ndays > 1
    }

    pub fn day_width(&self, i: usize) -> f32 {
        if self.is_split() {
            if i == 0 {
                return (self.split - g::TIME_COLUMN).max(1.0);
            }
            return ((self.width - self.split - g::TIME_COLUMN) / (self.ndays - 1) as f32).max(1.0);
        }
        ((self.width - g::TIME_COLUMN) / self.ndays.max(1) as f32).max(1.0)
    }

    pub fn day_x(&self, i: usize) -> f32 {
        if self.is_split() && i > 0 {
            return self.split + g::TIME_COLUMN + self.day_width(1) * (i - 1) as f32;
        }
        g::TIME_COLUMN + self.day_width(0) * i as f32
    }

    /// Left edges of the time columns (one, or two in plan mode).
    pub fn gutters(&self) -> Vec<f32> {
        if self.is_split() {
            vec![0.0, self.split]
        } else {
            vec![0.0]
        }
    }

    /// The first column of a split canvas is read-only (Plan mode "Hôm nay").
    pub fn editable(&self, i: usize) -> bool {
        !(self.is_split() && i == 0)
    }

    /// Day column under `x` (nearest one when `x` is in a time column or outside).
    pub fn column_at(&self, x: f32) -> usize {
        let last = self.ndays.saturating_sub(1);
        if self.is_split() {
            if x < self.split {
                return 0;
            }
            let col = ((x - self.split - g::TIME_COLUMN) / self.day_width(1)).floor();
            return (1 + col.max(0.0) as usize).min(last);
        }
        let col = ((x - g::TIME_COLUMN) / self.day_width(0)).floor();
        (col.max(0.0) as usize).min(last)
    }
}

/// The chip rectangle (no travel strip), local to the canvas.
pub fn chip_rect(c: Cols, day: usize, b: &TimedBox<usize>) -> Rectangle {
    let col_w = c.day_width(day) / f32::from(b.cols.max(1));
    let x = c.day_x(day) + col_w * f32::from(b.col);
    let top = c.minute_y(b.top_min);
    let h = (c.minute_y(b.bottom_min) - top - g::CHIP_GAP_BELOW).max(g::MIN_CHIP_HEIGHT);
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
    let h = (chip.y - c.minute_y(from)).max(g::TRAVEL_MIN_HEIGHT);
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
            let first = usize::from(b.first_day);
            let last = usize::from(b.first_day + b.span).saturating_sub(1);
            // Plan mode: a bar never crosses the second time column.
            let pieces = if c.is_split() && first == 0 && last > 0 {
                vec![
                    (0, 0, b.clipped_before, true),
                    (1, last, true, b.clipped_after),
                ]
            } else {
                vec![(first, last, b.clipped_before, b.clipped_after)]
            };
            for (from, to, before, after) in pieces {
                bars.push((
                    b.key,
                    Rectangle {
                        x: c.day_x(from) + 1.0,
                        y: row_y(b.row),
                        width: c.day_x(to) + c.day_width(to) - c.day_x(from) - 2.0,
                        height: g::ALL_DAY_ROW - 2.0,
                    },
                    before,
                    after,
                ));
            }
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
                    width: c.day_width(d) - 2.0,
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

/// The grid point under `p` (canvas coordinates; may be outside the canvas
/// while dragging): nearest day column, minutes clamped to the day.
pub fn grid_point(c: Cols, days: &[NaiveDate], p: Point) -> Option<GridPoint> {
    let i = c.column_at(p.x).min(days.len().checked_sub(1)?);
    Some(GridPoint {
        date: days[i],
        editable: c.editable(i),
        minute: (p.y / c.hour * 60.0).clamp(0.0, 1440.0),
        x: p.x,
        y: p.y,
    })
}

/// Height of the bottom grab zone of a chip (INT-3): 6px, 4px on short chips.
pub fn edge_height(r: Rectangle) -> f32 {
    if r.height >= g::HOUR_HEIGHT / 2.0 - g::CHIP_GAP_BELOW {
        g::EDGE_GRAB
    } else {
        g::EDGE_GRAB_SHORT
    }
}

/// What a press at `p` lands on: `(event index, chip rect, on the bottom edge)`.
/// Only the last segment of an event (not continued after midnight) has an edge.
pub fn press_hit(c: Cols, days: &[DayLayout<usize>], p: Point) -> Option<(usize, Rectangle, bool)> {
    let mut found = None;
    for (d, day) in days.iter().enumerate() {
        for b in &day.timed {
            let r = chip_rect(c, d, b);
            if r.contains(p) {
                let edge = !b.continues_after && p.y >= r.y + r.height - edge_height(r);
                found = Some((b.key, r, edge));
            }
        }
    }
    found
}

/// Full-width rectangles of `[start, end)` over the visible days (previews).
pub fn span_rects(
    c: Cols,
    days: &[NaiveDate],
    start: NaiveDateTime,
    end: NaiveDateTime,
) -> Vec<Rectangle> {
    let mut out = Vec::new();
    for (i, day) in days.iter().enumerate() {
        let d0 = day.and_time(NaiveTime::MIN);
        let d1 = d0 + TimeDelta::days(1);
        if end <= d0 || start >= d1 {
            continue;
        }
        let top = (start.max(d0) - d0).num_minutes();
        let bottom = (end.min(d1) - d0).num_minutes();
        let y = top as f32 / 60.0 * c.hour;
        let h = ((bottom - top) as f32 / 60.0 * c.hour - g::CHIP_GAP_BELOW).max(g::MIN_CHIP_HEIGHT);
        out.push(Rectangle {
            x: c.day_x(i) + 1.0,
            y,
            width: c.day_width(i) - 3.0,
            height: h,
        });
    }
    out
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
    const C: Cols = Cols::uniform(56.0 + 700.0, 7);

    #[test]
    fn hour_fills_a_tall_body_but_never_shrinks() {
        assert_eq!(hour_height(600.0), g::HOUR_HEIGHT);
        assert_eq!(hour_height(1152.0), g::HOUR_HEIGHT);
        assert_eq!(hour_height(1440.0), 60.0);
    }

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
        assert_eq!(C.minute_y(MINUTES_PER_DAY), 1152.0);
        assert_eq!(C.with_hour(60.0).minute_y(MINUTES_PER_DAY), 1440.0);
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

    fn days3() -> Vec<NaiveDate> {
        (7..10)
            .map(|d| NaiveDate::from_ymd_opt(2026, 12, d).unwrap())
            .collect()
    }

    #[test]
    fn grid_point_clamps_to_columns_and_the_day() {
        let c = Cols::uniform(56.0 + 300.0, 3);
        let days = days3();
        let p = grid_point(c, &days, Point::new(56.0 + 150.0, 48.0 * 9.5)).unwrap();
        assert_eq!((p.date, p.minute), (days[1], 570.0));
        let p = grid_point(c, &days, Point::new(-20.0, -30.0)).unwrap();
        assert_eq!((p.date, p.minute), (days[0], 0.0));
        let p = grid_point(c, &days, Point::new(900.0, 99999.0)).unwrap();
        assert_eq!((p.date, p.minute), (days[2], 1440.0));
    }

    #[test]
    fn bottom_edge_vs_body_on_long_and_short_chips() {
        let c = Cols::uniform(56.0 + 100.0, 1);
        let day = |b: TimedBox<usize>| {
            vec![DayLayout {
                date: days3()[0],
                timed: vec![b],
            }]
        };
        // 09:00-10:00: chip 0..47px below 432.
        let long = day(b(540, 600, 0, 1));
        assert_eq!(
            press_hit(c, &long, Point::new(80.0, 440.0)).map(|h| h.2),
            Some(false)
        );
        assert_eq!(
            press_hit(c, &long, Point::new(80.0, 476.0)).map(|h| h.2),
            Some(true)
        );
        // 15-minute chip (11px): 4px edge.
        let short = day(b(540, 555, 0, 1));
        assert_eq!(
            press_hit(c, &short, Point::new(80.0, 434.0)).map(|h| h.2),
            Some(false)
        );
        assert_eq!(
            press_hit(c, &short, Point::new(80.0, 441.0)).map(|h| h.2),
            Some(true)
        );
        // Continued after midnight: no edge on this part.
        let mut cont = b(1380, 1440, 0, 1);
        cont.continues_after = true;
        let cont = day(cont);
        assert_eq!(
            press_hit(c, &cont, Point::new(80.0, 1150.0)).map(|h| h.2),
            Some(false)
        );
    }

    #[test]
    fn span_rects_split_at_midnight() {
        let c = Cols::uniform(56.0 + 300.0, 3);
        let days = days3();
        let s = days[0].and_hms_opt(23, 0, 0).unwrap();
        let r = span_rects(c, &days, s, s + TimeDelta::hours(2));
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].y, 23.0 * 48.0);
        assert_eq!(r[1].y, 0.0);
        assert!((r[1].height - 47.0).abs() < 0.01);
    }

    #[test]
    fn plan_columns_have_a_fixed_first_day_and_two_gutters() {
        // 300px "Hôm nay" (56 gutter + 244), then gutter + 2 x 200.
        let c = Cols::plan(300.0 + 56.0 + 400.0, 3, 300.0);
        assert_eq!(c.day_x(0), 56.0);
        assert_eq!(c.day_width(0), 244.0);
        assert_eq!(c.day_x(1), 356.0);
        assert_eq!(c.day_width(1), 200.0);
        assert_eq!(c.day_x(2), 556.0);
        assert_eq!(c.gutters(), vec![0.0, 300.0]);
        assert!(!c.editable(0) && c.editable(1));
        assert_eq!(c.column_at(100.0), 0);
        assert_eq!(
            c.column_at(320.0),
            1,
            "second gutter counts as the first plan day"
        );
        assert_eq!(c.column_at(600.0), 2);
        assert_eq!(c.column_at(9999.0), 2);
        // One plan day only: uniform, all editable.
        let one = Cols::plan(800.0, 1, 300.0);
        assert!(one.editable(0));
        assert_eq!(one.day_x(0), 56.0);
    }

    #[test]
    fn plan_all_day_bar_breaks_at_the_second_gutter() {
        let c = Cols::plan(300.0 + 56.0 + 400.0, 3, 300.0);
        let layout = AllDayLayout {
            bars: vec![dayflow_core::layout::AllDayBar {
                key: 0usize,
                first_day: 0,
                span: 3,
                row: 0,
                clipped_before: false,
                clipped_after: false,
            }],
            rows: 1,
        };
        let p = all_day_rects(c, &layout, 3);
        assert_eq!(p.bars.len(), 2);
        let (_, a, a_before, a_after) = p.bars[0];
        let (_, b, b_before, b_after) = p.bars[1];
        assert_eq!((a.x, a.width), (57.0, 242.0));
        assert_eq!((b.x, b.width), (357.0, 398.0));
        assert_eq!(
            (a_before, a_after, b_before, b_after),
            (false, true, true, false)
        );
    }
}
