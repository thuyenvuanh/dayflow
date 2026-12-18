//! Canvas drawing for the week/day grid. Colors come from the kit tokens only.

use chrono::{Datelike, NaiveDate, Timelike};
use iced::advanced::text::{self as adv, Paragraph as _};
use iced::widget::canvas::{self, Frame, LineDash, Path, Stroke};
use iced::{Color, Pixels, Point, Rectangle, Size, alignment};

use super::model::Cols;
use crate::display::DisplayEvent;
use crate::ui::kit::calendar::CalendarPaint;
use crate::ui::kit::icon::Icon;
use crate::ui::kit::metrics::{RADIUS_MEDIUM, RADIUS_SMALL, alpha, grid as g};
use crate::ui::kit::tokens::Tokens;
use crate::ui::kit::typography;
use dayflow_core::duration::format_duration_vi;
use iced::font::Weight;

pub const WEEKDAYS: [&str; 7] = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];

type Para = <iced::Renderer as adv::Renderer>::Paragraph;

fn font(bold: bool) -> iced::Font {
    if bold {
        typography::font(Weight::Semibold)
    } else {
        typography::default_font()
    }
}

/// Width of `s` as the renderer would lay it out (spike S1, option a).
pub fn measure(s: &str, size: f32, bold: bool) -> f32 {
    Para::with_text(adv::Text {
        content: s,
        bounds: Size::INFINITE,
        size: Pixels(size),
        line_height: adv::LineHeight::Absolute(Pixels(g::CHIP_LINE)),
        font: font(bold),
        align_x: adv::Alignment::Left,
        align_y: alignment::Vertical::Top,
        shaping: adv::Shaping::Advanced,
        wrapping: adv::Wrapping::None,
    })
    .min_width()
}

/// `s` cut to `max_w` with a trailing "…".
pub fn fit(s: &str, max_w: f32, size: f32, bold: bool) -> String {
    if max_w <= 0.0 {
        return String::new();
    }
    if measure(s, size, bold) <= max_w {
        return s.to_owned();
    }
    let chars: Vec<char> = s.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let cand: String = chars[..mid].iter().collect::<String>() + "…";
        if measure(&cand, size, bold) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    if lo == 0 {
        return "…".into();
    }
    chars[..lo].iter().collect::<String>() + "…"
}

#[allow(clippy::too_many_arguments)]
pub fn text(
    frame: &mut Frame,
    content: &str,
    at: Point,
    color: Color,
    size: f32,
    bold: bool,
    max_w: f32,
    align: iced::Alignment,
) {
    let shown = fit(content, max_w, size, bold);
    if shown.is_empty() {
        return;
    }
    frame.fill_text(canvas::Text {
        content: shown,
        position: at,
        color,
        size: Pixels(size),
        line_height: adv::LineHeight::Absolute(Pixels(g::CHIP_LINE)),
        font: font(bold),
        align_x: match align {
            iced::Alignment::End => adv::Alignment::Right,
            iced::Alignment::Center => adv::Alignment::Center,
            iced::Alignment::Start => adv::Alignment::Left,
        },
        align_y: alignment::Vertical::Top,
        shaping: adv::Shaping::Advanced,
        ..canvas::Text::default()
    });
}

pub fn hhmm(t: chrono::NaiveDateTime) -> String {
    format!("{:02}:{:02}", t.hour(), t.minute())
}

pub fn weekday_label(d: NaiveDate) -> &'static str {
    WEEKDAYS[d.weekday().num_days_from_monday() as usize]
}

/// "09:00 – 10:30", with "(T7)" after an end on another day.
pub fn time_range_label(e: &DisplayEvent) -> String {
    let end_day = if e.end.time() == chrono::NaiveTime::MIN {
        e.end.date() - chrono::Days::new(1)
    } else {
        e.end.date()
    };
    let suffix = if end_day != e.start.date() {
        format!(" ({})", weekday_label(end_day))
    } else {
        String::new()
    };
    format!("{} – {}{}", hhmm(e.start), hhmm(e.end), suffix)
}

