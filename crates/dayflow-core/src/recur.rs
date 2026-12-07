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
    let text = format!("DTSTART:{}Z\nRRULE:{rule}", fmt_wall(dtstart));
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
