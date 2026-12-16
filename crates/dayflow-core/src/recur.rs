//! REC-1: expand recurring events into occurrences inside a view range.
//!
//! Recurrence is computed on **wall-clock time** (RFC 5545): "09:00 every
//! Monday" stays 09:00 across DST changes. The `rrule` crate only counts
//! calendar slots: it gets `DTSTART` as a naive time labelled UTC, and each
//! resulting wall time is turned into an instant by the event's real zone
//! ([`EventTime::to_utc`], which owns the DST gap/ambiguity rules).

use std::str::FromStr;

use chrono::{DateTime, Days, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta, TimeZone, Utc};
use chrono_tz::Tz;

use crate::model::{EventData, EventResource, EventTime, OccKey, Occurrence, TzRef};

/// Stop expanding after this many occurrences of one event.
pub const MAX_OCCURRENCES: u16 = 5000;

/// Result of [`expand`]. Warnings are returned instead of being pushed into
/// `EventResource::warnings`, because the resource is shared and immutable.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Expansion {
    pub occurrences: Vec<Occurrence>,
    pub warnings: Vec<String>,
}

/// Occurrences of `res` that overlap `range` (`start` inclusive, `end` exclusive),
/// in no particular order.
pub fn expand(
    res: &EventResource,
    range: (DateTime<Utc>, DateTime<Utc>),
    local_tz: &Tz,
) -> Expansion {
    let mut out = Expansion::default();
    if res.overrides.iter().any(|o| o.range_this_and_future) {
        out.warnings.push(format!(
            "{} has a RANGE=THISANDFUTURE override: shown as a single-occurrence change, \
             later occurrences are not adjusted",
            res.uid
        ));
    }
    let Some(master) = &res.master else {
        // Overrides only: show each as a plain event.
        for (i, ov) in res.overrides.iter().enumerate() {
            push_override(res, i, ov, range, local_tz, &mut out);
        }
        return out;
    };

    if !res.is_recurring() {
        if !master.cancelled && overlaps(&master.start, &master.end, range, local_tz) {
            out.occurrences.push(Occurrence {
                href: res.href.clone(),
                recurrence_id: None,
                start: master.start.clone(),
                end: master.end.clone(),
                is_override: false,
                override_index: None,
            });
        }
        return out;
    }

    let duration = Duration::of(master, local_tz);
    let (walls, limited) = wall_starts(master, range, local_tz, &duration, &mut out.warnings);
    if limited {
        out.warnings.push(format!(
            "recurrence of {} stopped after {MAX_OCCURRENCES} occurrences",
            res.uid
        ));
    }

    for wall in walls {
        let start = from_wall(&master.start, wall);
        if is_excluded(&start, &master.exdates, local_tz) {
            continue;
        }
        // An override replaces its slot (also when moved away or cancelled).
        let replaced = res.overrides.iter().any(|o| {
            o.recurrence_id
                .as_ref()
                .is_some_and(|r| same_time(r, &start, local_tz))
        });
        if replaced {
            continue;
        }
        let end = duration.end_of(&start, master, local_tz);
        if overlaps(&start, &end, range, local_tz) {
            out.occurrences.push(Occurrence {
                href: res.href.clone(),
                recurrence_id: Some(start.clone()),
                start,
                end,
                is_override: false,
                override_index: None,
            });
        }
    }

    // Overrides show at their own time, so one whose original slot lies outside
    // the window still appears when it was moved into the range.
    for (i, ov) in res.overrides.iter().enumerate() {
        if ov.recurrence_id.is_some() {
            push_override(res, i, ov, range, local_tz, &mut out);
        }
    }
    out
}