/// Hour lines, 30-minute dashes, the off-hours tint and the hour labels of
/// every time column (two in Plan mode).
pub fn background(frame: &mut Frame, t: &Tokens, cols: Cols) {
    let height = cols.height();
    let width = cols.width;
    let gutters = cols.gutters();
    // Day areas: from the end of each time column to the next time column.
    let areas: Vec<(f32, f32)> = gutters
        .iter()
        .enumerate()
        .map(|(i, x)| {
            let end = gutters.get(i + 1).copied().unwrap_or(width);
            (x + g::TIME_COLUMN, end)
        })
        .collect();
    for &(x0, x1) in &areas {
        // Outside working hours.
        for (from, to) in [(0, g::WORK_START_HOUR), (g::WORK_END_HOUR, 24)] {
            frame.fill_rectangle(
                Point::new(x0, f32::from(from) * cols.hour),
                Size::new(x1 - x0, f32::from(to - from) * cols.hour),
                t.bg_inset,
            );
        }
        for h in 0..24u16 {
            let y = f32::from(h) * cols.hour;
            if h > 0 {
                frame.stroke(
                    &Path::line(Point::new(x0, y), Point::new(x1, y)),
                    Stroke::default()
                        .with_color(t.border_default)
                        .with_width(1.0),
                );
                text(
                    frame,
                    &format!("{h:02}:00"),
                    Point::new(x0 - g::CHIP_PAD_X, y - g::CHIP_LINE / 2.0),
                    t.fg_muted,
                    g::HOUR_LABEL_TEXT,
                    false,
                    g::TIME_COLUMN,
                    iced::Alignment::End,
                );
            }
            let half = y + cols.hour / 2.0;
            frame.stroke(
                &Path::line(Point::new(x0, half), Point::new(x1, half)),
                Stroke {
                    line_dash: LineDash {
                        segments: &[g::DASH, g::DASH],
                        offset: 0,
                    },
                    ..Stroke::default().with_color(t.border_muted).with_width(1.0)
                },
            );
        }
    }
    let mut lines: Vec<f32> = (0..cols.ndays).map(|i| cols.day_x(i)).collect();
    lines.extend(gutters.iter().skip(1).copied());
    lines.push(width);
    for x in lines {
        // The border between Plan's two halves is the stronger one.
        let c = if gutters.contains(&x) {
            t.border_default
        } else {
            t.border_muted
        };
        frame.stroke(
            &Path::line(Point::new(x, 0.0), Point::new(x, height)),
            Stroke::default().with_color(c).with_width(1.0),
        );
    }
}

fn round(r: Rectangle) -> Path {
    Path::rounded_rectangle(r.position(), r.size(), RADIUS_SMALL.into())
}

/// Striped travel strip with its duration label; `warn` = it runs into the
/// event before (TRV-3): attention tint, dashed border, alert icon.
pub fn travel(
    frame: &mut Frame,
    t: &Tokens,
    p: &CalendarPaint,
    r: Rectangle,
    e: &DisplayEvent,
    warn: bool,
) {
    let mut x = r.x + g::CHIP_PAD_X;
    let label_color = if warn {
        frame.fill(&round(r), t.bg_attention_muted);
        dashed_rect(frame, r, t.border_attention_emphasis);
        let s = g::CHIP_TEXT;
        let y = r.y + (r.height - s).max(0.0) / 2.0;
        if r.height >= s && r.width > s + g::CHIP_PAD_X * 2.0 {
            frame.draw_svg(
                Rectangle::new(Point::new(x, y), Size::new(s, s)),
                iced::advanced::svg::Svg::new(iced::advanced::svg::Handle::from_memory(
                    Icon::Alert.bytes(),
                ))
                .color(t.fg_attention),
            );
            x += s + 4.0;
        }
        t.fg_attention
    } else {
        frame.fill(&round(r), p.stripe);
        // Lines are cut to the strip by hand: `with_clip` would make a separate
        // clipped mesh, and iced_wgpu 0.14.0 loses track of its index buffer when it
        // skips such a mesh outside the viewport, so later chips vanish on scroll.
        for (a, b) in hatch_segments(r, g::DASH * 4.0) {
            frame.stroke(
                &Path::line(a, b),
                Stroke::default().with_color(p.stripe).with_width(2.0),
            );
        }
        alpha(p.bar, 1.0)
    };
    if let Some(d) = e.data.travel_time {
        // DE004: the vehicle icon tells travel time from the event's own time.
        let size = g::CHIP_TEXT;
        if r.height >= size && r.x + r.width - x - g::CHIP_PAD_X > size {
            frame.draw_svg(
                Rectangle::new(
                    Point::new(x, r.y + (r.height - size) / 2.0),
                    Size::new(size, size),
                ),
                iced::advanced::svg::Svg::new(iced::advanced::svg::Handle::from_memory(
                    Icon::Car.bytes(),
                ))
                .color(label_color),
            );
            x += size + 4.0;
        }
        let label = format_duration_vi(d);
        text(
            frame,
            &label,
            Point::new(x, r.y + (r.height - g::CHIP_LINE).max(0.0) / 2.0),
            label_color,
            g::CHIP_TEXT,
            warn,
            r.x + r.width - x - g::CHIP_PAD_X,
            iced::Alignment::Start,
        );
    }
}

