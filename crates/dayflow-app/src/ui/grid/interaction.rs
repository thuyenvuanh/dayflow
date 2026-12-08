//! INT-1..6: the pointer state machine of the time grid. Pure: the canvas
//! turns mouse events into [`GridPoint`]s, the app keeps one [`Gesture`] in
//! `MainState` (Esc, auto-scroll and refreshes need it too) and acts on the
//! [`Outcome`] of a release.

use chrono::{Days, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta, Timelike};
use dayflow_core::OccKey;
use iced::Rectangle;

/// Drop positions snap to :00/:15/:30/:45 (PRP Q1).
pub const SNAP_MIN: i64 = 15;
/// Pointer travel before a press becomes a drag.
pub const THRESHOLD_PX: f32 = 4.0;

/// A pointer position on the grid: the day column under it, minutes since
/// 00:00 of that day (`0..=1440`, not snapped), and canvas pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridPoint {
    pub date: NaiveDate,
    /// The column accepts drops and new events (not Plan mode's "Hôm nay").
    pub editable: bool,
    pub minute: f32,
    pub x: f32,
    pub y: f32,
}

impl GridPoint {
    fn at(&self) -> NaiveDateTime {
        midnight(self.date) + TimeDelta::minutes(self.minute.round() as i64)
    }
}

