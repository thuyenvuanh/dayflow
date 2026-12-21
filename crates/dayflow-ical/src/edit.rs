//! ICS-3, REC-2, REC-3: patch an event in place.
//!
//! [`apply_change`] touches only the lines that belong to the changed fields
//! (plus `SEQUENCE`, `DTSTAMP`, `LAST-MODIFIED`); every other line of the
//! `.ics` keeps its exact bytes. The operation is atomic: on error the
//! document is left unchanged.

use chrono::{DateTime, Days, NaiveDate, NaiveDateTime, TimeDelta, Utc};
use chrono_tz::Tz;
use dayflow_core::change::{EventChange, Target, Timing, is_supported_alarm};
use dayflow_core::recur::expand;
use dayflow_core::{Alarm, EventResource, EventTime, Occurrence, TzRef};
use thiserror::Error;
use url::Url;

use crate::document::{Component, Document, LineEnding, Node, Property};
use crate::map::{alarm_of, is_broken_visible_alarm, map_resource, time_of};
use crate::value::{escape_text, parse_duration};
use crate::vtimezone::vtimezone;

/// What the writer needs besides the change itself.
#[derive(Debug, Clone, Copy)]
pub struct WriteCtx {
    /// Written to `DTSTAMP` / `LAST-MODIFIED`.
    pub now: DateTime<Utc>,
    /// Zone of the PC: used for floating and unknown-zone times and for new timed values.
    pub local_tz: Tz,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum EditError {
    #[error("the resource has no matching VEVENT")]
    NoEvent,
    #[error("this occurrence no longer exists in the series")]
    OccurrenceGone,
    #[error("the series was edited as \"this and following\"; edit it on the phone")]
    UnsupportedRange,
    #[error("this is a recurring series; editing all occurrences is not supported")]
    WholeSeries,
    #[error("the event has more than one reminder")]
    MultipleAlarms,
    #[error("the reminder is of a kind Dayflow cannot edit")]
    UnsupportedAlarm,
    #[error("cannot edit: {0}")]
    Invalid(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteOutcome {
    /// The document was patched; send it back with `PUT`.
    Patched,
    /// Nothing is left in the resource; send `DELETE`.
    DeleteResource,
}

/// Apply `change` to the `VEVENT` named by `target`.
///
/// An empty change returns `Ok` without touching a byte (also no `SEQUENCE`
/// bump). On `Err` the document is unchanged.
pub fn apply_change(
    doc: &mut Document,
    target: &Target,
    change: &EventChange,
    ctx: &WriteCtx,
) -> Result<(), EditError> {
    if change.is_empty() {
        return Ok(());
    }
    let mut work = doc.clone();
    apply_inner(&mut work, target, change, ctx)?;
    *doc = work;
    Ok(())
}

/// REC-3: delete one occurrence of a series by adding an `EXDATE` (and
/// dropping its override, if any).
pub fn delete_occurrence(
    doc: &mut Document,
    rid: &EventTime,
    ctx: &WriteCtx,
) -> Result<DeleteOutcome, EditError> {
    let mut work = doc.clone();
    let out = delete_inner(&mut work, rid, ctx)?;
    *doc = work;
    Ok(out)
}

// ---------------------------------------------------------------- locating

fn is_vevent(n: &Node) -> bool {
    matches!(n, Node::Component(c) if c.name == "VEVENT")
}

fn vevent_indices(root: &Component) -> Vec<usize> {
    root.nodes()
        .iter()
        .enumerate()
        .filter(|(_, n)| is_vevent(n))
        .map(|(i, _)| i)
        .collect()
}

fn component_at(root: &Component, i: usize) -> Option<&Component> {
    match root.children.get(i) {
        Some(Node::Component(c)) => Some(c),
        _ => None,
    }
}

fn find_master(root: &Component) -> Option<usize> {
    vevent_indices(root)
        .into_iter()
        .find(|&i| component_at(root, i).is_some_and(|c| c.property("RECURRENCE-ID").is_none()))
}

fn has_range_future(root: &Component) -> bool {
    root.components_named("VEVENT").any(|c| {
        c.property("RECURRENCE-ID").is_some_and(|p| {
            p.param("RANGE")
                .is_some_and(|r| r.eq_ignore_ascii_case("THISANDFUTURE"))
        })
    })
}

fn same_time(a: &EventTime, b: &EventTime, tz: &Tz) -> bool {
    match (a, b) {
        (EventTime::Date(x), EventTime::Date(y)) => x == y,
        (EventTime::Date(_), _) | (_, EventTime::Date(_)) => false,
        _ => a.to_utc(tz).is_some() && a.to_utc(tz) == b.to_utc(tz),
    }
}

fn find_override(root: &Component, rid: &EventTime, tz: &Tz) -> Option<usize> {
    vevent_indices(root).into_iter().find(|&i| {
        component_at(root, i)
            .and_then(|c| c.property("RECURRENCE-ID"))
            .and_then(|p| time_of(p, root))
            .is_some_and(|t| same_time(&t, rid, tz))
    })
}

fn as_resource(doc: &Document) -> Result<EventResource, EditError> {
    let raw = String::from_utf8_lossy(&doc.to_bytes()).into_owned();
    let url = Url::parse("https://dayflow.invalid/").expect("static URL is valid");
    map_resource(doc, &raw, url.clone(), url, None)
        .map_err(|e| EditError::Invalid(e.to_string()))?
        .ok_or(EditError::NoEvent)
}

/// The generated occurrence of the master whose `RECURRENCE-ID` is `rid`.
fn occurrence_at(res: &EventResource, rid: &EventTime, tz: &Tz) -> Option<Occurrence> {
    let day = TimeDelta::days(1);
    let (lo, hi) = match rid {
        EventTime::Date(d) => {
            let mid = d.and_time(chrono::NaiveTime::MIN).and_utc();
            (mid - day * 2, mid + day * 3)
        }
        other => {
            let at = other.to_utc(tz)?;
            (at - day, at + day)
        }
    };
    expand(res, (lo, hi), tz).occurrences.into_iter().find(|o| {
        !o.is_override
            && o.recurrence_id
                .as_ref()
                .is_some_and(|r| same_time(r, rid, tz))
    })
}

// ---------------------------------------------------------------- values

fn time_value(t: &EventTime) -> String {
    match t {
        EventTime::Date(d) => d.format("%Y%m%d").to_string(),
        EventTime::Floating(n) | EventTime::Zoned { local: n, .. } => fmt_local(*n),
        EventTime::Utc(u) => format!("{}Z", fmt_local(u.naive_utc())),
    }
}

pub(crate) fn fmt_local(n: NaiveDateTime) -> String {
    n.format("%Y%m%dT%H%M%S").to_string()
}

pub(crate) fn fmt_utc(t: DateTime<Utc>) -> String {
    format!("{}Z", fmt_local(t.naive_utc()))
}

/// A property of `name` that spells `t` in its own form (`VALUE=DATE`, `TZID=`, `Z`).
pub(crate) fn time_property(name: &str, t: &EventTime) -> Property {
    let p = Property::new(name, &time_value(t));
    match t {
        EventTime::Date(_) => p.with_param("VALUE", "DATE"),
        EventTime::Zoned { tzid, .. } => p.with_param("TZID", tzid),
        EventTime::Floating(_) | EventTime::Utc(_) => p,
    }
}

/// `PT#H#M#S`, or `P#D` for whole days when `days` is set; `-` prefix when negative.
pub(crate) fn fmt_duration(d: TimeDelta, days: bool) -> String {
    let secs = d.num_seconds();
    if secs == 0 {
        return "PT0S".into();
    }
    let sign = if secs < 0 { "-" } else { "" };
    let secs = secs.abs();
    if days && secs % 86_400 == 0 {
        return format!("{sign}P{}D", secs / 86_400);
    }
    let (h, m, s) = (secs / 3600, secs % 3600 / 60, secs % 60);
    let mut out = format!("{sign}PT");
    if h > 0 {
        out.push_str(&format!("{h}H"));
    }
    if m > 0 {
        out.push_str(&format!("{m}M"));
    }
    if s > 0 {
        out.push_str(&format!("{s}S"));
    }
    out
}

/// Wall time of `utc` in the zone that `form` was written in.
pub(crate) fn local_in(form: &EventTime, utc: DateTime<Utc>, local_tz: &Tz) -> NaiveDateTime {
    match form {
        EventTime::Zoned {
            tz: TzRef::Iana(z), ..
        } => utc.with_timezone(z).naive_local(),
        EventTime::Zoned {
            tz: TzRef::Fixed(o),
            ..
        } => utc.with_timezone(o).naive_local(),
        EventTime::Utc(_) => utc.naive_utc(),
        EventTime::Zoned { .. } | EventTime::Floating(_) | EventTime::Date(_) => {
            utc.with_timezone(local_tz).naive_local()
        }
    }
}

/// Spell `utc` in the form of `form` (keeps `TZID` / floating / `Z`).
pub(crate) fn timed_value(form: &EventTime, utc: DateTime<Utc>, local_tz: &Tz) -> String {
    match form {
        EventTime::Utc(_) => fmt_utc(utc),
        other => fmt_local(local_in(other, utc, local_tz)),
    }
}

/// Set a property to `value` unless it already has it (keeps the original bytes).
pub(crate) fn set_prop(ev: &mut Component, name: &str, value: &str) {
    match ev.property_mut(name) {
        Some(p) if p.value() == value => {}
        Some(p) => p.set_value(value.to_owned()),
        None => ev.insert_property(Property::new(name, value)),
    }
}

// ---------------------------------------------------------------- patching

fn apply_inner(
    doc: &mut Document,
    target: &Target,
    change: &EventChange,
    ctx: &WriteCtx,
) -> Result<(), EditError> {
    let le = doc.line_ending;
    let idx = match target {
        Target::Master => {
            let i = find_master(&doc.root).ok_or(EditError::NoEvent)?;
            // Moving the master's DTSTART would orphan overrides and EXDATEs.
            let recurring = component_at(&doc.root, i)
                .is_some_and(|c| ["RRULE", "RDATE"].iter().any(|n| c.property(n).is_some()));
            if recurring {
                return Err(EditError::WholeSeries);
            }
            i
        }
        Target::Occurrence(rid) => {
            if has_range_future(&doc.root) {
                return Err(EditError::UnsupportedRange);
            }
            match find_override(&doc.root, rid, &ctx.local_tz) {
                Some(i) => i,
                None => create_override(doc, rid, ctx)?,
            }
        }
    };

    let Some(Node::Component(mut ev)) = doc
        .root
        .children
        .get_mut(idx)
        .map(|n| std::mem::replace(n, Node::Raw(Vec::new())))
    else {
        return Err(EditError::NoEvent);
    };
    let zone = patch_event(&doc.root, &mut ev, change, ctx, le)?;
    doc.root.children[idx] = Node::Component(ev);
    if let Some(tz) = zone {
        ensure_vtimezone(&mut doc.root, tz, ctx, le);
    }
    Ok(())
}

/// REC-2 step 2: copy the master as a new override for `rid`, inserted after
/// the last `VEVENT`. The master itself is not touched.
fn create_override(
    doc: &mut Document,
    rid: &EventTime,
    ctx: &WriteCtx,
) -> Result<usize, EditError> {
    let master_idx = find_master(&doc.root).ok_or(EditError::OccurrenceGone)?;
    let res = as_resource(doc)?;
    let occ = occurrence_at(&res, rid, &ctx.local_tz).ok_or(EditError::OccurrenceGone)?;

    let mut ov = component_at(&doc.root, master_idx)
        .ok_or(EditError::NoEvent)?
        .clone();
    for name in ["RRULE", "RDATE", "EXDATE", "EXRULE"] {
        ov.remove_properties(name);
    }
    ov.insert_property(time_property("RECURRENCE-ID", rid));
    if let Some(p) = ov.property_mut("DTSTART") {
        let v = time_value(&occ.start);
        if p.value() != v {
            p.set_value(v);
        }
    }
    if let Some(p) = ov.property_mut("DTEND") {
        let v = time_value(&occ.end);
        if p.value() != v {
            p.set_value(v);
        }
    }

    let at = vevent_indices(&doc.root)
        .last()
        .map_or(doc.root.children.len(), |i| i + 1);
    doc.root.children.insert(at, Node::Component(ov));
    Ok(at)
}

pub(crate) fn ensure_vtimezone(root: &mut Component, tz: Tz, ctx: &WriteCtx, le: LineEnding) {
    let has = root.components_named("VTIMEZONE").any(|c| {
        c.property("TZID")
            .is_some_and(|p| p.value().trim() == tz.name())
    });
    if has {
        return;
    }
    let at = root
        .children
        .iter()
        .position(is_vevent)
        .unwrap_or(root.children.len());
    root.children
        .insert(at, Node::Component(vtimezone(tz, ctx.now, le)));
}

/// Patch one `VEVENT`. Returns the zone that needs a `VTIMEZONE` in the file, if any.
fn patch_event(
    root: &Component,
    ev: &mut Component,
    change: &EventChange,
    ctx: &WriteCtx,
    le: LineEnding,
) -> Result<Option<Tz>, EditError> {
    if let Some(s) = &change.summary {
        set_prop(ev, "SUMMARY", &escape_text(s));
    }
    if let Some(l) = &change.location {
        patch_text(ev, "LOCATION", l.as_deref());
        // The map pin would point at the old place.
        ev.remove_properties("X-APPLE-STRUCTURED-LOCATION");
    }
    if let Some(d) = &change.description {
        patch_text(ev, "DESCRIPTION", d.as_deref());
    }
    let zone = match &change.timing {
        Some(t) => patch_timing(root, ev, t, ctx)?,
        None => None,
    };
    if let Some(t) = &change.travel {
        patch_travel(ev, *t);
    }
    if let Some(r) = &change.reminder {
        patch_reminder(ev, *r, le)?;
    }

    let seq = ev
        .property("SEQUENCE")
        .and_then(|p| p.value().trim().parse::<i64>().ok())
        .unwrap_or(0)
        + 1;
    set_prop(ev, "SEQUENCE", &seq.to_string());
    set_prop(ev, "DTSTAMP", &fmt_utc(ctx.now));
    set_prop(ev, "LAST-MODIFIED", &fmt_utc(ctx.now));
    Ok(zone)
}

pub(crate) fn patch_text(ev: &mut Component, name: &str, value: Option<&str>) {
    match value {
        Some(v) => set_prop(ev, name, &escape_text(v)),
        None => {
            ev.remove_properties(name);
        }
    }
}

fn patch_timing(
    root: &Component,
    ev: &mut Component,
    timing: &Timing,
    ctx: &WriteCtx,
) -> Result<Option<Tz>, EditError> {
    let tz = &ctx.local_tz;
    let cur_start = ev
        .property("DTSTART")
        .and_then(|p| time_of(p, root))
        .ok_or_else(|| EditError::Invalid("DTSTART is missing or unparseable".into()))?;
    let cur_end = match ev.property("DTEND") {
        Some(p) => Some(
            time_of(p, root).ok_or_else(|| EditError::Invalid("DTEND is unparseable".into()))?,
        ),
        None => None,
    };

    match (timing, cur_start.is_all_day()) {
        (Timing::Timed { start, end }, false) => {
            timed_to_timed(ev, &cur_start, cur_end.as_ref(), *start, *end, tz);
            Ok(None)
        }
        (Timing::AllDay { first, last }, true) => {
            all_day_to_all_day(ev, &cur_start, cur_end.as_ref(), *first, *last);
            Ok(None)
        }
        (Timing::AllDay { first, last }, false) => {
            switch_to_all_day(ev, *first, *last);
            Ok(None)
        }
        (Timing::Timed { start, end }, true) => {
            switch_to_timed(ev, *start, *end, tz);
            Ok(Some(*tz))
        }
    }
}

fn timed_to_timed(
    ev: &mut Component,
    cur_start: &EventTime,
    cur_end: Option<&EventTime>,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    tz: &Tz,
) {
    if cur_start.to_utc(tz) != Some(start)
        && let Some(p) = ev.property_mut("DTSTART")
    {
        p.set_value(timed_value(cur_start, start, tz));
    }
    if let Some(ce) = cur_end {
        if ce.to_utc(tz) != Some(end)
            && let Some(p) = ev.property_mut("DTEND")
        {
            p.set_value(timed_value(ce, end, tz));
        }
    } else if let Some(p) = ev.property_mut("DURATION") {
        let new = end - start;
        if parse_duration(p.value()) != Some(new) {
            p.set_value(fmt_duration(new, false));
        }
    } else if end != start {
        // Implicit end: add a DTEND spelled like DTSTART.
        let mut p = Property::new("DTEND", &timed_value(cur_start, end, tz));
        if let Some(s) = ev.property("DTSTART") {
            p.params = s.params.clone();
        }
        ev.insert_property(p);
    }
}

fn all_day_to_all_day(
    ev: &mut Component,
    cur_start: &EventTime,
    cur_end: Option<&EventTime>,
    first: NaiveDate,
    last: NaiveDate,
) {
    let exclusive_end = last.checked_add_days(Days::new(1)).unwrap_or(last);
    if *cur_start != EventTime::Date(first)
        && let Some(p) = ev.property_mut("DTSTART")
    {
        p.set_value(time_value(&EventTime::Date(first)));
    }
    if let Some(ce) = cur_end {
        if *ce != EventTime::Date(exclusive_end)
            && let Some(p) = ev.property_mut("DTEND")
        {
            p.set_value(time_value(&EventTime::Date(exclusive_end)));
        }
    } else if let Some(p) = ev.property_mut("DURATION") {
        let new = TimeDelta::days((exclusive_end - first).num_days());
        if parse_duration(p.value()) != Some(new) {
            p.set_value(fmt_duration(new, true));
        }
    } else if last > first {
        ev.insert_property(time_property("DTEND", &EventTime::Date(exclusive_end)));
    }
}

fn switch_to_all_day(ev: &mut Component, first: NaiveDate, last: NaiveDate) {
    let exclusive_end = last.checked_add_days(Days::new(1)).unwrap_or(last);
    if let Some(p) = ev.property_mut("DTSTART") {
        p.set_value(time_value(&EventTime::Date(first)));
        p.remove_param("TZID");
        p.set_param("VALUE", "DATE");
    }
    ev.remove_properties("DURATION");
    ev.remove_properties("DTEND");
    ev.insert_property(time_property("DTEND", &EventTime::Date(exclusive_end)));
}

fn switch_to_timed(ev: &mut Component, start: DateTime<Utc>, end: DateTime<Utc>, tz: &Tz) {
    let spell = |name: &str, t: DateTime<Utc>| {
        Property::new(name, &fmt_local(t.with_timezone(tz).naive_local()))
            .with_param("TZID", tz.name())
    };
    if let Some(p) = ev.property_mut("DTSTART") {
        p.set_value(fmt_local(start.with_timezone(tz).naive_local()));
        p.remove_param("VALUE");
        p.set_param("TZID", tz.name());
    }
    ev.remove_properties("DURATION");
    ev.remove_properties("DTEND");
    ev.insert_property(spell("DTEND", end));
}

fn patch_travel(ev: &mut Component, travel: Option<TimeDelta>) {
    match travel {
        Some(d) => {
            let v = fmt_duration(d, false);
            match ev.property_mut("X-APPLE-TRAVEL-DURATION") {
                Some(p) => {
                    if p.value() != v || p.param("VALUE") != Some("DURATION") {
                        p.set_value(v);
                        p.set_param("VALUE", "DURATION");
                    }
                }
                None => ev.insert_property(
                    Property::new("X-APPLE-TRAVEL-DURATION", &v).with_param("VALUE", "DURATION"),
                ),
            }
            set_prop(ev, "X-APPLE-TRAVEL-ADVISORY-BEHAVIOR", "DISABLED");
        }
        None => {
            ev.remove_properties("X-APPLE-TRAVEL-DURATION");
            ev.remove_properties("X-APPLE-TRAVEL-ADVISORY-BEHAVIOR");
        }
    }
}

pub(crate) fn patch_reminder(
    ev: &mut Component,
    reminder: Option<TimeDelta>,
    le: LineEnding,
) -> Result<(), EditError> {
    let visible: Vec<(usize, Alarm)> = ev
        .children
        .iter()
        .enumerate()
        .filter_map(|(i, n)| match n {
            Node::Component(c) if c.name == "VALARM" => {
                alarm_of(c).filter(Alarm::is_user_visible).map(|a| (i, a))
            }
            _ => None,
        })
        .collect();
    let broken = ev
        .components_named("VALARM")
        .filter(|c| is_broken_visible_alarm(c))
        .count();
    if visible.len() + broken > 1 {
        return Err(EditError::MultipleAlarms);
    }
    if broken > 0 {
        return Err(EditError::UnsupportedAlarm);
    }
    let existing = match visible.first() {
        Some((i, a)) if is_supported_alarm(a) => Some(*i),
        Some(_) => return Err(EditError::UnsupportedAlarm),
        None => None,
    };

    match (reminder, existing) {
        (Some(before), Some(i)) => {
            if let Some(Node::Component(c)) = ev.children.get_mut(i)
                && let Some(t) = c.property_mut("TRIGGER")
            {
                t.set_value(fmt_duration(-before, true));
            }
        }
        (Some(before), None) => {
            let mut a = Component::build("VALARM", le);
            a.push_property(Property::new("ACTION", "DISPLAY"));
            a.push_property(Property::new("DESCRIPTION", "Reminder"));
            a.push_property(Property::new("TRIGGER", &fmt_duration(-before, true)));
            a.push_property(Property::new("UID", &new_uid()));
            ev.push_component(a);
        }
        (None, Some(i)) => {
            ev.children.remove(i);
        }
        (None, None) => {}
    }
    Ok(())
}

pub(crate) fn new_uid() -> String {
    uuid::Uuid::new_v4().to_string().to_ascii_uppercase()
}

// ---------------------------------------------------------------- REC-3

fn delete_inner(
    doc: &mut Document,
    rid: &EventTime,
    ctx: &WriteCtx,
) -> Result<DeleteOutcome, EditError> {
    if has_range_future(&doc.root) {
        return Err(EditError::UnsupportedRange);
    }
    let tz = &ctx.local_tz;
    let override_idx = find_override(&doc.root, rid, tz);

    let Some(master_idx) = find_master(&doc.root) else {
        // Overrides only: drop the override; an empty resource gets deleted.
        let i = override_idx.ok_or(EditError::OccurrenceGone)?;
        doc.root.children.remove(i);
        return Ok(if vevent_indices(&doc.root).is_empty() {
            DeleteOutcome::DeleteResource
        } else {
            DeleteOutcome::Patched
        });
    };

    if override_idx.is_none() {
        let res = as_resource(doc)?;
        occurrence_at(&res, rid, tz).ok_or(EditError::OccurrenceGone)?;
    }

    let mut master_idx = master_idx;
    if let Some(i) = override_idx {
        doc.root.children.remove(i);
        if i < master_idx {
            master_idx -= 1;
        }
    }
    let Some(Node::Component(ev)) = doc.root.children.get_mut(master_idx) else {
        return Err(EditError::NoEvent);
    };
    ev.insert_property(time_property("EXDATE", rid));
    let seq = ev
        .property("SEQUENCE")
        .and_then(|p| p.value().trim().parse::<i64>().ok())
        .unwrap_or(0)
        + 1;
    set_prop(ev, "SEQUENCE", &seq.to_string());
    set_prop(ev, "DTSTAMP", &fmt_utc(ctx.now));
    set_prop(ev, "LAST-MODIFIED", &fmt_utc(ctx.now));
    Ok(DeleteOutcome::Patched)
}