/// 1px dashed outline (straight corners: dashes on a rounded path look broken).
fn dashed_rect(frame: &mut Frame, r: Rectangle, color: Color) {
    frame.stroke(
        &Path::rectangle(
            Point::new(r.x + 0.5, r.y + 0.5),
            Size::new(r.width - 1.0, r.height - 1.0),
        ),
        Stroke {
            line_dash: LineDash {
                segments: &[g::DASH, g::DASH],
                offset: 0,
            },
            ..Stroke::default().with_color(color).with_width(1.0)
        },
    );
}

/// The original chip while it is being moved: page color over it (≈ 40% left).
pub fn fade(frame: &mut Frame, t: &Tokens, r: Rectangle) {
    frame.fill(&round(r), alpha(t.bg_default, 0.6));
}

/// Drop shadow under a dragged preview.
pub fn lifted(frame: &mut Frame, t: &Tokens, r: Rectangle) {
    let s = Rectangle {
        x: r.x + 1.0,
        y: r.y + 3.0,
        ..r
    };
    frame.fill(&round(s), t.shadow);
    // Chip tints are translucent: an opaque base keeps the shadow at the edges.
    frame.fill(&round(r), t.bg_default);
}

/// Dark floating label ("14:15 – 15:15"), its bottom-left at `at`, kept inside `width`.
pub fn pill(frame: &mut Frame, t: &Tokens, label: &str, at: Point, width: f32) {
    let w = measure(label, g::CHIP_TEXT, true) + g::CHIP_PAD_X * 2.0;
    let h = g::CHIP_LINE + 6.0;
    let x = at.x.min(width - w - 2.0).max(g::TIME_COLUMN);
    let y = (at.y - h).max(0.0);
    frame.fill(
        &Path::rounded_rectangle(Point::new(x, y), Size::new(w, h), RADIUS_SMALL.into()),
        t.bg_emphasis,
    );
    text(
        frame,
        label,
        Point::new(x + g::CHIP_PAD_X, y + 3.0),
        t.fg_on_emphasis,
        g::CHIP_TEXT,
        true,
        w,
        iced::Alignment::Start,
    );
}

/// Tooltip drawn in the canvas (the strip under it is canvas too), below-right
/// of the pointer and kept inside `bounds`.
pub fn tooltip(frame: &mut Frame, t: &Tokens, label: &str, near: Point, bounds: Size) {
    let w = (measure(label, g::CHIP_TEXT, false) + g::CHIP_PAD_X * 2.0).min(bounds.width);
    let h = g::CHIP_LINE + 8.0;
    let x = (near.x + 12.0).min(bounds.width - w - 2.0).max(0.0);
    let mut y = near.y + 18.0;
    if y + h > bounds.height {
        y = near.y - h - 8.0;
    }
    frame.fill(
        &Path::rounded_rectangle(Point::new(x, y), Size::new(w, h), RADIUS_SMALL.into()),
        t.bg_emphasis,
    );
    text(
        frame,
        label,
        Point::new(x + g::CHIP_PAD_X, y + 4.0),
        t.fg_on_emphasis,
        g::CHIP_TEXT,
        false,
        w,
        iced::Alignment::Start,
    );
}