fn push_override(
    res: &EventResource,
    index: usize,
    ov: &EventData,
    range: (DateTime<Utc>, DateTime<Utc>),
    local_tz: &Tz,
    out: &mut Expansion,
) {
    if ov.cancelled {
        return;
    }
    if overlaps(&ov.start, &ov.end, range, local_tz) {
        out.occurrences.push(Occurrence {
            href: res.href.clone(),
            recurrence_id: ov.recurrence_id.clone(),
            start: ov.start.clone(),
            end: ov.end.clone(),
            is_override: ov.recurrence_id.is_some(),
            override_index: Some(index),
        });
    }
}

impl EventResource {
    /// What one occurrence shows, as its own `EventData` (V3 of `event-form`):
    /// the override when there is one, otherwise the master with the start and
    /// end of that slot, `recurrence_id` set and the recurrence rules removed.
    /// A plain event returns its master for `recurrence_id: None`. `None` when
    /// the occurrence is not (or no longer) part of the resource.
    pub fn occurrence_data(&self, key: &OccKey, local_tz: &Tz) -> Option<EventData> {
        let Some(rid) = &key.recurrence_id else {
            return self.master.clone().filter(|_| !self.is_recurring());
        };
        if let Some(ov) = self.overrides.iter().find(|o| {
            o.recurrence_id
                .as_ref()
                .is_some_and(|r| same_time(r, rid, local_tz))
        }) {
            return Some(ov.clone());
        }
        let master = self.master.as_ref().filter(|_| self.is_recurring())?;
        // Expand a small window around the slot: this applies RRULE, RDATE and
        // EXDATE exactly as the grid does.
        let at = match rid {
            EventTime::Date(d) => EventTime::Floating(d.and_time(NaiveTime::MIN)),
            other => other.clone(),
        }
        .to_utc(local_tz)?;
        let range = (at - TimeDelta::days(1), at + TimeDelta::days(1));
        let occ = expand(self, range, local_tz)
            .occurrences
            .into_iter()
            .find(|o| {
                !o.is_override
                    && o.recurrence_id
                        .as_ref()
                        .is_some_and(|r| same_time(r, rid, local_tz))
            })?;
        Some(EventData {
            recurrence_id: Some(rid.clone()),
            start: occ.start,
            end: occ.end,
            rrule: None,
            rdates: Vec::new(),
            exdates: Vec::new(),
            ..master.clone()
        })
    }
}

// ---------------------------------------------------------------- durations

/// Length of the master event, kept in the unit that survives DST.
enum Duration {
    Days(i64),
    Instant(TimeDelta),
}

impl Duration {
    fn of(master: &EventData, local_tz: &Tz) -> Self {
        match (&master.start, &master.end) {
            (EventTime::Date(s), EventTime::Date(e)) => Self::Days((*e - *s).num_days().max(1)),
            (EventTime::Date(_), _) | (_, EventTime::Date(_)) => Self::Days(1),
            (s, e) => match (s.to_utc(local_tz), e.to_utc(local_tz)) {
                (Some(s), Some(e)) => Self::Instant((e - s).max(TimeDelta::zero())),
                _ => Self::Instant(TimeDelta::zero()),
            },
        }
    }

    fn end_of(&self, start: &EventTime, master: &EventData, local_tz: &Tz) -> EventTime {
        match (self, start) {
            (Self::Days(n), EventTime::Date(d)) => {
                EventTime::Date(d.checked_add_days(Days::new(*n as u64)).unwrap_or(*d))
            }
            (Self::Days(_), other) => other.clone(),
            (Self::Instant(delta), start) => match start.to_utc(local_tz) {
                Some(s) => like(&master.end, s + *delta, local_tz),
                None => start.clone(),
            },
        }
    }
}

/// An [`EventTime`] of the same kind (zone) as `template` for instant `at`.
fn like(template: &EventTime, at: DateTime<Utc>, local_tz: &Tz) -> EventTime {
    match template {
        EventTime::Date(_) | EventTime::Utc(_) => EventTime::Utc(at),
        EventTime::Floating(_) => EventTime::Floating(at.with_timezone(local_tz).naive_local()),
        EventTime::Zoned { tzid, tz, .. } => EventTime::Zoned {
            local: match tz {
                TzRef::Iana(z) => at.with_timezone(z).naive_local(),
                TzRef::Fixed(o) => at.with_timezone(o).naive_local(),
                TzRef::Unknown => at.with_timezone(local_tz).naive_local(),
            },
            tzid: tzid.clone(),
            tz: *tz,
        },
    }
}