/// The event under the pointer when the button went down.
#[derive(Debug, Clone, PartialEq)]
pub struct Grabbed {
    pub key: OccKey,
    pub start: NaiveDateTime,
    pub end: NaiveDateTime,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PressTarget {
    Chip(Grabbed),
    /// The bottom edge of a chip (INT-3).
    BottomEdge(Grabbed),
    Empty,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub enum Gesture {
    #[default]
    Idle,
    /// Button down, not yet past [`THRESHOLD_PX`].
    Pressed {
        target: PressTarget,
        at: GridPoint,
        /// Chip rectangle in window space, for the popover of a click.
        anchor: Option<Rectangle>,
        /// Why this press may not become a drag (offline, saving...).
        lock: Option<&'static str>,
        double: bool,
    },
    /// INT-2 / INT-5: `grab` = pointer time minus the event's start.
    Moving {
        ev: Grabbed,
        grab: TimeDelta,
        /// Days between the event's start and the grabbed part (a chip after midnight).
        shift: u64,
        start: NaiveDateTime,
        copy: bool,
        /// Dragged out of a read-only column: always a copy (Plan mode).
        force_copy: bool,
        /// The pointer is over a read-only column: releasing cancels.
        blocked: bool,
    },
    /// INT-3.
    Resizing { ev: Grabbed, end: NaiveDateTime },
    /// INT-6: minutes of `date`.
    Creating {
        date: NaiveDate,
        anchor: f32,
        current: f32,
    },
    /// A drag on something locked: shows `reason` until the button is up.
    Refused { reason: &'static str, at: GridPoint },
}

/// A finished move or resize.
#[derive(Debug, Clone, PartialEq)]
pub struct Drop {
    pub key: OccKey,
    pub start: NaiveDateTime,
    pub end: NaiveDateTime,
    /// Duplicate instead of moving (Alt/Ctrl held at release).
    pub copy: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    None,
    /// Released before the threshold: select the chip / clear the selection.
    Click {
        target: PressTarget,
        anchor: Option<Rectangle>,
    },
    /// Double click on empty space: a one-hour event (PRP Q5).
    QuickCreate {
        start: NaiveDateTime,
        end: NaiveDateTime,
    },
    Commit(Drop),
    /// Open the create form on this range.
    Create {
        start: NaiveDateTime,
        end: NaiveDateTime,
    },
}

/// Lock reason of a press on empty space in a read-only column.
pub const READ_ONLY: &str = "Chỉ xem";

/// What the overlay draws for the current gesture.
#[derive(Debug, Clone, PartialEq)]
pub enum Preview<'a> {
    Move {
        key: &'a OccKey,
        start: NaiveDateTime,
        end: NaiveDateTime,
        copy: bool,
    },
    Resize {
        key: &'a OccKey,
        start: NaiveDateTime,
        end: NaiveDateTime,
    },
    Create {
        start: NaiveDateTime,
        end: NaiveDateTime,
    },
    Refused {
        reason: &'static str,
        at: GridPoint,
    },
}

fn midnight(d: NaiveDate) -> NaiveDateTime {
    d.and_time(NaiveTime::MIN)
}

/// Nearest quarter hour (wall clock).
pub fn snap(t: NaiveDateTime) -> NaiveDateTime {
    let m = i64::from(t.hour() * 60 + t.minute());
    let rounded = (m + SNAP_MIN / 2) / SNAP_MIN * SNAP_MIN;
    midnight(t.date()) + TimeDelta::minutes(rounded)
}

fn floor_q(min: f32) -> i64 {
    (min.max(0.0) as i64 / SNAP_MIN * SNAP_MIN).min(1440 - SNAP_MIN)
}

fn ceil_q(min: f32) -> i64 {
    let m = min.clamp(0.0, 1440.0).ceil() as i64;
    ((m + SNAP_MIN - 1) / SNAP_MIN * SNAP_MIN).min(1440)
}

/// The range a click-drag on empty space covers (same day, both directions).
pub fn create_range(date: NaiveDate, anchor: f32, current: f32) -> (NaiveDateTime, NaiveDateTime) {
    let (lo, hi) = if current >= anchor {
        (
            floor_q(anchor),
            ceil_q(current).max(floor_q(anchor) + SNAP_MIN),
        )
    } else {
        (floor_q(current), floor_q(anchor) + SNAP_MIN)
    };
    let day = midnight(date);
    (
        day + TimeDelta::minutes(lo),
        day + TimeDelta::minutes(hi.min(1440)),
    )
}

/// One hour from the quarter hour under the pointer (double click).
pub fn quick_range(p: &GridPoint) -> (NaiveDateTime, NaiveDateTime) {
    let start = midnight(p.date) + TimeDelta::minutes(floor_q(p.minute));
    (start, start + TimeDelta::hours(1))
}

impl Gesture {
    pub fn press(
        target: PressTarget,
        at: GridPoint,
        anchor: Option<Rectangle>,
        lock: Option<&'static str>,
        double: bool,
    ) -> Self {
        Self::Pressed {
            target,
            at,
            anchor,
            lock,
            double,
        }
    }

    pub fn is_idle(&self) -> bool {
        matches!(self, Self::Idle)
    }

    /// A drag is shown (past the threshold): Esc cancels it, edges scroll.
    pub fn is_dragging(&self) -> bool {
        matches!(
            self,
            Self::Moving { .. } | Self::Resizing { .. } | Self::Creating { .. }
        )
    }

    /// Pointer moved with the button down. `copy` = Alt or Ctrl is held.
    pub fn drag(&mut self, p: GridPoint, copy: bool) {
        if let Self::Pressed {
            target, at, lock, ..
        } = self
        {
            let far = (p.x - at.x).hypot(p.y - at.y) > THRESHOLD_PX;
            if !far {
                return;
            }
            let at = *at;
            let read_only = !at.editable;
            let target = match target.clone() {
                // A read-only column has no resize: the edge is the chip.
                PressTarget::BottomEdge(ev) if read_only => PressTarget::Chip(ev),
                t => t,
            };
            *self = match (lock, target) {
                (Some(reason), _) => Self::Refused { reason, at },
                (None, PressTarget::Empty) if read_only => Self::Refused {
                    reason: READ_ONLY,
                    at,
                },
                (None, PressTarget::Chip(ev)) => Self::Moving {
                    grab: at.at() - ev.start,
                    shift: (at.date - ev.start.date()).num_days().max(0) as u64,
                    start: ev.start,
                    ev,
                    copy: copy || read_only,
                    force_copy: read_only,
                    blocked: read_only,
                },
                (None, PressTarget::BottomEdge(ev)) => Self::Resizing { end: ev.end, ev },
                (None, PressTarget::Empty) => Self::Creating {
                    date: at.date,
                    anchor: at.minute,
                    current: at.minute,
                },
            };
        }
        match self {
            Self::Moving {
                grab,
                shift,
                start,
                copy: c,
                force_copy,
                blocked,
                ..
            } => {
                *blocked = !p.editable;
                let raw = snap(p.at() - *grab);
                // The start never goes before 00:00 of its drop day; the drop
                // day of a part after midnight is the column minus `shift`.
                let floor = midnight(p.date)
                    .checked_sub_days(Days::new(*shift))
                    .unwrap_or(raw);
                *start = raw.max(floor);
                *c = copy || *force_copy;
            }
            Self::Resizing { ev, end } => {
                *end = snap(p.at()).max(ev.start + TimeDelta::minutes(SNAP_MIN));
            }
            Self::Creating { current, .. } => *current = p.minute.clamp(0.0, 1440.0),
            Self::Refused { at, .. } => *at = p,
            Self::Idle | Self::Pressed { .. } => {}
        }
    }

    /// Alt/Ctrl pressed or released mid-drag: the preview follows (INT-5).
    pub fn set_copy(&mut self, on: bool) {
        if let Self::Moving {
            copy, force_copy, ..
        } = self
        {
            *copy = on || *force_copy;
        }
    }

    /// Button released at `p`; the gesture ends.
    pub fn release(&mut self, p: GridPoint, copy: bool) -> Outcome {
        self.drag(p, copy);
        match std::mem::take(self) {
            Self::Idle | Self::Refused { .. } => Outcome::None,
            Self::Pressed {
                target,
                anchor,
                double,
                lock,
                at,
            } => match target {
                PressTarget::Empty if double && lock.is_none() && at.editable => {
                    let (start, end) = quick_range(&at);
                    Outcome::QuickCreate { start, end }
                }
                PressTarget::BottomEdge(ev) => Outcome::Click {
                    target: PressTarget::Chip(ev),
                    anchor,
                },
                target => Outcome::Click { target, anchor },
            },
            Self::Moving {
                ev,
                start,
                copy,
                blocked,
                ..
            } => {
                if start == ev.start || blocked {
                    return Outcome::None;
                }
                Outcome::Commit(Drop {
                    end: start + (ev.end - ev.start),
                    key: ev.key,
                    start,
                    copy,
                })
            }
            Self::Resizing { ev, end } => {
                if end == ev.end {
                    return Outcome::None;
                }
                Outcome::Commit(Drop {
                    key: ev.key,
                    start: ev.start,
                    end,
                    copy: false,
                })
            }
            Self::Creating {
                date,
                anchor,
                current,
            } => {
                let (start, end) = create_range(date, anchor, current);
                Outcome::Create { start, end }
            }
        }
    }

    /// Esc: drop the gesture without writing.
    pub fn cancel(&mut self) {
        *self = Self::Idle;
    }

    pub fn preview(&self) -> Option<Preview<'_>> {
        match self {
            Self::Moving { blocked: true, .. } => None,
            Self::Moving {
                ev, start, copy, ..
            } => Some(Preview::Move {
                key: &ev.key,
                start: *start,
                end: *start + (ev.end - ev.start),
                copy: *copy,
            }),
            Self::Resizing { ev, end } => Some(Preview::Resize {
                key: &ev.key,
                start: ev.start,
                end: *end,
            }),
            Self::Creating {
                date,
                anchor,
                current,
            } => {
                let (start, end) = create_range(*date, *anchor, *current);
                Some(Preview::Create { start, end })
            }
            Self::Refused { reason, at } => Some(Preview::Refused { reason, at: *at }),
            Self::Idle | Self::Pressed { .. } => None,
        }
    }

    /// The event being moved or resized (the original chip is drawn faded).
    pub fn dragged(&self) -> Option<&OccKey> {
        match self {
            Self::Moving { ev, .. } | Self::Resizing { ev, .. } => Some(&ev.key),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use url::Url;

    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).expect("date")
    }

    fn t(day: u32, h: u32, m: u32) -> NaiveDateTime {
        d(day).and_hms_opt(h, m, 0).expect("time")
    }

    /// Pixels follow minutes (48px per hour), so threshold tests are honest.
    fn pt(day: u32, minute: f32) -> GridPoint {
        GridPoint {
            date: d(day),
            editable: day != 1,
            minute,
            x: day as f32 * 100.0,
            y: minute * 0.8,
        }
    }

    fn ev(start: NaiveDateTime, end: NaiveDateTime) -> Grabbed {
        Grabbed {
            key: OccKey {
                href: Url::parse("https://x.invalid/c/e.ics").expect("url"),
                recurrence_id: None,
            },
            start,
            end,
        }
    }

    fn chip(start: NaiveDateTime, end: NaiveDateTime, at: GridPoint) -> Gesture {
        Gesture::press(PressTarget::Chip(ev(start, end)), at, None, None, false)
    }

    fn commit(o: Outcome) -> Drop {
        match o {
            Outcome::Commit(d) => d,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn release_before_the_threshold_is_a_click() {
        let mut g = chip(t(8, 9, 0), t(8, 10, 0), pt(8, 570.0));
        let o = g.release(pt(8, 573.0), false); // 2.4px
        assert!(matches!(
            o,
            Outcome::Click {
                target: PressTarget::Chip(_),
                ..
            }
        ));
        assert!(g.is_idle());
        let mut g = Gesture::press(PressTarget::Empty, pt(8, 600.0), None, None, false);
        assert!(matches!(
            g.release(pt(8, 600.0), false),
            Outcome::Click {
                target: PressTarget::Empty,
                ..
            }
        ));
    }

    #[test]
    fn move_snaps_to_round_quarters() {
        // 09:10-10:10 grabbed at 09:30, dropped with the pointer at 14:37.
        let mut g = chip(t(8, 9, 10), t(8, 10, 10), pt(8, 570.0));
        let o = commit(g.release(pt(8, 14.0 * 60.0 + 37.0), false));
        // 14:37 - 20 min = 14:17 -> 14:15.
        assert_eq!((o.start, o.end), (t(8, 14, 15), t(8, 15, 15)));
        assert!(!o.copy);
    }

    #[test]
    fn move_to_another_day_keeps_the_time() {
        let mut g = chip(t(8, 9, 0), t(8, 10, 0), pt(8, 540.0));
        let o = commit(g.release(pt(10, 540.0), false));
        assert_eq!((o.start, o.end), (t(10, 9, 0), t(10, 10, 0)));
    }

    #[test]
    fn move_clamps_to_midnight_and_may_cross_it() {
        let mut g = chip(t(8, 9, 0), t(8, 10, 0), pt(8, 570.0));
        g.drag(pt(8, 300.0), false);
        let o = commit(g.release(pt(8, 5.0), false));
        assert_eq!(o.start, t(8, 0, 0));
        // 23:00-01:00 moved down half an hour still crosses midnight.
        let mut g = chip(t(8, 23, 0), t(9, 1, 0), pt(8, 1385.0));
        let o = commit(g.release(pt(8, 1415.0), false));
        assert_eq!((o.start, o.end), (t(8, 23, 30), t(9, 1, 30)));
    }

    #[test]
    fn grabbing_the_part_after_midnight_keeps_the_offset() {
        // 23:00-01:00 grabbed at 00:30 of the next day, moved one hour later.
        let mut g = chip(t(8, 23, 0), t(9, 1, 0), pt(9, 30.0));
        let o = commit(g.release(pt(9, 90.0), false));
        assert_eq!((o.start, o.end), (t(9, 0, 0), t(9, 2, 0)));
        // Half an hour up: still before midnight.
        let mut g = chip(t(8, 23, 0), t(9, 1, 0), pt(9, 30.0));
        let o = commit(g.release(pt(9, 0.0), false));
        assert_eq!(o.start, t(8, 22, 30));
    }

    #[test]
    fn drop_in_place_writes_nothing() {
        let mut g = chip(t(8, 9, 0), t(8, 10, 0), pt(8, 570.0));
        g.drag(pt(8, 700.0), false);
        assert_eq!(g.release(pt(8, 572.0), false), Outcome::None);
    }

    #[test]
    fn escape_cancels() {
        let mut g = chip(t(8, 9, 0), t(8, 10, 0), pt(8, 570.0));
        g.drag(pt(8, 700.0), false);
        assert!(g.is_dragging());
        g.cancel();
        assert_eq!(g.release(pt(8, 700.0), false), Outcome::None);
    }

    #[test]
    fn copy_follows_the_modifier_at_release() {
        let mut g = chip(t(8, 9, 0), t(8, 10, 0), pt(8, 570.0));
        g.drag(pt(8, 700.0), true);
        assert!(matches!(
            g.preview(),
            Some(Preview::Move { copy: true, .. })
        ));
        g.set_copy(false);
        assert!(matches!(
            g.preview(),
            Some(Preview::Move { copy: false, .. })
        ));
        assert!(commit(g.release(pt(8, 700.0), true)).copy);
    }

    #[test]
    fn resize_snaps_and_keeps_fifteen_minutes() {
        let edge = |at| {
            Gesture::press(
                PressTarget::BottomEdge(ev(t(8, 9, 0), t(8, 10, 0))),
                at,
                None,
                None,
                false,
            )
        };
        let mut g = edge(pt(8, 598.0));
        let o = commit(g.release(pt(8, 628.0), false));
        assert_eq!((o.start, o.end), (t(8, 9, 0), t(8, 10, 30)));
        let mut g = edge(pt(8, 598.0));
        let o = commit(g.release(pt(8, 400.0), false));
        assert_eq!(o.end, t(8, 9, 15));
        // Past midnight: the end moves to the next day.
        let mut g = edge(pt(8, 598.0));
        let o = commit(g.release(pt(9, 61.0), false));
        assert_eq!(o.end, t(9, 1, 0));
    }

    #[test]
    fn create_drags_down_and_up() {
        let mut g = Gesture::press(PressTarget::Empty, pt(8, 607.0), None, None, false);
        assert_eq!(
            g.release(pt(8, 683.0), false),
            Outcome::Create {
                start: t(8, 10, 0),
                end: t(8, 11, 30)
            }
        );
        let mut g = Gesture::press(PressTarget::Empty, pt(8, 683.0), None, None, false);
        assert_eq!(
            g.release(pt(8, 607.0), false),
            Outcome::Create {
                start: t(8, 10, 0),
                end: t(8, 11, 30)
            }
        );
        // Another column: still the pressed day.
        let mut g = Gesture::press(PressTarget::Empty, pt(8, 600.0), None, None, false);
        let o = g.release(pt(9, 660.0), false);
        assert_eq!(
            o,
            Outcome::Create {
                start: t(8, 10, 0),
                end: t(8, 11, 0)
            }
        );
    }

    #[test]
    fn double_click_on_empty_space_is_one_hour() {
        let mut g = Gesture::press(PressTarget::Empty, pt(8, 610.0), None, None, true);
        assert_eq!(
            g.release(pt(8, 610.0), false),
            Outcome::QuickCreate {
                start: t(8, 10, 0),
                end: t(8, 11, 0)
            }
        );
    }

    #[test]
    fn locked_press_never_drags() {
        let mut g = Gesture::press(
            PressTarget::Chip(ev(t(8, 9, 0), t(8, 10, 0))),
            pt(8, 570.0),
            None,
            Some("Đang ngoại tuyến"),
            false,
        );
        g.drag(pt(8, 700.0), false);
        assert!(matches!(g.preview(), Some(Preview::Refused { .. })));
        assert_eq!(g.release(pt(8, 700.0), false), Outcome::None);
        let mut g = Gesture::press(PressTarget::Empty, pt(8, 610.0), None, Some("x"), true);
        assert!(matches!(
            g.release(pt(8, 610.0), false),
            Outcome::Click { .. }
        ));
    }

    #[test]
    fn snap_rounds_to_the_nearest_quarter() {
        assert_eq!(snap(t(8, 9, 7)), t(8, 9, 0));
        assert_eq!(snap(t(8, 9, 8)), t(8, 9, 15));
        assert_eq!(snap(t(8, 23, 53)), t(9, 0, 0));
    }

    /// Day 1 is the read-only column in these tests (`pt`).
    #[test]
    fn read_only_column_copies_out_and_refuses_drops_and_creates() {
        let mut g = chip(t(1, 9, 0), t(1, 10, 0), pt(1, 570.0));
        g.drag(pt(2, 570.0), false);
        assert!(matches!(
            g.preview(),
            Some(Preview::Move { copy: true, .. })
        ));
        g.set_copy(false);
        assert!(matches!(
            g.preview(),
            Some(Preview::Move { copy: true, .. })
        ));
        let o = commit(g.release(pt(2, 570.0), false));
        assert!(o.copy);
        assert_eq!((o.start, o.end), (t(2, 9, 0), t(2, 10, 0)));
        // Back over the read-only column: no preview, release cancels.
        let mut g = chip(t(1, 9, 0), t(1, 10, 0), pt(1, 570.0));
        g.drag(pt(2, 600.0), false);
        g.drag(pt(1, 700.0), false);
        assert_eq!(g.preview(), None);
        assert_eq!(g.release(pt(1, 700.0), false), Outcome::None);
        // A plan event cannot be moved into it either.
        let mut g = chip(t(2, 9, 0), t(2, 10, 0), pt(2, 570.0));
        assert_eq!(g.release(pt(1, 700.0), false), Outcome::None);
        // Its bottom edge is just the chip; empty space does not create.
        let mut g = Gesture::press(
            PressTarget::BottomEdge(ev(t(1, 9, 0), t(1, 10, 0))),
            pt(1, 598.0),
            None,
            None,
            false,
        );
        g.drag(pt(2, 640.0), false);
        assert!(matches!(g, Gesture::Moving { .. }));
        let mut g = Gesture::press(PressTarget::Empty, pt(1, 600.0), None, None, false);
        g.drag(pt(1, 700.0), false);
        assert!(matches!(
            g.preview(),
            Some(Preview::Refused {
                reason: READ_ONLY,
                ..
            })
        ));
        assert_eq!(g.release(pt(1, 700.0), false), Outcome::None);
    }
}