/// INT-6 selection: accent-muted area, accent border, "10:00 – 11:30".
pub fn region(frame: &mut Frame, t: &Tokens, r: Rectangle, label: &str) {
    frame.fill(&round(r), t.bg_accent_muted);
    frame.stroke(
        &Path::rounded_rectangle(
            Point::new(r.x + 0.5, r.y + 0.5),
            Size::new(r.width - 1.0, r.height - 1.0),
            RADIUS_SMALL.into(),
        ),
        Stroke::default()
            .with_color(t.border_accent_emphasis)
            .with_width(1.0),
    );
    if r.height >= g::CHIP_LINE {
        text(
            frame,
            label,
            Point::new(r.x + g::CHIP_PAD_X, r.y + g::CHIP_PAD_Y),
            t.fg_accent,
            g::CHIP_TEXT,
            true,
            r.width - g::CHIP_PAD_X * 2.0,
            iced::Alignment::Start,
        );
    }
}

/// 45° hatch lines (bottom-left to top-right) every `step` px, cut to `r`.
pub fn hatch_segments(r: Rectangle, step: f32) -> Vec<(Point, Point)> {
    let mut out = Vec::new();
    if r.width <= 0.0 || r.height <= 0.0 || step <= 0.0 {
        return out;
    }
    let bottom = r.y + r.height;
    let mut x = r.x - r.height;
    while x < r.x + r.width {
        // Point at parameter s: (x + s, bottom - s), s in 0..=height.
        let lo = (r.x - x).max(0.0);
        let hi = (r.x + r.width - x).min(r.height);
        if lo < hi {
            out.push((
                Point::new(x + lo, bottom - lo),
                Point::new(x + hi, bottom - hi),
            ));
        }
        x += step;
    }
    out
}

/// The clickable tick of a task row, in the row's own coordinates.
pub fn todo_tick_rect(r: Rectangle) -> Rectangle {
    Rectangle {
        x: r.x,
        y: r.y,
        width: g::TODO_HIT.min(r.width),
        height: g::TODO_HIT.min(r.height.max(g::TODO_ROW)),
    }
}

fn todo_tick_center(r: Rectangle) -> Point {
    Point::new(
        r.x + g::TODO_PAD_L + g::TODO_TICK / 2.0,
        r.y + g::TODO_ROW / 2.0,
    )
}

/// The pointer is over a tick: its circle gets a faint calendar-colour fill.
pub fn todo_tick_hover(frame: &mut Frame, t: &Tokens, r: Rectangle, color: Color) {
    let a = if t.is_dark { 0.25 } else { 0.15 };
    frame.fill(
        &Path::circle(todo_tick_center(r), g::TODO_TICK / 2.0),
        alpha(color, a),
    );
}

