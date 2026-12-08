//! CORE-3: pure layout of events into a day/week grid.
//!
//! Works on wall-clock time of the PC (`NaiveDateTime`), so it needs no time
//! zone and no pixels: boxes are in minutes of the day. The UI maps minutes to
//! pixels and columns to widths.

use chrono::{Days, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta, Timelike};

/// Minimum space a timed event takes up when stacking columns (a 5-minute
/// event still needs a readable chip).
pub const MIN_OCCUPIED_MIN: i64 = 15;
pub const MINUTES_PER_DAY: u16 = 1440;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutItem<K> {
    pub key: K,
    /// Local wall-clock time. For all-day items: midnight of the first day.
    pub start: NaiveDateTime,
    /// Exclusive. For all-day items: midnight of the day after the last day.
    pub end: NaiveDateTime,
    pub all_day: bool,
    /// Travel time before the start.
    pub travel: Option<TimeDelta>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimedBox<K> {
    pub key: K,
    /// Minutes since 00:00 of the day, `0..=1440`, clipped to the day.
    pub top_min: u16,
    pub bottom_min: u16,
    /// Top of the travel strip (only when it starts above `top_min`).
    pub travel_top_min: Option<u16>,
    pub col: u8,
    /// Number of columns in this box's overlap cluster.
    pub cols: u8,
    pub continues_before: bool,
    pub continues_after: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayLayout<K> {
    pub date: NaiveDate,
    pub timed: Vec<TimedBox<K>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllDayBar<K> {
    pub key: K,
    /// Index into the day list.
    pub first_day: u8,
    pub span: u8,
    pub row: u8,
    pub clipped_before: bool,
    pub clipped_after: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllDayLayout<K> {
    pub bars: Vec<AllDayBar<K>>,
    pub rows: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeekLayout<K> {
    pub days: Vec<DayLayout<K>>,
    pub all_day: AllDayLayout<K>,
}

/// Lays out `items` for the consecutive `days`.
pub fn layout<K: Clone>(items: &[LayoutItem<K>], days: &[NaiveDate]) -> WeekLayout<K> {
    WeekLayout {
        days: days
            .iter()
            .map(|&date| DayLayout {
                date,
                timed: layout_day(items, date),
            })
            .collect(),
        all_day: layout_all_day(items, days),
    }
}

fn minute_of(t: NaiveDateTime) -> u16 {
    (t.time().hour() * 60 + t.time().minute()) as u16
}

struct Seg<K> {
    boxed: TimedBox<K>,
    occ_start: i64,
    occ_end: i64,
}

fn layout_day<K: Clone>(items: &[LayoutItem<K>], date: NaiveDate) -> Vec<TimedBox<K>> {
    let day_start = date.and_time(NaiveTime::MIN);
    let Some(next) = date.checked_add_days(Days::new(1)) else {
        return Vec::new();
    };
    let day_end = next.and_time(NaiveTime::MIN);

    let mut segs: Vec<Seg<K>> = Vec::new();
    for it in items.iter().filter(|i| !i.all_day) {
        // `end` is exclusive; a zero-length event still occupies a minute.
        let end = it.end.max(it.start + TimeDelta::minutes(1));
        if end <= day_start || it.start >= day_end {
            continue;
        }
        let continues_before = it.start < day_start;
        let continues_after = end > day_end;
        let top = if continues_before {
            0
        } else {
            minute_of(it.start)
        };
        let bottom = if end >= day_end {
            MINUTES_PER_DAY
        } else {
            minute_of(end).max(top + 1)
        };

        let travel_top = match it.travel {
            Some(t) if !continues_before && t > TimeDelta::zero() => {
                let from = (it.start - t).max(day_start);
                let m = if from < day_start { 0 } else { minute_of(from) };
                (m < top).then_some(m)
            }
            _ => None,
        };
        let occ_start = i64::from(travel_top.unwrap_or(top));
        let occ_end = i64::from(bottom).max(i64::from(top) + MIN_OCCUPIED_MIN);
        segs.push(Seg {
            boxed: TimedBox {
                key: it.key.clone(),
                top_min: top,
                bottom_min: bottom,
                travel_top_min: travel_top,
                col: 0,
                cols: 1,
                continues_before,
                continues_after,
            },
            occ_start,
            occ_end,
        });
    }

    // Earliest first; longer first on ties, so the big event takes column 0.
    segs.sort_by_key(|s| (s.occ_start, -(s.occ_end - s.occ_start)));

    let mut out: Vec<TimedBox<K>> = Vec::with_capacity(segs.len());
    let mut cluster_first = 0usize;
    let mut cluster_end = i64::MIN;
    let mut col_ends: Vec<i64> = Vec::new();
    for s in segs {
        if s.occ_start >= cluster_end {
            finish_cluster(&mut out[cluster_first..], col_ends.len());
            cluster_first = out.len();
            col_ends.clear();
        }
        cluster_end = if col_ends.is_empty() {
            s.occ_end
        } else {
            cluster_end.max(s.occ_end)
        };
        let col = match col_ends.iter().position(|&e| e <= s.occ_start) {
            Some(c) => {
                col_ends[c] = s.occ_end;
                c
            }
            None => {
                col_ends.push(s.occ_end);
                col_ends.len() - 1
            }
        };
        let mut b = s.boxed;
        b.col = col as u8;
        out.push(b);
    }
    finish_cluster(&mut out[cluster_first..], col_ends.len());
    out
}

fn finish_cluster<K>(cluster: &mut [TimedBox<K>], cols: usize) {
    for b in cluster {
        b.cols = cols.max(1) as u8;
    }
}

fn layout_all_day<K: Clone>(items: &[LayoutItem<K>], days: &[NaiveDate]) -> AllDayLayout<K> {
    let (Some(&first), Some(&last)) = (days.first(), days.last()) else {
        return AllDayLayout {
            bars: Vec::new(),
            rows: 0,
        };
    };
    let n = days.len() as i64;
    // (first_day, span, clipped_before, clipped_after, item index)
    let mut cand: Vec<(i64, i64, bool, bool, usize)> = Vec::new();
    for (idx, it) in items.iter().enumerate().filter(|(_, i)| i.all_day) {
        let s = (it.start.date() - first).num_days();
        let e = ((it.end.date() - first).num_days()).max(s + 1); // exclusive, at least 1 day
        if e <= 0 || s >= n || it.start.date() > last {
            continue;
        }
        let (cs, ce) = (s.max(0), e.min(n));
        cand.push((cs, ce - cs, s < 0, e > n, idx));
    }
    cand.sort_by_key(|&(first_day, span, _, _, idx)| (first_day, -span, idx));

    let mut row_ends: Vec<i64> = Vec::new();
    let mut bars = Vec::with_capacity(cand.len());
    for (fd, span, cb, ca, idx) in cand {
        let row = match row_ends.iter().position(|&e| e <= fd) {
            Some(r) => {
                row_ends[r] = fd + span;
                r
            }
            None => {
                row_ends.push(fd + span);
                row_ends.len() - 1
            }
        };
        bars.push(AllDayBar {
            key: items[idx].key.clone(),
            first_day: fd as u8,
            span: span as u8,
            row: row as u8,
            clipped_before: cb,
            clipped_after: ca,
        });
    }
    AllDayLayout {
        rows: row_ends.len() as u8,
        bars,
    }
}

/// TRV-3: events whose travel time runs into the event before them.
/// Returns `(event, previous)` pairs; the previous one is the timed event
/// (not itself) that ends latest after `start - travel` and starts before
/// `start`. All-day events never count. Callers pass only visible calendars.
pub fn travel_conflicts<K: Clone>(items: &[LayoutItem<K>]) -> Vec<(K, K)> {
    let mut out = Vec::new();
    for (i, a) in items.iter().enumerate() {
        let Some(travel) = a.travel.filter(|t| *t > TimeDelta::zero()) else {
            continue;
        };
        if a.all_day {
            continue;
        }
        let leave = a.start - travel;
        let prev = items
            .iter()
            .enumerate()
            .filter(|(j, b)| *j != i && !b.all_day && b.end > leave && b.start < a.start)
            .max_by_key(|(_, b)| (b.end, b.start));
        if let Some((_, b)) = prev {
            out.push((a.key.clone(), b.key.clone()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).expect("date")
    }
    fn at(day: u32, h: u32, m: u32) -> NaiveDateTime {
        d(day).and_hms_opt(h, m, 0).expect("time")
    }
    fn item(key: u32, s: NaiveDateTime, e: NaiveDateTime) -> LayoutItem<u32> {
        LayoutItem {
            key,
            start: s,
            end: e,
            all_day: false,
            travel: None,
        }
    }
    fn all_day(key: u32, first: u32, end_excl: u32) -> LayoutItem<u32> {
        LayoutItem {
            key,
            start: d(first).and_time(NaiveTime::MIN),
            end: d(end_excl).and_time(NaiveTime::MIN),
            all_day: true,
            travel: None,
        }
    }
    fn week() -> Vec<NaiveDate> {
        (7..=13).map(d).collect()
    }
    fn timed(items: &[LayoutItem<u32>], day: u32) -> Vec<TimedBox<u32>> {
        let w = layout(items, &week());
        w.days[(day - 7) as usize].timed.clone()
    }
    fn by_key(v: &[TimedBox<u32>], k: u32) -> &TimedBox<u32> {
        v.iter().find(|b| b.key == k).expect("box")
    }

    #[test]
    fn disjoint_events_use_one_column() {
        let t = timed(
            &[
                item(1, at(8, 9, 0), at(8, 10, 0)),
                item(2, at(8, 10, 0), at(8, 11, 0)),
            ],
            8,
        );
        assert!(t.iter().all(|b| b.col == 0 && b.cols == 1));
        assert_eq!((t[0].top_min, t[0].bottom_min), (540, 600));
    }

    #[test]
    fn two_overlapping_events_two_columns() {
        let t = timed(
            &[
                item(1, at(8, 9, 0), at(8, 11, 0)),
                item(2, at(8, 10, 0), at(8, 12, 0)),
            ],
            8,
        );
        assert_eq!((by_key(&t, 1).col, by_key(&t, 1).cols), (0, 2));
        assert_eq!((by_key(&t, 2).col, by_key(&t, 2).cols), (1, 2));
    }

    #[test]
    fn chain_a_b_c_needs_two_columns() {
        // A 9-11, B 10-12, C 11-13: A and C do not overlap and share column 0.
        let t = timed(
            &[
                item(1, at(8, 9, 0), at(8, 11, 0)),
                item(2, at(8, 10, 0), at(8, 12, 0)),
                item(3, at(8, 11, 0), at(8, 13, 0)),
            ],
            8,
        );
        assert!(t.iter().all(|b| b.cols == 2));
        assert_eq!(by_key(&t, 1).col, 0);
        assert_eq!(by_key(&t, 2).col, 1);
        assert_eq!(by_key(&t, 3).col, 0);
    }

    #[test]
    fn clusters_are_independent() {
        let t = timed(
            &[
                item(1, at(8, 9, 0), at(8, 10, 0)),
                item(2, at(8, 9, 30), at(8, 10, 30)),
                item(3, at(8, 14, 0), at(8, 15, 0)),
            ],
            8,
        );
        assert_eq!(by_key(&t, 3).cols, 1);
        assert_eq!(by_key(&t, 1).cols, 2);
    }

    #[test]
    fn short_event_occupies_fifteen_minutes() {
        // 5-minute event at 9:00 and one at 9:10: overlap through the 15-minute floor.
        let t = timed(
            &[
                item(1, at(8, 9, 0), at(8, 9, 5)),
                item(2, at(8, 9, 10), at(8, 10, 0)),
            ],
            8,
        );
        assert_eq!(by_key(&t, 1).cols, 2);
        assert_eq!(by_key(&t, 1).bottom_min, 545, "box keeps its real end");
        // 9:15 does not overlap the 9:00 + 15 min floor.
        let t = timed(
            &[
                item(1, at(8, 9, 0), at(8, 9, 5)),
                item(2, at(8, 9, 15), at(8, 10, 0)),
            ],
            8,
        );
        assert_eq!(by_key(&t, 1).cols, 1);
    }

    #[test]
    fn travel_participates_in_columns() {
        // "Lunch" 12:00-13:00; "Meeting" 12:30-13:30 with 1h travel; without travel
        // a 11:00-12:00 event would not overlap lunch, with travel (from 11:30) it would.
        let mut mtg = item(2, at(8, 12, 30), at(8, 13, 30));
        mtg.travel = Some(TimeDelta::hours(1));
        let t = timed(&[item(1, at(8, 11, 0), at(8, 12, 0)), mtg], 8);
        assert_eq!(by_key(&t, 2).travel_top_min, Some(11 * 60 + 30));
        assert_eq!(by_key(&t, 1).cols, 2);
        assert_eq!(by_key(&t, 2).cols, 2);
        // No travel -> separate.
        let t = timed(
            &[
                item(1, at(8, 11, 0), at(8, 12, 0)),
                item(2, at(8, 12, 30), at(8, 13, 30)),
            ],
            8,
        );
        assert_eq!(by_key(&t, 2).cols, 1);
    }

    #[test]
    fn travel_clipped_at_midnight() {
        let mut e = item(1, at(8, 0, 15), at(8, 1, 0));
        e.travel = Some(TimeDelta::minutes(30));
        let t = timed(&[e], 8);
        assert_eq!(t[0].travel_top_min, Some(0));
        // Exactly at midnight: nothing above to draw.
        let mut e = item(1, at(8, 0, 0), at(8, 1, 0));
        e.travel = Some(TimeDelta::minutes(30));
        assert_eq!(timed(&[e], 8)[0].travel_top_min, None);
    }

    #[test]
    fn crossing_midnight_splits_in_two() {
        let e = item(1, at(8, 23, 0), at(9, 1, 0));
        let w = layout(&[e], &week());
        let a = &w.days[1].timed[0];
        let b = &w.days[2].timed[0];
        assert_eq!(
            (
                a.top_min,
                a.bottom_min,
                a.continues_before,
                a.continues_after
            ),
            (1380, 1440, false, true)
        );
        assert_eq!(
            (
                b.top_min,
                b.bottom_min,
                b.continues_before,
                b.continues_after
            ),
            (0, 60, true, false)
        );
        assert!(w.days[3].timed.is_empty());
    }

    #[test]
    fn ending_at_midnight_does_not_touch_next_day() {
        let w = layout(&[item(1, at(8, 22, 0), at(9, 0, 0))], &week());
        let a = &w.days[1].timed[0];
        assert_eq!((a.bottom_min, a.continues_after), (1440, false));
        assert!(w.days[2].timed.is_empty());
    }

    #[test]
    fn multi_day_timed_event_fills_middle_days() {
        let w = layout(&[item(1, at(8, 22, 0), at(10, 2, 0))], &week());
        let mid = &w.days[2].timed[0];
        assert_eq!((mid.top_min, mid.bottom_min), (0, 1440));
        assert!(mid.continues_before && mid.continues_after);
    }

    #[test]
    fn all_day_spans_clip_and_stack() {
        let items = [
            all_day(1, 7, 10),  // Mon-Wed
            all_day(2, 8, 9),   // Tue
            all_day(3, 11, 16), // Fri..next week: clipped after
            all_day(4, 3, 8),   // starts before the week, only Mon visible
            all_day(5, 20, 21), // outside
        ];
        let w = layout(&items, &week()).all_day;
        let bar = |k: u32| w.bars.iter().find(|b| b.key == k).expect("bar");
        assert_eq!(w.bars.len(), 4);
        assert_eq!((bar(1).first_day, bar(1).span), (0, 3));
        assert!(bar(4).clipped_before);
        assert_eq!((bar(4).first_day, bar(4).span), (0, 1));
        assert!(bar(3).clipped_after);
        assert_eq!(bar(3).span, 3);
        // 1 (Mon-Wed) takes row 0; 4 (Mon) row 1; 2 (Tue) reuses row 1.
        assert_eq!(w.rows, 2);
        assert_ne!(bar(1).row, bar(2).row);
        assert_eq!(bar(2).row, bar(4).row);
    }

    #[test]
    fn single_day_view_has_one_column() {
        let w = layout(
            &[item(1, at(8, 9, 0), at(8, 10, 0)), all_day(2, 8, 9)],
            &[d(8)],
        );
        assert_eq!(w.days.len(), 1);
        assert_eq!(w.days[0].timed.len(), 1);
        assert_eq!(w.all_day.bars.len(), 1);
    }

    fn travel(key: u32, s: NaiveDateTime, e: NaiveDateTime, min: i64) -> LayoutItem<u32> {
        LayoutItem {
            travel: Some(TimeDelta::minutes(min)),
            ..item(key, s, e)
        }
    }

    #[test]
    fn travel_conflicts_pick_the_latest_previous_event() {
        let at = |day, h, m| d(day).and_hms_opt(h, m, 0).unwrap();
        // No overlap: lunch ends 13:00, travel 30 min before 13:30.
        let items = [
            item(1, at(10, 12, 0), at(10, 13, 0)),
            travel(2, at(10, 13, 30), at(10, 14, 0), 30),
        ];
        assert!(travel_conflicts(&items).is_empty());
        // One minute too long.
        let items = [
            item(1, at(10, 12, 0), at(10, 13, 0)),
            travel(2, at(10, 13, 30), at(10, 14, 0), 31),
        ];
        assert_eq!(travel_conflicts(&items), vec![(2, 1)]);
        // Two before: the one ending later; all-day and itself never count.
        let items = [
            item(1, at(10, 11, 0), at(10, 12, 30)),
            item(3, at(10, 12, 0), at(10, 12, 45)),
            all_day(4, 10, 11),
            travel(2, at(10, 13, 0), at(10, 14, 0), 60),
        ];
        assert_eq!(travel_conflicts(&items), vec![(2, 3)]);
        // Travel across midnight reaches the evening before.
        let items = [
            item(1, at(9, 22, 0), at(9, 23, 45)),
            travel(2, at(10, 0, 15), at(10, 1, 0), 60),
        ];
        assert_eq!(travel_conflicts(&items), vec![(2, 1)]);
        // An event that started earlier and is still running counts too;
        // one starting at the same time does not.
        let items = [
            item(1, at(10, 13, 0), at(10, 15, 0)),
            travel(2, at(10, 13, 0), at(10, 14, 0), 15),
        ];
        assert!(travel_conflicts(&items).is_empty());
    }
}