// ------------------------------------------------------------ wall-clock slots

fn wall_of(t: &EventTime) -> NaiveDateTime {
    match t {
        EventTime::Date(d) => d.and_time(NaiveTime::MIN),
        EventTime::Floating(l) => *l,
        EventTime::Utc(u) => u.naive_utc(),
        EventTime::Zoned { local, .. } => *local,
    }
}

/// `template` moved to another wall-clock time (same zone).
fn from_wall(template: &EventTime, wall: NaiveDateTime) -> EventTime {
    match template {
        EventTime::Date(_) => EventTime::Date(wall.date()),
        EventTime::Floating(_) => EventTime::Floating(wall),
        EventTime::Utc(_) => EventTime::Utc(wall.and_utc()),
        EventTime::Zoned { tzid, tz, .. } => EventTime::Zoned {
            local: wall,
            tzid: tzid.clone(),
            tz: *tz,
        },
    }
}

fn fmt_wall(dt: NaiveDateTime) -> String {
    dt.format("%Y%m%dT%H%M%S").to_string()
}

/// Wall-clock starts of every slot of the master that may touch `range`.
/// Returns `(slots, limited)`.
fn wall_starts(
    master: &EventData,
    range: (DateTime<Utc>, DateTime<Utc>),
    local_tz: &Tz,
    duration: &Duration,
    warnings: &mut Vec<String>,
) -> (Vec<NaiveDateTime>, bool) {
    let dtstart = wall_of(&master.start);
    let mut slots: Vec<NaiveDateTime> = vec![dtstart];
    let mut limited = false;

    // Slots can only matter if they start before the range end (+ zone slack)
    // and, taking the length into account, end after the range start.
    let upper = range.1.naive_utc() + TimeDelta::days(2);
    let lower = range.0.naive_utc()
        - TimeDelta::days(2)
        - match duration {
            Duration::Days(n) => TimeDelta::days(*n),
            Duration::Instant(d) => *d,
        };

    if let Some(rule) = &master.rrule {
        match rule_set(rule, &master.start, dtstart, local_tz, lower, upper) {
            Ok((dates, lim)) => {
                limited = lim;
                slots.extend(dates);
            }
            Err(e) => warnings.push(format!("unusable RRULE ({e}); showing DTSTART only")),
        }
    }
    for r in &master.rdates {
        slots.push(rdate_wall(r, &master.start, local_tz));
    }

    slots.retain(|s| *s >= lower && *s <= upper);
    slots.sort();
    slots.dedup();
    (slots, limited)
}

fn rule_set(
    rule: &str,
    dtstart_kind: &EventTime,
    dtstart: NaiveDateTime,
    local_tz: &Tz,
    lower: NaiveDateTime,
    upper: NaiveDateTime,
) -> Result<(Vec<NaiveDateTime>, bool), String> {
    let rule = normalise_until(rule, dtstart_kind, local_tz);
    let first = fast_forward(&rule, dtstart, lower);
    let text = format!("DTSTART:{}Z\nRRULE:{rule}", fmt_wall(first));
    let set = rrule::RRuleSet::from_str(&text).map_err(|e| e.to_string())?;
    let before = rrule::Tz::UTC.from_utc_datetime(&upper);
    // The limit must count only slots inside the window: a long series starting
    // years ago would otherwise spend it all on the past and show nothing.
    let after = rrule::Tz::UTC.from_utc_datetime(&lower);
    let result = set.after(after).before(before).all(MAX_OCCURRENCES);
    Ok((
        result.dates.into_iter().map(|d| d.naive_utc()).collect(),
        result.limited,
    ))
}