/// A task: tick, title (struck through when done) and the due time, on the
/// grid background (no tint, RemSpec).
pub fn todo_row(frame: &mut Frame, t: &Tokens, p: &CalendarPaint, r: Rectangle, e: &DisplayEvent) {
    let Some(info) = e.todo else {
        return;
    };
    let row = Rectangle {
        height: g::TODO_ROW.min(r.height.max(g::TODO_ROW)),
        ..r
    };
    let off_hours = e.start.hour() < u32::from(g::WORK_START_HOUR)
        || e.start.hour() >= u32::from(g::WORK_END_HOUR);
    let bg = if e.all_day {
        t.bg_muted
    } else if off_hours {
        t.bg_inset
    } else {
        t.bg_default
    };
    frame.fill(
        &Path::rounded_rectangle(row.position(), row.size(), RADIUS_MEDIUM.into()),
        bg,
    );
    // Design v6: a 1px inset border in the calendar colour around the whole row.
    frame.stroke(
        &Path::rounded_rectangle(
            Point::new(row.x + 0.5, row.y + 0.5),
            Size::new(row.width - 1.0, row.height - 1.0),
            (RADIUS_MEDIUM - 0.5).into(),
        ),
        Stroke::default()
            .with_color(if info.locked {
                alpha(p.bar, 0.4)
            } else {
                p.bar
            })
            .with_width(1.0),
    );
    let c = todo_tick_center(row);
    let ring = if info.locked {
        alpha(p.bar, 0.4)
    } else {
        p.bar
    };
    if info.done {
        frame.fill(&Path::circle(c, g::TODO_TICK / 2.0), ring);
        let tick = Path::new(|b| {
            b.move_to(Point::new(c.x - 3.5, c.y + 0.5));
            b.line_to(Point::new(c.x - 1.0, c.y + 3.0));
            b.line_to(Point::new(c.x + 3.5, c.y - 2.5));
        });
        frame.stroke(
            &tick,
            Stroke::default()
                .with_color(t.fg_on_emphasis)
                .with_width(1.6),
        );
    } else {
        frame.stroke(
            &Path::circle(c, (g::TODO_TICK - g::TODO_TICK_RING) / 2.0),
            Stroke::default()
                .with_color(ring)
                .with_width(g::TODO_TICK_RING),
        );
    }
    let x = row.x + g::TODO_PAD_L + g::TODO_TICK + g::TODO_GAP;
    let right = row.x + row.width - g::TODO_PAD_R;
    let title = if e.data.summary.is_empty() {
        "(Không tiêu đề)"
    } else {
        &e.data.summary
    };
    let show_time = row.width >= g::TODO_TIME_MIN_WIDTH;
    let when = if e.all_day {
        info.overdue.then_some("Quá hạn".to_owned())
    } else {
        show_time.then(|| format!("· {}", hhmm(e.start)))
    };
    let when_w = when
        .as_deref()
        .map_or(0.0, |w| measure(w, g::CHIP_TEXT, false) + g::TODO_GAP);
    let avail = (right - x - when_w).max(0.0);
    let shown = fit(title, avail, g::CHIP_TEXT, false);
    let color = if info.done { t.fg_muted } else { t.fg_default };
    let y = row.y + (g::TODO_ROW - g::CHIP_LINE) / 2.0;
    let used = measure(&shown, g::CHIP_TEXT, false);
    if info.done && used > 0.0 {
        let ly = (y + g::CHIP_LINE / 2.0 + 0.5).round();
        frame.fill_rectangle(Point::new(x, ly), Size::new(used, 1.0), t.fg_muted);
    }
    frame.with_clip(row, |f| {
        text(
            f,
            &shown,
            Point::new(x, y),
            color,
            g::CHIP_TEXT,
            false,
            avail,
            iced::Alignment::Start,
        );
        let used = measure(&shown, g::CHIP_TEXT, false);
        if let Some(w) = &when {
            let wc = if info.overdue && !info.done {
                t.fg_danger
            } else {
                t.fg_muted
            };
            text(
                f,
                w,
                Point::new(x + used + g::TODO_GAP, y),
                wc,
                g::CHIP_TEXT,
                false,
                (right - x - used - g::TODO_GAP).max(0.0),
                iced::Alignment::Start,
            );
        }
    });
}

