//! UI-2 / UI-3: the day and week grid, drawn on two canvases: a fixed header
//! (day names + all-day strip) and the scrolling 24-hour body.
//!
//! Body layers: a [`canvas::Cache`] with background, travel strips and chips
//! (cleared only when data, range or theme change), and an uncached overlay
//! with hover, selection and the "now" line, so pointer movement never
//! invalidates the cache.

pub mod model;
pub mod paint;

use std::collections::HashMap;

use chrono::{NaiveDate, NaiveDateTime, Timelike};
use dayflow_core::OccKey;
use dayflow_core::layout::WeekLayout;
use iced::mouse;
use iced::widget::canvas::{self, Action, Cache, Frame, Geometry, Path};
use iced::{Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme};
use url::Url;

use crate::display::DisplayEvent;
use crate::ui::kit::calendar::{CalendarPaint, CalendarPaint as Paint, resolve_color};
use crate::ui::kit::metrics::{alpha, grid as g};
use crate::ui::kit::theme::tokens;
use model::{
    Cols, all_day_height, all_day_rects, all_day_row_limit, chip_rect, hit, timed_rects,
    travel_rect,
};

#[derive(Debug, Clone)]
pub enum GridMsg {
    /// A chip was clicked (event index + its rectangle in window coordinates), or empty space.
    Select(Option<(usize, Rectangle)>),
    ExpandAllDay,
    CollapseAllDay,
}

/// Everything the two canvases read. Cheap to build every frame.
#[derive(Clone, Copy)]
pub struct GridData<'a> {
    pub events: &'a [DisplayEvent],
    pub layout: &'a WeekLayout<usize>,
    pub days: &'a [NaiveDate],
    /// Calendar URL -> color from the server (or a stable default).
    pub colors: &'a HashMap<Url, Color>,
    pub today: NaiveDate,
    pub now: NaiveDateTime,
    pub selected: Option<&'a OccKey>,
    pub tz_label: &'a str,
    pub expanded: bool,
    /// Window height, to cap the expanded all-day strip.
    pub viewport_h: f32,
    /// Vertical scroll of the body: canvas `bounds` ignore it, popover anchors must not.
    pub scroll_y: f32,
}

impl GridData<'_> {
    fn color(&self, calendar: &Url) -> Color {
        self.colors
            .get(calendar)
            .copied()
            .unwrap_or_else(|| resolve_color(None, calendar.as_str()))
    }

    fn selected_index(&self) -> Option<usize> {
        let key = self.selected?;
        self.events.iter().position(|e| &e.key == key)
    }

    fn cols(&self, width: f32) -> Cols {
        Cols {
            width,
            ndays: self.days.len().max(1),
        }
    }

    fn row_limit(&self) -> u8 {
        all_day_row_limit(self.expanded, self.viewport_h)
    }

    pub fn header_height(&self) -> f32 {
        let c = self.cols(1000.0);
        g::DAY_HEADER_HEIGHT
            + all_day_height(all_day_rects(c, &self.layout.all_day, self.row_limit()).rows_shown)
    }
}

/// Fixed header: day names, today badge, all-day strip.
pub fn header<'a>(data: GridData<'a>) -> Element<'a, GridMsg> {
    canvas::Canvas::new(HeaderProgram { data })
        .width(Length::Fill)
        .height(data.header_height())
        .into()
}

/// Scrolling body (24 h tall). Wrap in a `scrollable`.
pub fn body<'a>(data: GridData<'a>, cache: &'a Cache) -> Element<'a, GridMsg> {
    canvas::Canvas::new(BodyProgram { data, cache })
        .width(Length::Fill)
        .height(g::HOUR_HEIGHT * 24.0)
        .into()
}

fn to_window(bounds: Rectangle, r: Rectangle) -> Rectangle {
    Rectangle {
        x: bounds.x + r.x,
        y: bounds.y + r.y,
        ..r
    }
}

// ------------------------------------------------------------------- body

struct BodyProgram<'a> {
    data: GridData<'a>,
    cache: &'a Cache,
}

impl BodyProgram<'_> {
    fn rects(&self, width: f32) -> Vec<(usize, Rectangle)> {
        let c = self.data.cols(width);
        timed_rects(c, &self.data.layout.days)
            .into_iter()
            .map(|(k, _, r)| (k, r))
            .collect()
    }
}

