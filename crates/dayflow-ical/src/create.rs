//! ICS-5: build a new event resource, or duplicate an existing one.

use chrono::{DateTime, Days, TimeDelta, Utc};
use dayflow_core::EventTime;
use dayflow_core::change::{EventChange, Target, Timing};

use crate::document::{Component, Document, LineEnding, Node, Property};
use crate::edit::{EditError, WriteCtx, apply_change, fmt_duration, new_uid, time_property};
use crate::map::time_of;
use crate::value::escape_text;
use crate::vtimezone::vtimezone;

/// Fields of a brand-new event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewEvent {
    pub summary: String,
    pub location: Option<String>,
    pub description: Option<String>,
    pub timing: Timing,
    pub travel: Option<TimeDelta>,
    /// Time before the start.
    pub reminder: Option<TimeDelta>,
}

/// A resource ready to `PUT` with `If-None-Match: *`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewResource {
    pub uid: String,
    /// `<UID>.ics`.
    pub file_name: String,
    pub body: String,
}

fn prodid() -> String {
    format!("-//Dayflow//Dayflow {}//EN", env!("CARGO_PKG_VERSION"))
}

pub(crate) fn stamp(t: DateTime<Utc>) -> String {
    t.format("%Y%m%dT%H%M%SZ").to_string()
}

pub(crate) fn calendar(le: LineEnding) -> Component {
    let mut cal = Component::build("VCALENDAR", le);
    cal.push_property(Property::new("VERSION", "2.0"));
    cal.push_property(Property::new("PRODID", &prodid()));
    cal.push_property(Property::new("CALSCALE", "GREGORIAN"));
    cal
}

pub(crate) fn document(root: Component, le: LineEnding) -> Document {
    Document {
        prefix: Vec::new(),
        root,
        suffix: Vec::new(),
        line_ending: le,
    }
}

pub(crate) fn finish(doc: &Document, uid: String) -> NewResource {
    NewResource {
        file_name: format!("{uid}.ics"),
        body: String::from_utf8_lossy(&doc.to_bytes()).into_owned(),
        uid,
    }
}

/// A new single event in the PC zone (CRLF, folded at 75 octets).
pub fn new_event(input: &NewEvent, ctx: &WriteCtx) -> NewResource {
    let le = LineEnding::CrLf;
    let tz = &ctx.local_tz;
    let uid = new_uid();
    let mut cal = calendar(le);
    if matches!(input.timing, Timing::Timed { .. }) {
        cal.push_component(vtimezone(*tz, ctx.now, le));
    }

    let mut ev = Component::build("VEVENT", le);
    ev.push_property(Property::new("UID", &uid));
    for name in ["DTSTAMP", "CREATED", "LAST-MODIFIED"] {
        ev.push_property(Property::new(name, &stamp(ctx.now)));
    }
    ev.push_property(Property::new("SEQUENCE", "0"));
    match input.timing {
        Timing::Timed { start, end } => {
            for (name, t) in [("DTSTART", start), ("DTEND", end)] {
                let local = t.with_timezone(tz).naive_local();
                let zoned = EventTime::Zoned {
                    local,
                    tzid: tz.name().to_owned(),
                    tz: dayflow_core::TzRef::Iana(*tz),
                };
                ev.push_property(time_property(name, &zoned));
            }
        }
        Timing::AllDay { first, last } => {
            let end = last.checked_add_days(Days::new(1)).unwrap_or(last);
            ev.push_property(time_property("DTSTART", &EventTime::Date(first)));
            ev.push_property(time_property("DTEND", &EventTime::Date(end)));
        }
    }
    for (name, v) in [
        ("SUMMARY", Some(input.summary.as_str())),
        ("LOCATION", input.location.as_deref()),
        ("DESCRIPTION", input.description.as_deref()),
    ] {
        if let Some(v) = v.map(str::trim).filter(|v| !v.is_empty()) {
            ev.push_property(Property::new(name, &escape_text(v)));
        }
    }
    if let Some(d) = input.travel {
        ev.push_property(
            Property::new("X-APPLE-TRAVEL-DURATION", &fmt_duration(d, false))
                .with_param("VALUE", "DURATION"),
        );
        ev.push_property(Property::new(
            "X-APPLE-TRAVEL-ADVISORY-BEHAVIOR",
            "DISABLED",
        ));
    }
    if let Some(before) = input.reminder {
        let mut a = Component::build("VALARM", le);
        a.push_property(Property::new("ACTION", "DISPLAY"));
        a.push_property(Property::new("DESCRIPTION", "Reminder"));
        a.push_property(Property::new("TRIGGER", &fmt_duration(-before, true)));
        a.push_property(Property::new("UID", &new_uid()));
        ev.push_component(a);
    }
    cal.push_component(ev);
    finish(&document(cal, le), uid)
}

