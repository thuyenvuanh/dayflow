//! TODO-2: map, patch and create `VTODO` resources.
//!
//! Same rules as events: only the lines of the changed fields (plus
//! `SEQUENCE`, `DTSTAMP`, `LAST-MODIFIED`) are rewritten; every other line,
//! including `X-APPLE-*`, keeps its bytes.

use chrono::{DateTime, Utc};
use dayflow_core::{
    Alarm, EventTime, NewTodo, TodoChange, TodoData, TodoDue, TodoResource, TodoStatus, TzRef,
};
use url::Url;

use crate::create::{NewResource, calendar, document, finish, stamp};
use crate::document::{Component, Document, LineEnding, Node, Property};
use crate::edit::{
    EditError, WriteCtx, fmt_duration, fmt_utc, local_in, new_uid, patch_reminder, patch_text,
    set_prop, time_property,
};
use crate::map::{IcalError, alarm_of, is_broken_visible_alarm, time_of};
use crate::value::{escape_text, unescape_text};
use crate::vtimezone::vtimezone;

fn is_vtodo(n: &Node) -> bool {
    matches!(n, Node::Component(c) if c.name == "VTODO")
}

/// The `VTODO` to show or patch: the one without `RECURRENCE-ID`, else the first.
fn main_index(root: &Component) -> Option<usize> {
    let all: Vec<usize> = root
        .children
        .iter()
        .enumerate()
        .filter(|(_, n)| is_vtodo(n))
        .map(|(i, _)| i)
        .collect();
    let is_master = |i: &usize| matches!(root.children.get(*i), Some(Node::Component(c)) if c.property("RECURRENCE-ID").is_none());
    all.iter().copied().find(is_master).or(all.first().copied())
}

fn component_at(root: &Component, i: usize) -> Option<&Component> {
    match root.children.get(i) {
        Some(Node::Component(c)) => Some(c),
        _ => None,
    }
}

/// Parse and map. `Ok(None)`: no `VTODO` in the resource (an event).
pub fn parse_todo_resource(
    raw: &str,
    calendar: Url,
    href: Url,
    etag: Option<String>,
) -> Result<Option<TodoResource>, IcalError> {
    let doc = Document::parse(raw.as_bytes())?;
    Ok(map_todo(&doc, raw, calendar, href, etag)?)
}

fn map_todo(
    doc: &Document,
    raw: &str,
    calendar: Url,
    href: Url,
    etag: Option<String>,
) -> Result<Option<TodoResource>, crate::map::MapError> {
    let root = &doc.root;
    let Some(i) = main_index(root) else {
        return Ok(None);
    };
    let Some(t) = component_at(root, i) else {
        return Ok(None);
    };
    let uid = t
        .property("UID")
        .map(|p| p.value().trim().to_owned())
        .filter(|u| !u.is_empty())
        .ok_or(crate::map::MapError::MissingUid)?;
    let mut warnings = Vec::new();
    let mut time = |name: &str| -> Option<EventTime> {
        let p = t.property(name)?;
        let v = time_of(p, root);
        if v.is_none() {
            warnings.push(format!("unparseable {name}: {:?}", p.value()));
        }
        v
    };
    let due = time("DUE");
    let start = time("DTSTART");
    let completed = time("COMPLETED").and_then(|c| c.to_utc(&chrono_tz::UTC));

    let status = match t
        .property("STATUS")
        .map(|p| p.value().trim().to_ascii_uppercase())
        .as_deref()
    {
        Some("COMPLETED") => TodoStatus::Completed,
        Some("IN-PROCESS") => TodoStatus::InProcess,
        Some("CANCELLED") => TodoStatus::Cancelled,
        // A COMPLETED stamp without STATUS still means done.
        _ if completed.is_some() => TodoStatus::Completed,
        _ => TodoStatus::NeedsAction,
    };
    let mut alarms: Vec<Alarm> = Vec::new();
    let mut broken_alarms = 0;
    for a in t.components_named("VALARM") {
        match alarm_of(a) {
            Some(alarm) => alarms.push(alarm),
            None if is_broken_visible_alarm(a) => broken_alarms += 1,
            None => {}
        }
    }
    let text = |name: &str| t.property(name).map(|p| unescape_text(p.value()));
    Ok(Some(TodoResource {
        calendar,
        href,
        etag,
        uid,
        data: TodoData {
            summary: text("SUMMARY").unwrap_or_default(),
            description: text("DESCRIPTION"),
            due,
            start,
            status,
            completed,
            percent: t
                .property("PERCENT-COMPLETE")
                .and_then(|p| p.value().trim().parse().ok()),
            alarms,
            broken_alarms,
            rrule: t.property("RRULE").map(|p| p.value().to_owned()),
            sequence: t
                .property("SEQUENCE")
                .and_then(|p| p.value().trim().parse().ok())
                .unwrap_or(0),
        },
        raw: raw.to_owned(),
        warnings,
    }))
}