impl canvas::Program<GridMsg, Theme, Renderer> for BodyProgram<'_> {
    type State = ();

    fn update(
        &self,
        _: &mut (),
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<GridMsg>> {
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let p = cursor.position_in(bounds)?;
                let rects = self.rects(bounds.width);
                let msg = hit(&rects, p).and_then(|i| {
                    rects.iter().rev().find(|(k, _)| *k == i).map(|(k, r)| {
                        let mut w = to_window(bounds, *r);
                        w.y -= self.data.scroll_y;
                        (*k, w)
                    })
                });
                Some(Action::publish(GridMsg::Select(msg)).and_capture())
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => Some(Action::request_redraw()),
            _ => None,
        }
    }

    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let t = tokens(theme);
        let d = self.data;
        let cols = d.cols(bounds.width);

        let base = self.cache.draw(renderer, bounds.size(), |frame| {
            paint::background(frame, t, bounds.width, cols.ndays, cols.day_width());
            for (di, day) in d.layout.days.iter().enumerate() {
                for b in &day.timed {
                    let ev = &d.events[b.key];
                    let p = Paint::new(d.color(&ev.calendar), t);
                    if let Some(tr) = travel_rect(cols, di, b) {
                        paint::travel(frame, t, &p, tr, ev);
                    }
                    paint::chip(frame, t, &p, chip_rect(cols, di, b), ev, d.days.len() == 1);
                }
            }
        });

        let mut overlay = Frame::new(renderer, bounds.size());
        let rects = self.rects(bounds.width);
        if let Some(i) = d.selected_index()
            && let Some((_, r)) = rects.iter().find(|(k, _)| *k == i)
        {
            paint::outline(&mut overlay, *r, t.focus_outline, 2.0);
        }
        if let Some(p) = cursor.position_in(bounds)
            && let Some(i) = hit(&rects, p)
            && let Some((_, r)) = rects.iter().find(|(k, _)| *k == i)
        {
            let color = Paint::new(d.color(&d.events[i].calendar), t).hover_line;
            paint::outline(&mut overlay, *r, color, 1.0);
        }
        if let Some(di) = d.days.iter().position(|x| *x == d.today) {
            let y =
                (d.now.time().hour() * 60 + d.now.time().minute()) as f32 / 60.0 * g::HOUR_HEIGHT;
            paint::now_line(
                &mut overlay,
                t,
                cols.day_x(di),
                cols.day_x(di) + cols.day_width(),
                y,
            );
        }
        vec![base, overlay.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        _: &(),
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        match cursor.position_in(bounds) {
            Some(p) if hit(&self.rects(bounds.width), p).is_some() => mouse::Interaction::Pointer,
            _ => mouse::Interaction::default(),
        }
    }
}

// ----------------------------------------------------------------- header

struct HeaderProgram<'a> {
    data: GridData<'a>,
}

impl HeaderProgram<'_> {
    fn strip(&self, width: f32) -> model::AllDayPaint {
        all_day_rects(
            self.data.cols(width),
            &self.data.layout.all_day,
            self.data.row_limit(),
        )
    }

    /// Strip rectangles are local to the strip; shift them below the day names.
    fn shifted(r: Rectangle) -> Rectangle {
        Rectangle {
            y: r.y + g::DAY_HEADER_HEIGHT,
            ..r
        }
    }

    fn collapse_rect() -> Rectangle {
        Rectangle {
            x: 0.0,
            y: g::DAY_HEADER_HEIGHT + g::ALL_DAY_PAD,
            width: g::TIME_COLUMN,
            height: g::ALL_DAY_ROW,
        }
    }
}