/// Chip: color bar, tint, then text by available height (see PRP "Spec").
pub fn chip(
    frame: &mut Frame,
    t: &Tokens,
    p: &CalendarPaint,
    r: Rectangle,
    e: &DisplayEvent,
    detailed: bool,
) {
    if e.todo.is_some() {
        todo_row(frame, t, p, r, e);
        return;
    }
    frame.fill(&round(r), p.tint);
    frame.fill_rectangle(r.position(), Size::new(g::CHIP_BAR, r.height), p.bar);
    let x = r.x + g::CHIP_BAR + g::CHIP_PAD_X - 3.0;
    let w = r.width - (x - r.x) - 4.0;
    let mut y = r.y + g::CHIP_PAD_Y;
    let minutes = r.height / g::HOUR_HEIGHT * 60.0;
    let title = if e.data.summary.is_empty() {
        "(Không tiêu đề)"
    } else {
        &e.data.summary
    };
    frame.with_clip(r, |f| {
        let line = |f: &mut Frame, s: &str, c: Color, bold: bool, y: f32| {
            text(
                f,
                s,
                Point::new(x, y),
                c,
                g::CHIP_TEXT,
                bold,
                w,
                iced::Alignment::Start,
            );
        };
        if minutes >= 44.0 {
            line(f, title, t.fg_default, true, y);
            y += g::CHIP_LINE;
            line(f, &time_range_label(e), t.fg_muted, false, y);
            y += g::CHIP_LINE;
            let room = |y: f32| y + g::CHIP_LINE <= r.y + r.height;
            if minutes >= 59.0
                && let Some(loc) = e.data.location.as_deref().and_then(|l| l.lines().next())
                && room(y)
            {
                line(f, loc, t.fg_muted, false, y);
                y += g::CHIP_LINE;
            }
            if detailed
                && let Some(note) = e.data.description.as_deref().and_then(|l| l.lines().next())
                && room(y)
            {
                line(f, note, t.fg_muted, false, y);
            }
        } else if minutes >= 29.0 {
            let start = hhmm(e.start);
            let tw = measure(&start, g::CHIP_TEXT, false) + g::CHIP_PAD_X;
            let shown = fit(title, w - tw, g::CHIP_TEXT, true);
            let used = measure(&shown, g::CHIP_TEXT, true);
            line(f, &shown, t.fg_default, true, y);
            line_at(f, &start, x + used + g::CHIP_PAD_X, y, t.fg_muted, w - used);
        } else {
            line(f, title, t.fg_default, true, y);
        }
    });
}

fn line_at(f: &mut Frame, s: &str, x: f32, y: f32, c: Color, w: f32) {
    text(
        f,
        s,
        Point::new(x, y),
        c,
        g::CHIP_TEXT,
        false,
        w,
        iced::Alignment::Start,
    );
}

/// Hover outline (1px, calendar color) and selection ring (2px).
pub fn outline(frame: &mut Frame, r: Rectangle, color: Color, width: f32) {
    frame.stroke(
        &Path::rounded_rectangle(
            Point::new(r.x + width / 2.0, r.y + width / 2.0),
            Size::new(r.width - width, r.height - width),
            RADIUS_SMALL.into(),
        ),
        Stroke::default().with_color(color).with_width(width),
    );
}

/// "Now" line: 2px accent line over today's column and an 8px dot at its left.
pub fn now_line(frame: &mut Frame, t: &Tokens, x0: f32, x1: f32, y: f32) {
    frame.fill_rectangle(
        Point::new(x0, y - g::NOW_LINE / 2.0),
        Size::new(x1 - x0, g::NOW_LINE),
        t.bg_accent_emphasis,
    );
    frame.fill(
        &Path::circle(Point::new(x0, y), g::NOW_DOT / 2.0),
        t.bg_accent_emphasis,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hatch_stays_inside_the_strip() {
        let r = Rectangle::new(Point::new(100.0, 200.0), Size::new(120.0, 28.0));
        let segs = hatch_segments(r, 16.0);
        assert!(segs.len() >= 8);
        let inside = |p: Point| {
            p.x >= r.x - 1e-3
                && p.x <= r.x + r.width + 1e-3
                && p.y >= r.y - 1e-3
                && p.y <= r.y + r.height + 1e-3
        };
        for (a, b) in &segs {
            assert!(inside(*a) && inside(*b), "{a:?} {b:?}");
            // Still 45°.
            assert!(((b.x - a.x) - (a.y - b.y)).abs() < 1e-3);
        }
    }

    #[test]
    fn empty_strip_has_no_hatch() {
        let r = Rectangle::new(Point::ORIGIN, Size::new(0.0, 10.0));
        assert!(hatch_segments(r, 16.0).is_empty());
    }
}