/// OPS-6 / PERF-1: `rrule` walks every slot from `DTSTART`, so a daily series
/// from years ago costs thousands of steps per view. For `DAILY`/`WEEKLY`
/// rules without `COUNT` or `BYSETPOS` the slots repeat with a fixed period
/// (`INTERVAL` days or weeks), so starting the walk a whole number of periods
/// later yields exactly the same slots after that point. The new start stays
/// at least one period before `lower`, and is itself dropped by the caller's
/// `after(lower)` filter, so a start that does not match `BYDAY` cannot leak in.
/// The real `DTSTART` is still added as a slot by [`wall_starts`].
fn fast_forward(rule: &str, dtstart: NaiveDateTime, lower: NaiveDateTime) -> NaiveDateTime {
    let mut freq_days = None;
    let mut interval: i64 = 1;
    let mut until = None;
    for part in rule.split(';') {
        let Some((k, v)) = part.split_once('=') else {
            continue;
        };
        let (k, v) = (k.trim().to_ascii_uppercase(), v.trim().to_ascii_uppercase());
        match k.as_str() {
            "FREQ" => {
                freq_days = match v.as_str() {
                    "DAILY" => Some(1),
                    "WEEKLY" => Some(7),
                    _ => return dtstart,
                }
            }
            "INTERVAL" => match v.parse::<i64>() {
                Ok(n) if n >= 1 => interval = n,
                _ => return dtstart,
            },
            // COUNT needs the slots before the window; BYSETPOS and the
            // sub-daily expansions are left to `rrule` as they are.
            "COUNT" | "BYSETPOS" | "BYYEARDAY" | "BYWEEKNO" => return dtstart,
            // Already wall-clock here (`normalise_until`); `rrule` rejects a
            // start after `UNTIL`, so the walk never moves past it.
            "UNTIL" => {
                until = v
                    .get(..15)
                    .and_then(|t| NaiveDateTime::parse_from_str(t, "%Y%m%dT%H%M%S").ok());
                if until.is_none() {
                    return dtstart;
                }
            }
            _ => {}
        }
    }
    let Some(freq_days) = freq_days else {
        return dtstart;
    };
    let period = freq_days * interval;
    let target = until.map_or(lower, |u| u.min(lower));
    let gap = (target - dtstart).num_days();
    // One period of slack: a weekly period may hold days before its start.
    let periods = gap / period - 1;
    if periods <= 0 {
        return dtstart;
    }
    dtstart + Days::new((periods * period) as u64)
}

/// Wall-clock slot of an `RDATE`, expressed in the zone of `DTSTART` (an RDATE may
/// use another zone, for example UTC against a Berlin `DTSTART`).
fn rdate_wall(rdate: &EventTime, dtstart: &EventTime, local_tz: &Tz) -> NaiveDateTime {
    let same_kind = match (rdate, dtstart) {
        (EventTime::Date(_), EventTime::Date(_))
        | (EventTime::Floating(_), EventTime::Floating(_)) => true,
        (EventTime::Utc(_), EventTime::Utc(_)) => true,
        (EventTime::Zoned { tzid: a, .. }, EventTime::Zoned { tzid: b, .. }) => a == b,
        _ => false,
    };
    if same_kind {
        return wall_of(rdate);
    }
    match rdate.to_utc(local_tz) {
        Some(instant) if !dtstart.is_all_day() => wall_of(&like(dtstart, instant, local_tz)),
        _ => wall_of(rdate),
    }
}

/// Rewrites `UNTIL` as a wall-clock time labelled `Z`, matching the fake-UTC `DTSTART`.
fn normalise_until(rule: &str, dtstart: &EventTime, local_tz: &Tz) -> String {
    rule.split(';')
        .map(|part| match part.split_once('=') {
            Some((k, v)) if k.eq_ignore_ascii_case("UNTIL") => {
                format!("UNTIL={}", until_wall(v, dtstart, local_tz))
            }
            _ => part.to_owned(),
        })
        .collect::<Vec<_>>()
        .join(";")
}