impl canvas::Program<GridMsg, Theme, Renderer> for HeaderProgram<'_> {
    type State = ();

    fn update(
        &self,
        _: &mut (),
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<GridMsg>> {
        if !matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
        ) {
            return None;
        }
        let p = cursor.position_in(bounds)?;
        let strip = self.strip(bounds.width);
        if self.data.expanded && Self::collapse_rect().contains(p) {
            return Some(Action::publish(GridMsg::CollapseAllDay).and_capture());
        }
        if strip
            .overflow
            .iter()
            .any(|(_, _, r)| Self::shifted(*r).contains(p))
        {
            return Some(Action::publish(GridMsg::ExpandAllDay).and_capture());
        }
        let rects: Vec<_> = strip
            .bars
            .iter()
            .map(|(k, r, _, _)| (*k, Self::shifted(*r)))
            .collect();
        let msg = hit(&rects, p).and_then(|i| {
            rects
                .iter()
                .find(|(k, _)| *k == i)
                .map(|(k, r)| (*k, to_window(bounds, *r)))
        });
        Some(Action::publish(GridMsg::Select(msg)).and_capture())
    }

    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let t = tokens(theme);
        let d = self.data;
        let cols = d.cols(bounds.width);
        let mut f = Frame::new(renderer, bounds.size());
        let strip = self.strip(bounds.width);

        // Strip background and the separator under the header.
        f.fill_rectangle(
            Point::new(0.0, g::DAY_HEADER_HEIGHT),
            Size::new(bounds.width, bounds.height - g::DAY_HEADER_HEIGHT),
            t.bg_muted,
        );
        for y in [g::DAY_HEADER_HEIGHT, bounds.height - 0.5] {
            f.stroke(
                &Path::line(Point::new(0.0, y), Point::new(bounds.width, y)),
                canvas::Stroke::default()
                    .with_color(t.border_default)
                    .with_width(1.0),
            );
        }
        for i in 0..=cols.ndays {
            let x = g::TIME_COLUMN + cols.day_width() * i as f32;
            f.stroke(
                &Path::line(Point::new(x, 0.0), Point::new(x, bounds.height)),
                canvas::Stroke::default()
                    .with_color(t.border_muted)
                    .with_width(1.0),
            );
        }

        // Left labels: time zone above, "Cả ngày" or "Thu gọn" below.
        paint::text(
            &mut f,
            d.tz_label,
            Point::new(g::TIME_COLUMN - g::CHIP_PAD_X, g::DAY_HEADER_HEIGHT - 24.0),
            t.fg_muted,
            g::HOUR_LABEL_TEXT,
            false,
            g::TIME_COLUMN,
            iced::Alignment::End,
        );
        let label = if d.expanded {
            "˄ Thu gọn"
        } else {
            "Cả ngày"
        };
        let lc = if d.expanded { t.fg_accent } else { t.fg_muted };
        paint::text(
            &mut f,
            label,
            Point::new(
                g::TIME_COLUMN - g::CHIP_PAD_X,
                g::DAY_HEADER_HEIGHT + g::ALL_DAY_PAD + 3.0,
            ),
            lc,
            g::HOUR_LABEL_TEXT,
            false,
            g::TIME_COLUMN,
            iced::Alignment::End,
        );

        // Day names: "T2 7"; today in accent with a round badge.
        for (i, day) in d.days.iter().enumerate() {
            let is_today = *day == d.today;
            let cx = cols.day_x(i) + cols.day_width() / 2.0;
            let wd = paint::weekday_label(*day);
            let num = chrono::Datelike::day(day).to_string();
            let wd_w = paint::measure(wd, g::CHIP_TEXT, false);
            let num_w = paint::measure(&num, g::CHIP_TEXT + 2.0, true).max(g::DAY_BADGE);
            let total = wd_w + g::CHIP_PAD_X + num_w;
            let x0 = cx - total / 2.0;
            let y = (g::DAY_HEADER_HEIGHT - g::CHIP_LINE) / 2.0;
            let (wc, nc) = if is_today {
                (t.fg_accent, t.fg_on_emphasis)
            } else {
                (t.fg_muted, t.fg_default)
            };
            paint::text(
                &mut f,
                wd,
                Point::new(x0, y),
                wc,
                g::CHIP_TEXT,
                is_today,
                wd_w + 2.0,
                iced::Alignment::Start,
            );
            let ncx = x0 + wd_w + g::CHIP_PAD_X + num_w / 2.0;
            if is_today {
                f.fill(
                    &Path::circle(
                        Point::new(ncx, g::DAY_HEADER_HEIGHT / 2.0),
                        g::DAY_BADGE / 2.0,
                    ),
                    t.bg_accent_emphasis,
                );
            }
            paint::text(
                &mut f,
                &num,
                Point::new(ncx, y),
                nc,
                g::CHIP_TEXT + 2.0,
                true,
                num_w,
                iced::Alignment::Center,
            );
        }

        // All-day bars.
        for (idx, r, cb, ca) in &strip.bars {
            let r = Self::shifted(*r);
            let ev = &d.events[*idx];
            let p = CalendarPaint::new(d.color(&ev.calendar), t);
            f.fill(
                &Path::rounded_rectangle(r.position(), r.size(), 3.0.into()),
                p.tint,
            );
            if !cb {
                f.fill_rectangle(r.position(), Size::new(g::CHIP_BAR, r.height), p.bar);
            }
            let title = if ev.data.summary.is_empty() {
                "(Không tiêu đề)"
            } else {
                &ev.data.summary
            };
            let mark = if *cb { "‹ " } else { "" };
            let tail = if *ca { " ›" } else { "" };
            paint::text(
                &mut f,
                &format!("{mark}{title}{tail}"),
                Point::new(r.x + g::CHIP_PAD_X, r.y + 3.0),
                t.fg_default,
                g::CHIP_TEXT,
                true,
                r.width - g::CHIP_PAD_X * 2.0,
                iced::Alignment::Start,
            );
        }
        for (_, n, r) in &strip.overflow {
            let r = Self::shifted(*r);
            f.fill(
                &Path::rounded_rectangle(r.position(), r.size(), 3.0.into()),
                alpha(t.bg_accent_emphasis, 0.12),
            );
            paint::text(
                &mut f,
                &format!("+{n}"),
                Point::new(r.x + g::CHIP_PAD_X, r.y + 3.0),
                t.fg_accent,
                g::CHIP_TEXT,
                true,
                r.width - g::CHIP_PAD_X,
                iced::Alignment::Start,
            );
        }
        vec![f.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        _: &(),
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        let Some(p) = cursor.position_in(bounds) else {
            return mouse::Interaction::default();
        };
        let strip = self.strip(bounds.width);
        let over = strip
            .bars
            .iter()
            .any(|(_, r, _, _)| Self::shifted(*r).contains(p))
            || strip
                .overflow
                .iter()
                .any(|(_, _, r)| Self::shifted(*r).contains(p))
            || (self.data.expanded && Self::collapse_rect().contains(p));
        if over {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
}
