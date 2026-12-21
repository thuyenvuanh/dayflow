//! UI-2 / UI-3: the day and week grid, drawn on two canvases: a fixed header
//! (day names + all-day strip) and the scrolling 24-hour body.
//!
//! Body layers: a [`canvas::Cache`] with background, travel strips and chips
//! (cleared only when data, range or theme change), and an uncached overlay
//! with hover, selection and the "now" line, so pointer movement never
//! invalidates the cache.

pub mod interaction;
pub mod model;
pub mod paint;

use std::collections::HashMap;

use chrono::{NaiveDate, NaiveDateTime, Timelike};
use dayflow_core::OccKey;
use dayflow_core::duration::format_duration_vi;
use dayflow_core::layout::{LayoutItem, WeekLayout, travel_conflicts};
use iced::mouse;
use iced::widget::canvas::{self, Action, Cache, Frame, Geometry, Path};
use iced::{Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme};
use url::Url;

use crate::display::DisplayEvent;
use crate::ui::kit::calendar::{CalendarPaint, CalendarPaint as Paint, resolve_color};
use crate::ui::kit::metrics::{alpha, grid as g};
use crate::ui::kit::theme::tokens;
use interaction::{Gesture, Grabbed, GridPoint, PressTarget, Preview};
use model::{
    Cols, all_day_height, all_day_rects, all_day_row_limit, chip_rect, grid_point, hit, press_hit,
    span_rects, timed_rects, travel_rect,
};

/// Lock reason of an event whose write is running (busy cursor, not "not allowed").
pub const SAVING: &str = "Đang lưu…";