/// Copy one `VEVENT` of `source` into a new plain (non-recurring) resource at `timing`.
///
/// Every other line keeps its bytes (title, location, `X-APPLE-STRUCTURED-LOCATION`,
/// travel, notes, alarms). Dropped: `RRULE`/`RDATE`/`EXDATE`/`RECURRENCE-ID`
/// and `ORGANIZER`/`ATTENDEE` (the copy must not look like a meeting invite).
pub fn duplicate(
    source: &Document,
    from: &Target,
    timing: Timing,
    ctx: &WriteCtx,
) -> Result<NewResource, EditError> {
    let le = source.line_ending;
    let events: Vec<&Component> = source.root.components_named("VEVENT").collect();
    let is_override = |c: &&Component| c.property("RECURRENCE-ID").is_some();
    let picked = match from {
        Target::Occurrence(rid) => events
            .iter()
            .filter(|c| is_override(c))
            .find(|c| {
                c.property("RECURRENCE-ID")
                    .and_then(|p| time_of(p, &source.root))
                    .is_some_and(|t| same_instant(&t, rid, &ctx.local_tz))
            })
            .or_else(|| events.iter().find(|c| !is_override(c))),
        Target::Master => events.iter().find(|c| !is_override(c)),
    }
    .ok_or(EditError::NoEvent)?;

    let mut ev = (*picked).clone();
    for name in [
        "RRULE",
        "RDATE",
        "EXDATE",
        "EXRULE",
        "RECURRENCE-ID",
        "ORGANIZER",
        "ATTENDEE",
    ] {
        ev.remove_properties(name);
    }
    let uid = new_uid();
    set(&mut ev, "UID", &uid);
    set(&mut ev, "CREATED", &stamp(ctx.now));
    for c in ev.components_named_mut("VALARM") {
        for name in ["UID", "X-WR-ALARMUID"] {
            if let Some(p) = c.property_mut(name) {
                p.set_value(new_uid());
            }
        }
    }

    // VTIMEZONEs the copy refers to.
    let tzids: Vec<String> = ev
        .properties("DTSTART")
        .chain(ev.properties("DTEND"))
        .filter_map(|p| p.param("TZID").map(str::to_owned))
        .collect();
    let mut cal = calendar(le);
    for vtz in source.root.components_named("VTIMEZONE") {
        let id = vtz.property("TZID").map(|p| p.value().trim().to_owned());
        if id.is_some_and(|id| tzids.contains(&id)) {
            cal.push_component(vtz.clone());
        }
    }
    cal.push_component(ev);
    let mut doc = document(cal, le);

    let change = EventChange {
        timing: Some(timing),
        ..Default::default()
    };
    apply_change(&mut doc, &Target::Master, &change, ctx)?;
    // `apply_change` bumps SEQUENCE; a copy starts over.
    if let Some(Node::Component(ev)) = doc
        .root
        .children
        .iter_mut()
        .find(|n| matches!(n, Node::Component(c) if c.name == "VEVENT"))
    {
        set(ev, "SEQUENCE", "0");
    }
    Ok(finish(&doc, uid))
}

fn set(ev: &mut Component, name: &str, value: &str) {
    match ev.property_mut(name) {
        Some(p) => p.set_value(value.to_owned()),
        None => ev.insert_property(Property::new(name, value)),
    }
}

fn same_instant(a: &EventTime, b: &EventTime, tz: &chrono_tz::Tz) -> bool {
    match (a, b) {
        (EventTime::Date(x), EventTime::Date(y)) => x == y,
        (EventTime::Date(_), _) | (_, EventTime::Date(_)) => false,
        _ => a.to_utc(tz).is_some() && a.to_utc(tz) == b.to_utc(tz),
    }
}