fn until_wall(value: &str, dtstart: &EventTime, local_tz: &Tz) -> String {
    let v = value.trim();
    let fallback = || v.to_owned();
    if v.len() == 8 {
        // Date: inclusive of the whole day.
        return format!("{v}T235959Z");
    }
    let Some(naive) = v
        .get(..15)
        .and_then(|s| NaiveDateTime::parse_from_str(s, "%Y%m%dT%H%M%S").ok())
    else {
        return fallback();
    };
    if !v.ends_with('Z') {
        return format!("{}Z", fmt_wall(naive)); // floating: already wall-clock
    }
    // UTC instant -> wall-clock in the event's zone.
    let instant = naive.and_utc();
    let wall = match dtstart {
        EventTime::Zoned {
            tz: TzRef::Iana(z), ..
        } => instant.with_timezone(z).naive_local(),
        EventTime::Zoned {
            tz: TzRef::Fixed(o),
            ..
        } => instant.with_timezone(o).naive_local(),
        EventTime::Zoned {
            tz: TzRef::Unknown, ..
        }
        | EventTime::Floating(_) => instant.with_timezone(local_tz).naive_local(),
        EventTime::Utc(_) | EventTime::Date(_) => instant.naive_utc(),
    };
    format!("{}Z", fmt_wall(wall))
}

// ------------------------------------------------------------------ matching

fn same_time(a: &EventTime, b: &EventTime, local_tz: &Tz) -> bool {
    match (a, b) {
        (EventTime::Date(x), EventTime::Date(y)) => x == y,
        (EventTime::Date(_), _) | (_, EventTime::Date(_)) => false,
        _ => a.to_utc(local_tz) == b.to_utc(local_tz),
    }
}

fn is_excluded(start: &EventTime, exdates: &[EventTime], local_tz: &Tz) -> bool {
    exdates.iter().any(|e| match (e, start) {
        // A DATE-valued EXDATE on a timed event excludes that day (lenient).
        (
            EventTime::Date(d),
            EventTime::Zoned { .. } | EventTime::Floating(_) | EventTime::Utc(_),
        ) => start
            .to_utc(local_tz)
            .is_some_and(|u| u.with_timezone(local_tz).date_naive() == *d),
        _ => same_time(e, start, local_tz),
    })
}

// ------------------------------------------------------------------- overlap

/// `start..end` (end exclusive) touches `range`. Zero-length events count as 1 minute.
fn overlaps(
    start: &EventTime,
    end: &EventTime,
    range: (DateTime<Utc>, DateTime<Utc>),
    local_tz: &Tz,
) -> bool {
    let Some((s, e)) = bounds(start, end, local_tz) else {
        return false;
    };
    let e = e.max(s + TimeDelta::minutes(1));
    s < range.1 && e > range.0
}

/// Start and end as instants; all-day values are read as midnight in `local_tz`.
pub(crate) fn bounds(
    start: &EventTime,
    end: &EventTime,
    local_tz: &Tz,
) -> Option<(DateTime<Utc>, DateTime<Utc>)> {
    let instant = |t: &EventTime| match t {
        EventTime::Date(d) => midnight(*d, local_tz),
        other => other.to_utc(local_tz),
    };
    Some((instant(start)?, instant(end)?))
}