// ------------------------------------------------------------------ patch

/// Apply `change` to the task in `doc`. Atomic: on error the document is unchanged.
pub fn apply_todo_change(
    doc: &mut Document,
    change: &TodoChange,
    ctx: &WriteCtx,
) -> Result<(), EditError> {
    if change.is_empty() {
        return Ok(());
    }
    let mut work = doc.clone();
    patch(&mut work, change, ctx)?;
    *doc = work;
    Ok(())
}

fn patch(doc: &mut Document, change: &TodoChange, ctx: &WriteCtx) -> Result<(), EditError> {
    let le = doc.line_ending();
    let i = main_index(&doc.root).ok_or(EditError::NoEvent)?;
    let mut t = match doc.root.children.get(i) {
        Some(Node::Component(c)) => c.clone(),
        _ => return Err(EditError::NoEvent),
    };
    if t.property("RRULE").is_some() || t.property("RECURRENCE-ID").is_some() {
        return Err(EditError::WholeSeries);
    }
    let mut zone = None;
    if let Some(s) = &change.summary {
        set_prop(&mut t, "SUMMARY", &escape_text(s));
    }
    if let Some(d) = &change.description {
        patch_text(&mut t, "DESCRIPTION", d.as_deref());
    }
    if let Some(due) = &change.due {
        zone = set_due(&doc.root, &mut t, due, ctx)?;
    }
    if let Some(r) = &change.reminder {
        patch_reminder(&mut t, *r, le)?;
    }
    if let Some(done) = change.done {
        set_done(&mut t, done, ctx);
    }
    let seq = t
        .property("SEQUENCE")
        .and_then(|p| p.value().trim().parse::<i64>().ok())
        .unwrap_or(0)
        + 1;
    set_prop(&mut t, "SEQUENCE", &seq.to_string());
    set_prop(&mut t, "DTSTAMP", &fmt_utc(ctx.now));
    set_prop(&mut t, "LAST-MODIFIED", &fmt_utc(ctx.now));

    doc.root.children[i] = Node::Component(t);
    if let Some(tz) = zone {
        ensure_vtimezone_todo(&mut doc.root, tz, ctx, le);
    }
    Ok(())
}

fn ensure_vtimezone_todo(root: &mut Component, tz: chrono_tz::Tz, ctx: &WriteCtx, le: LineEnding) {
    // `ensure_vtimezone` inserts before the first VEVENT; a task file has none,
    // so put it before the first VTODO instead.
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
        .position(is_vtodo)
        .unwrap_or(root.children.len());
    root.children
        .insert(at, Node::Component(vtimezone(tz, ctx.now, le)));
}

fn set_done(t: &mut Component, done: bool, ctx: &WriteCtx) {
    if done {
        set_prop(t, "STATUS", "COMPLETED");
        set_prop(t, "COMPLETED", &fmt_utc(ctx.now));
        set_prop(t, "PERCENT-COMPLETE", "100");
    } else {
        set_prop(t, "STATUS", "NEEDS-ACTION");
        t.remove_properties("COMPLETED");
        t.remove_properties("PERCENT-COMPLETE");
    }
}