#[derive(Debug, Clone)]
pub enum GridMsg {
    /// An all-day bar was clicked (event index + its rectangle in window coordinates), or empty space.
    Select(Option<(usize, Rectangle)>),
    /// Button down on the time grid. `anchor`: the chip in window space (popover).
    Press {
        target: PressTarget,
        at: GridPoint,
        anchor: Option<Rectangle>,
        double: bool,
    },
    /// Pointer moved while a gesture runs (also outside the canvas).
    Drag(GridPoint),
    Release(GridPoint),
    ExpandAllDay,
    CollapseAllDay,
    /// The tick of a task row was clicked (event index).
    TodoTick(usize),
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
    /// Pixels per hour of the body (DE005): `HOUR_HEIGHT`, or more in a tall window.
    pub hour_h: f32,
    /// Vertical scroll of the body: canvas `bounds` ignore it, popover anchors must not.
    pub scroll_y: f32,
    pub gesture: &'a Gesture,
    /// Per event: why it cannot be dragged now (`"Đang lưu…"` shows a busy cursor).
    pub locks: &'a [Option<&'static str>],
    /// TRV-3: event index -> index of the event its travel runs into.
    pub warnings: &'a HashMap<usize, usize>,
    /// The range of the create form opened by a drag (stays drawn while it is open).
    pub pending_create: Option<(NaiveDateTime, NaiveDateTime)>,
    /// Plan mode: width of the read-only first column ("Hôm nay"), its own
    /// time column included. `None`: week/day view. The header canvas then
    /// draws only the all-day strip (the day titles are widgets).
    pub plan: Option<f32>,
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
        match self.plan {
            Some(first) => Cols::plan(width, self.days.len(), first),
            None => Cols::uniform(width, self.days.len()),
        }
        .with_hour(self.hour_h)
    }

    /// Height of the day-name row of the header canvas (none in Plan mode).
    fn names_h(&self) -> f32 {
        if self.plan.is_some() {
            0.0
        } else {
            g::DAY_HEADER_HEIGHT
        }
    }

    fn row_limit(&self) -> u8 {
        all_day_row_limit(self.expanded, self.viewport_h)
    }

    pub fn header_height(&self) -> f32 {
        let c = self.cols(1000.0);
        self.names_h()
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
        .height(data.hour_h * 24.0)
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

/// Canvas-local state: double-click detection and the last pointer position
/// (a release with no position falls back to it).
#[derive(Default)]
pub struct BodyState {
    click: Option<iced::advanced::mouse::Click>,
    last: Option<GridPoint>,
    /// The button went down on this canvas. Tracked here, not read from the
    /// app's gesture: a fast click delivers press and release before the
    /// view (and `GridData`) is rebuilt.
    down: bool,
}

impl BodyProgram<'_> {
    fn rects(&self, width: f32) -> Vec<(usize, Rectangle)> {
        let c = self.data.cols(width);
        timed_rects(c, &self.data.layout.days)
            .into_iter()
            .map(|(k, _, r)| (k, r))
            .collect()
    }

    /// Pointer in canvas coordinates, also while it is outside the canvas.
    fn local(bounds: Rectangle, cursor: mouse::Cursor) -> Option<Point> {
        let p = cursor.land().position()?;
        Some(Point::new(p.x - bounds.x, p.y - bounds.y))
    }

    fn point(&self, bounds: Rectangle, p: Point) -> Option<GridPoint> {
        grid_point(self.data.cols(bounds.width), self.data.days, p)
    }

    /// Layout items with the preview in place of (or next to) the dragged event.
    fn preview_items(
        &self,
        key: &OccKey,
        start: NaiveDateTime,
        end: NaiveDateTime,
        copy: bool,
    ) -> (Vec<LayoutItem<usize>>, usize) {
        let d = self.data;
        let mut items: Vec<_> = d
            .events
            .iter()
            .enumerate()
            .map(|(i, e)| e.layout_item(i))
            .collect();
        let me = d.events.iter().position(|e| &e.key == key);
        let moved = me.map(|i| LayoutItem {
            key: usize::MAX,
            start,
            end,
            ..d.events[i].layout_item(usize::MAX)
        });
        if !copy && let Some(i) = me {
            items.remove(i);
        }
        items.extend(moved);
        (items, usize::MAX)
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_preview(
        &self,
        f: &mut Frame,
        t: &crate::ui::kit::tokens::Tokens,
        bounds: Rectangle,
        key: &OccKey,
        start: NaiveDateTime,
        end: NaiveDateTime,
        copy: bool,
        resize: bool,
    ) {
        let d = self.data;
        let Some(ev) = d.events.iter().find(|e| &e.key == key) else {
            return;
        };
        let cols = d.cols(bounds.width);
        let paint = Paint::new(d.color(&ev.calendar), t);
        let mut shown = ev.clone();
        shown.start = start;
        shown.end = end;
        let mut rects = span_rects(cols, d.days, start, end);
        // A resize keeps the chip in its own column (no overlap with neighbours).
        if resize
            && let Some(own) = d.layout.days.iter().enumerate().find_map(|(di, day)| {
                day.timed
                    .iter()
                    .find(|b| &d.events[b.key].key == key)
                    .map(|b| chip_rect(cols, di, b))
            })
        {
            for r in &mut rects {
                r.x = own.x;
                r.width = own.width;
            }
        }
        let (items, me) = self.preview_items(key, start, end, copy);
        let warn = travel_conflicts(&items).iter().any(|(a, _)| *a == me);
        if let (Some(first), Some(tr)) = (rects.first(), ev.data.travel_time)
            && d.days.contains(&start.date())
        {
            let h = (tr.num_minutes() as f32 / 60.0 * cols.hour).max(g::TRAVEL_MIN_HEIGHT);
            let r = Rectangle {
                y: first.y - h,
                height: h,
                ..*first
            };
            paint::travel(f, t, &paint, r, &shown, warn);
        }
        for r in &rects {
            paint::lifted(f, t, *r);
            paint::chip(f, t, &paint, *r, &shown, d.days.len() == 1);
            paint::outline(f, *r, paint.hover_line, 1.0);
        }
        let label = if ev.todo.is_some() {
            paint::hhmm(start)
        } else if resize {
            format!("{} · {}", format_duration_vi(end - start), paint::hhmm(end))
        } else if copy {
            format!("+ {} – {}", paint::hhmm(start), paint::hhmm(end))
        } else {
            format!("{} – {}", paint::hhmm(start), paint::hhmm(end))
        };
        let at = if resize {
            rects
                .last()
                .map(|r| Point::new(r.x, r.y + r.height + g::CHIP_LINE + 8.0))
        } else {
            rects.first().map(|r| Point::new(r.x, r.y - 2.0))
        };
        if let Some(at) = at {
            paint::pill(f, t, &label, at, bounds.width);
        }
    }
}

impl canvas::Program<GridMsg, Theme, Renderer> for BodyProgram<'_> {
    type State = BodyState;

    fn update(
        &self,
        state: &mut BodyState,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<GridMsg>> {
        let d = self.data;
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let p = cursor.position_in(bounds)?;
                let at = self.point(bounds, p)?;
                let click = iced::advanced::mouse::Click::new(p, mouse::Button::Left, state.click);
                state.click = Some(click);
                state.last = Some(at);
                state.down = true;
                let double = matches!(click.kind(), iced::advanced::mouse::click::Kind::Double);
                let c = d.cols(bounds.width);
                let (target, anchor) = match press_hit(c, &d.layout.days, p) {
                    Some((i, r, _))
                        if d.events[i].todo.is_some_and(|t| !t.locked)
                            && paint::todo_tick_rect(r).contains(p) =>
                    {
                        return Some(Action::publish(GridMsg::TodoTick(i)).and_capture());
                    }
                    Some((i, r, edge)) => {
                        let e = &d.events[i];
                        // A task has no length to resize.
                        let edge = edge && e.todo.is_none();
                        let g = Grabbed {
                            key: e.key.clone(),
                            start: e.start,
                            end: e.end,
                        };
                        let mut w = to_window(bounds, r);
                        w.y -= d.scroll_y;
                        let t = if edge {
                            PressTarget::BottomEdge(g)
                        } else {
                            PressTarget::Chip(g)
                        };
                        (t, Some(w))
                    }
                    None => (PressTarget::Empty, None),
                };
                Some(
                    Action::publish(GridMsg::Press {
                        target,
                        at,
                        anchor,
                        double,
                    })
                    .and_capture(),
                )
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if state.down => {
                let at = self.point(bounds, Self::local(bounds, cursor)?)?;
                state.last = Some(at);
                Some(Action::publish(GridMsg::Drag(at)))
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => Some(Action::request_redraw()),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.down => {
                state.down = false;
                let at = Self::local(bounds, cursor)
                    .and_then(|p| self.point(bounds, p))
                    .or(state.last)?;
                Some(Action::publish(GridMsg::Release(at)).and_capture())
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        _: &BodyState,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let t = tokens(theme);
        let d = self.data;
        let cols = d.cols(bounds.width);

        let base = self.cache.draw(renderer, bounds.size(), |frame| {
            paint::background(frame, t, cols);
            for (di, day) in d.layout.days.iter().enumerate() {
                for b in &day.timed {
                    let ev = &d.events[b.key];
                    let p = Paint::new(d.color(&ev.calendar), t);
                    if let Some(tr) = travel_rect(cols, di, b) {
                        let warn = d.warnings.contains_key(&b.key);
                        paint::travel(frame, t, &p, tr, ev, warn);
                    }
                    let rect = chip_rect(cols, di, b);
                    paint::chip(frame, t, &p, rect, ev, d.days.len() == 1);
                    if ev.todo.is_some() && d.locks.get(b.key).copied().flatten() == Some(SAVING) {
                        paint::fade(frame, t, rect);
                    }
                }
            }
        });

        let mut overlay = Frame::new(renderer, bounds.size());
        let rects = self.rects(bounds.width);
        let preview = d.gesture.preview();

        // The original chip fades while it moves (not for a copy).
        let fading = match &preview {
            Some(Preview::Move {
                key, copy: false, ..
            })
            | Some(Preview::Resize { key, .. }) => Some(*key),
            _ => None,
        };
        if let Some(key) = fading {
            for (di, day) in d.layout.days.iter().enumerate() {
                for b in day.timed.iter().filter(|b| &d.events[b.key].key == key) {
                    if let Some(tr) = travel_rect(cols, di, b) {
                        paint::fade(&mut overlay, t, tr);
                    }
                    paint::fade(&mut overlay, t, chip_rect(cols, di, b));
                }
            }
        }

        let creating = match &preview {
            Some(Preview::Create { start, end }) => Some((*start, *end)),
            _ => d.pending_create,
        };
        if let Some((s, e)) = creating {
            let label = format!("{} – {}", paint::hhmm(s), paint::hhmm(e));
            for r in span_rects(cols, d.days, s, e) {
                paint::region(&mut overlay, t, r, &label);
            }
        }

        if let Some(i) = d.selected_index()
            && preview.is_none()
            && let Some((_, r)) = rects.iter().find(|(k, _)| *k == i)
        {
            paint::outline(&mut overlay, *r, t.focus_outline, 2.0);
        }
        let pointer = cursor.position_in(bounds);
        // Hovering a tick tints its circle.
        if d.gesture.is_idle()
            && let Some(p) = pointer
            && let Some(i) = hit(&rects, p)
            && d.events[i].todo.is_some_and(|x| !x.locked)
            && let Some((_, r)) = rects.iter().find(|(k, _)| *k == i)
            && paint::todo_tick_rect(*r).contains(p)
        {
            paint::todo_tick_hover(&mut overlay, t, *r, d.color(&d.events[i].calendar));
        }
        if d.gesture.is_idle()
            && let Some(p) = pointer
            && let Some(i) = hit(&rects, p)
            && let Some((_, r)) = rects.iter().find(|(k, _)| *k == i)
        {
            let color = Paint::new(d.color(&d.events[i].calendar), t).hover_line;
            paint::outline(&mut overlay, *r, color, 1.0);
        }
        if let Some(di) = d.days.iter().position(|x| *x == d.today) {
            let y = (d.now.time().hour() * 60 + d.now.time().minute()) as f32 / 60.0 * cols.hour;
            paint::now_line(
                &mut overlay,
                t,
                cols.day_x(di),
                cols.day_x(di) + cols.day_width(di),
                y,
            );
        }

        match &preview {
            Some(Preview::Move {
                key,
                start,
                end,
                copy,
            }) => self.draw_preview(&mut overlay, t, bounds, key, *start, *end, *copy, false),
            Some(Preview::Resize { key, start, end }) => {
                self.draw_preview(&mut overlay, t, bounds, key, *start, *end, false, true)
            }
            Some(Preview::Refused { reason, at }) => {
                paint::tooltip(
                    &mut overlay,
                    t,
                    reason,
                    Point::new(at.x, at.y),
                    bounds.size(),
                );
            }
            _ => {}
        }

        // TRV-3: hovering a warning strip names the event it runs into.
        if d.gesture.is_idle()
            && let Some(p) = pointer
        {
            'outer: for (di, day) in d.layout.days.iter().enumerate() {
                for b in &day.timed {
                    if let (Some(prev), Some(tr)) =
                        (d.warnings.get(&b.key), travel_rect(cols, di, b))
                        && tr.contains(p)
                    {
                        let name = &d.events[*prev].data.summary;
                        let label = format!("Thời gian di chuyển chồng lên “{name}”");
                        paint::tooltip(&mut overlay, t, &label, p, bounds.size());
                        break 'outer;
                    }
                }
            }
        }
        vec![base, overlay.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        _: &BodyState,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        match self.data.gesture {
            Gesture::Moving { copy: true, .. } => return mouse::Interaction::Copy,
            Gesture::Moving { .. } => return mouse::Interaction::Grabbing,
            Gesture::Resizing { .. } => return mouse::Interaction::ResizingVertically,
            Gesture::Creating { .. } => return mouse::Interaction::Crosshair,
            Gesture::Refused { .. } => return mouse::Interaction::NotAllowed,
            Gesture::Idle | Gesture::Pressed { .. } => {}
        }
        let Some(p) = cursor.position_in(bounds) else {
            return mouse::Interaction::default();
        };
        let c = self.data.cols(bounds.width);
        match press_hit(c, &self.data.layout.days, p) {
            Some((i, _, edge)) => match self.data.locks.get(i).copied().flatten() {
                Some(SAVING) => mouse::Interaction::Progress,
                None if edge && self.data.events[i].todo.is_none() => {
                    mouse::Interaction::ResizingVertically
                }
                _ => mouse::Interaction::Pointer,
            },
            None => mouse::Interaction::default(),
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
    fn shifted(&self, r: Rectangle) -> Rectangle {
        Rectangle {
            y: r.y + self.data.names_h(),
            ..r
        }
    }

    fn collapse_rect(&self) -> Rectangle {
        Rectangle {
            x: 0.0,
            y: self.data.names_h() + g::ALL_DAY_PAD,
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
        if self.data.expanded && self.collapse_rect().contains(p) {
            return Some(Action::publish(GridMsg::CollapseAllDay).and_capture());
        }
        if strip
            .overflow
            .iter()
            .any(|(_, _, r)| self.shifted(*r).contains(p))
        {
            return Some(Action::publish(GridMsg::ExpandAllDay).and_capture());
        }
        let rects: Vec<_> = strip
            .bars
            .iter()
            .map(|(k, r, _, _)| (*k, self.shifted(*r)))
            .collect();
        if let Some(i) = hit(&rects, p)
            && self.data.events[i].todo.is_some_and(|t| !t.locked)
            && let Some((_, r)) = rects.iter().find(|(k, _)| *k == i)
            && paint::todo_tick_rect(*r).contains(p)
        {
            return Some(Action::publish(GridMsg::TodoTick(i)).and_capture());
        }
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

        let top = d.names_h();
        // Strip background and the separator under the header.
        f.fill_rectangle(
            Point::new(0.0, top),
            Size::new(bounds.width, bounds.height - top),
            t.bg_muted,
        );
        for y in [top, bounds.height - 0.5] {
            f.stroke(
                &Path::line(Point::new(0.0, y), Point::new(bounds.width, y)),
                canvas::Stroke::default()
                    .with_color(t.border_default)
                    .with_width(1.0),
            );
        }
        let mut lines: Vec<f32> = (0..cols.ndays).map(|i| cols.day_x(i)).collect();
        lines.extend(cols.gutters().into_iter().skip(1));
        for x in lines {
            f.stroke(
                &Path::line(Point::new(x, 0.0), Point::new(x, bounds.height)),
                canvas::Stroke::default()
                    .with_color(t.border_muted)
                    .with_width(1.0),
            );
        }

        // Left labels: time zone above, "Cả ngày" or "Thu gọn" below.
        if d.plan.is_none() {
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
        }
        let label = if d.expanded {
            "˄ Thu gọn"
        } else {
            "Cả ngày"
        };
        let lc = if d.expanded { t.fg_accent } else { t.fg_muted };
        for gx in cols.gutters() {
            paint::text(
                &mut f,
                label,
                Point::new(
                    gx + g::TIME_COLUMN - g::CHIP_PAD_X,
                    top + g::ALL_DAY_PAD + 3.0,
                ),
                lc,
                g::HOUR_LABEL_TEXT,
                false,
                g::TIME_COLUMN,
                iced::Alignment::End,
            );
        }

        // Day names: "T2 7"; today in accent with a round badge.
        let names: &[NaiveDate] = if d.plan.is_some() { &[] } else { d.days };
        for (i, day) in names.iter().enumerate() {
            let is_today = *day == d.today;
            let cx = cols.day_x(i) + cols.day_width(i) / 2.0;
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
            let r = self.shifted(*r);
            let ev = &d.events[*idx];
            let p = CalendarPaint::new(d.color(&ev.calendar), t);
            if ev.todo.is_some() {
                paint::todo_row(&mut f, t, &p, r, ev);
                continue;
            }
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
            let r = self.shifted(*r);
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
            .any(|(_, r, _, _)| self.shifted(*r).contains(p))
            || strip
                .overflow
                .iter()
                .any(|(_, _, r)| self.shifted(*r).contains(p))
            || (self.data.expanded && self.collapse_rect().contains(p));
        if over {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
}