fn midnight(d: NaiveDate, tz: &Tz) -> Option<DateTime<Utc>> {
    EventTime::Floating(d.and_time(NaiveTime::MIN)).to_utc(tz)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").expect("test date")
    }

    /// Slots of `rule` in `[lower, upper]`, walking from `start` (no fast-forward).
    fn slots_from(
        rule: &str,
        start: NaiveDateTime,
        lower: NaiveDateTime,
        upper: NaiveDateTime,
    ) -> Option<Vec<NaiveDateTime>> {
        let text = format!("DTSTART:{}Z\nRRULE:{rule}", fmt_wall(start));
        let set = rrule::RRuleSet::from_str(&text).ok()?;
        let slots = set
            .after(rrule::Tz::UTC.from_utc_datetime(&lower))
            .before(rrule::Tz::UTC.from_utc_datetime(&upper))
            .all(MAX_OCCURRENCES)
            .dates
            .into_iter()
            .map(|d| d.naive_utc())
            .collect();
        Some(slots)
    }

    #[test]
    fn fast_forward_gives_the_same_slots() {
        let rules = [
            "FREQ=DAILY",
            "FREQ=DAILY;INTERVAL=3",
            "FREQ=DAILY;BYDAY=MO,TU,WE,TH,FR",
            "FREQ=DAILY;BYMONTH=1,7",
            "FREQ=WEEKLY",
            "FREQ=WEEKLY;INTERVAL=2",
            "FREQ=WEEKLY;BYDAY=MO,WE,FR",
            "FREQ=WEEKLY;INTERVAL=2;BYDAY=TU,SU;WKST=SU",
            "FREQ=WEEKLY;INTERVAL=3;BYDAY=SA,SU;WKST=MO",
            "FREQ=WEEKLY;BYDAY=TH;UNTIL=20261210T235959Z",
            "FREQ=WEEKLY;BYDAY=TH;UNTIL=20270110T235959Z",
            "FREQ=DAILY;UNTIL=20170101T000000Z",
            "FREQ=DAILY;UNTIL=20270401T235959Z",
            "freq=weekly;interval=2;byday=mo",
        ];
        let starts = [
            wall("2016-01-01 09:00"),
            wall("2018-02-28 23:30"),
            wall("2019-06-16 00:00"),
            wall("2026-12-09 08:00"),
        ];
        let windows = [
            (wall("2026-12-12 00:00"), wall("2026-12-23 00:00")),
            (wall("2027-03-27 00:00"), wall("2027-04-07 00:00")),
        ];
        for rule in rules {
            for start in starts {
                for (lower, upper) in windows {
                    // A series that ends before it starts is unusable either way.
                    let Some(slow) = slots_from(rule, start, lower, upper) else {
                        continue;
                    };
                    let fast = slots_from(rule, fast_forward(rule, start, lower), lower, upper);
                    assert_eq!(fast, Some(slow), "{rule} from {start} in {lower}..{upper}");
                }
            }
        }
    }

    #[test]
    fn fast_forward_moves_far_but_stays_before_the_window() {
        let start = wall("2016-01-04 09:00");
        let lower = wall("2026-12-12 00:00");
        let daily = fast_forward("FREQ=DAILY", start, lower);
        assert!(daily < lower && lower - daily <= TimeDelta::days(2));
        let weekly = fast_forward("FREQ=WEEKLY;INTERVAL=2", start, lower);
        assert!(weekly < lower && lower - weekly <= TimeDelta::days(28));
        assert_eq!((weekly - start).num_days() % 14, 0);
        assert_eq!(weekly.time(), start.time());
    }

    #[test]
    fn rules_that_need_the_past_are_not_moved() {
        let start = wall("2016-01-04 09:00");
        let lower = wall("2026-12-12 00:00");
        for rule in [
            "FREQ=DAILY;COUNT=5000",
            "FREQ=MONTHLY",
            "FREQ=YEARLY",
            "FREQ=WEEKLY;BYSETPOS=1;BYDAY=MO,TU",
            "FREQ=DAILY;INTERVAL=0",
            "INTERVAL=2",
        ] {
            assert_eq!(fast_forward(rule, start, lower), start, "{rule}");
        }
        // Window before or near DTSTART: nothing to skip.
        assert_eq!(fast_forward("FREQ=DAILY", start, start), start);
    }
}