/// Move `DUE` (and `DTSTART` when it equalled the old `DUE`, as the iPhone
/// writes them). Returns the zone that needs a `VTIMEZONE`.
fn set_due(
    root: &Component,
    t: &mut Component,
    due: &TodoDue,
    ctx: &WriteCtx,
) -> Result<Option<chrono_tz::Tz>, EditError> {
    let old_due = t.property("DUE").and_then(|p| time_of(p, root));
    let old_start = t.property("DTSTART").and_then(|p| time_of(p, root));
    let tz = &ctx.local_tz;
    let same_as_due = match (&old_due, &old_start) {
        (Some(a), Some(b)) => same_instant(a, b, tz),
        _ => false,
    };
    // The form the new value is written in: keep the old spelling for a timed
    // value (TZID / floating / Z), else the PC zone.
    let form = old_due.clone().or(old_start.clone());
    let (new_time, zone): (EventTime, Option<chrono_tz::Tz>) = match due {
        TodoDue::Date(d) => (EventTime::Date(*d), None),
        TodoDue::At(utc) => match &form {
            Some(f @ (EventTime::Zoned { .. } | EventTime::Floating(_) | EventTime::Utc(_))) => {
                (respell(f, *utc, tz), None)
            }
            _ => (
                EventTime::Zoned {
                    local: utc.with_timezone(tz).naive_local(),
                    tzid: tz.name().to_owned(),
                    tz: TzRef::Iana(*tz),
                },
                Some(*tz),
            ),
        },
    };
    t.remove_properties("DUE");
    t.insert_property(time_property("DUE", &new_time));
    if same_as_due || (old_due.is_none() && old_start.is_some()) {
        t.remove_properties("DTSTART");
        t.insert_property(time_property("DTSTART", &new_time));
    }
    Ok(zone)
}

fn same_instant(a: &EventTime, b: &EventTime, tz: &chrono_tz::Tz) -> bool {
    match (a, b) {
        (EventTime::Date(x), EventTime::Date(y)) => x == y,
        (EventTime::Date(_), _) | (_, EventTime::Date(_)) => false,
        _ => a.to_utc(tz).is_some() && a.to_utc(tz) == b.to_utc(tz),
    }
}

/// `utc` spelled the way `form` is.
fn respell(form: &EventTime, utc: DateTime<Utc>, tz: &chrono_tz::Tz) -> EventTime {
    match form {
        EventTime::Zoned { tzid, tz: z, .. } => EventTime::Zoned {
            local: local_in(form, utc, tz),
            tzid: tzid.clone(),
            tz: *z,
        },
        EventTime::Utc(_) => EventTime::Utc(utc),
        _ => EventTime::Floating(local_in(form, utc, tz)),
    }
}

// ----------------------------------------------------------------- create

/// A new task in the PC zone (CRLF), written like the iPhone does:
/// `DTSTART` = `DUE`, `STATUS:NEEDS-ACTION`.
pub fn new_todo(input: &NewTodo, ctx: &WriteCtx) -> NewResource {
    let le = LineEnding::CrLf;
    let tz = &ctx.local_tz;
    let uid = new_uid();
    let mut cal = calendar(le);
    if matches!(input.due, TodoDue::At(_)) {
        cal.push_component(vtimezone(*tz, ctx.now, le));
    }
    let mut t = Component::build("VTODO", le);
    t.push_property(Property::new("UID", &uid));
    for name in ["DTSTAMP", "CREATED", "LAST-MODIFIED"] {
        t.push_property(Property::new(name, &stamp(ctx.now)));
    }
    t.push_property(Property::new("SEQUENCE", "0"));
    let due = match input.due {
        TodoDue::Date(d) => EventTime::Date(d),
        TodoDue::At(utc) => EventTime::Zoned {
            local: utc.with_timezone(tz).naive_local(),
            tzid: tz.name().to_owned(),
            tz: TzRef::Iana(*tz),
        },
    };
    t.push_property(time_property("DTSTART", &due));
    t.push_property(time_property("DUE", &due));
    t.push_property(Property::new("STATUS", "NEEDS-ACTION"));
    t.push_property(Property::new("SUMMARY", &escape_text(input.summary.trim())));
    if let Some(d) = input
        .description
        .as_deref()
        .map(str::trim)
        .filter(|d| !d.is_empty())
    {
        t.push_property(Property::new("DESCRIPTION", &escape_text(d)));
    }
    if let (Some(before), TodoDue::At(_)) = (input.reminder, input.due) {
        let mut a = Component::build("VALARM", le);
        a.push_property(Property::new("ACTION", "DISPLAY"));
        a.push_property(Property::new("DESCRIPTION", "Reminder"));
        a.push_property(Property::new("TRIGGER", &fmt_duration(-before, true)));
        a.push_property(Property::new("UID", &new_uid()));
        t.push_component(a);
    }
    cal.push_component(t);
    finish(&document(cal, le), uid)
}
