//! [`Document`] -> `dayflow-core` domain model (ICS-2).

use chrono::{Duration, NaiveDate, NaiveDateTime, TimeDelta, Utc};
use dayflow_core::{
    Alarm, AlarmAction, AlarmTrigger, EndSource, EventData, EventResource, EventTime, TzRef,
};
use thiserror::Error;
use url::Url;

use crate::document::{Component, Document, Property};
use crate::parse::ParseError;
use crate::tz::resolve_tzid;
use crate::value::{parse_date, parse_datetime, parse_duration, unescape_text};

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MapError {
    #[error("resource contains VEVENTs with different UIDs")]
    MultipleUids,
    #[error("VEVENT has no UID")]
    MissingUid,
    #[error("more than one VEVENT without RECURRENCE-ID")]
    DuplicateMaster,
    #[error("VEVENT has no DTSTART")]
    MissingDtStart,
    #[error("unparseable DTSTART: {0}")]
    InvalidDtStart(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum IcalError {
    #[error(transparent)]
    Parse(#[from] ParseError),
    #[error(transparent)]
    Map(#[from] MapError),
}

/// Parse and map in one go. `Ok(None)`: no `VEVENT` (for example a `VTODO` only).
pub fn parse_resource(
    raw: &str,
    calendar: Url,
    href: Url,
    etag: Option<String>,
) -> Result<Option<EventResource>, IcalError> {
    let doc = Document::parse(raw.as_bytes())?;
    Ok(map_resource(&doc, raw, calendar, href, etag)?)
}

pub fn map_resource(
    doc: &Document,
    raw: &str,
    calendar: Url,
    href: Url,
    etag: Option<String>,
) -> Result<Option<EventResource>, MapError> {
    let events: Vec<&Component> = doc.root.components_named("VEVENT").collect();
    if events.is_empty() {
        return Ok(None);
    }

    let mut uid: Option<String> = None;
    for ev in &events {
        let this = ev
            .property("UID")
            .map(|p| p.value().trim().to_owned())
            .filter(|u| !u.is_empty())
            .ok_or(MapError::MissingUid)?;
        match &uid {
            Some(u) if *u != this => return Err(MapError::MultipleUids),
            _ => uid = Some(this),
        }
    }
    let uid = uid.ok_or(MapError::MissingUid)?;

    let mut ctx = Ctx {
        calendar: &doc.root,
        warnings: Vec::new(),
        unresolved: Vec::new(),
    };
    let mut master = None;
    let mut overrides = Vec::new();
    for ev in events {
        let data = ctx.map_event(ev)?;
        if data.recurrence_id.is_some() {
            overrides.push(data);
        } else if master.is_some() {
            return Err(MapError::DuplicateMaster);
        } else {
            master = Some(data);
        }
    }

    Ok(Some(EventResource {
        calendar,
        href,
        etag,
        uid,
        master,
        overrides,
        raw: raw.to_owned(),
        warnings: ctx.warnings,
    }))
}

/// Parse one date/date-time property (with its `TZID` resolved against `calendar`).
pub(crate) fn time_of(prop: &Property, calendar: &Component) -> Option<EventTime> {
    let mut ctx = Ctx {
        calendar,
        warnings: Vec::new(),
        unresolved: Vec::new(),
    };
    ctx.time(prop, prop.value())
}

/// Map one `VALARM`; `None` when it is incomplete or unparseable.
pub(crate) fn alarm_of(a: &Component) -> Option<Alarm> {
    let mut ctx = Ctx {
        calendar: a,
        warnings: Vec::new(),
        unresolved: Vec::new(),
    };
    ctx.alarm(a)
}

/// A `VALARM` that may ring (not `ACTION:NONE`) but could not be mapped.
pub(crate) fn is_broken_visible_alarm(a: &Component) -> bool {
    let silent = a
        .property("ACTION")
        .is_some_and(|p| p.value().trim().eq_ignore_ascii_case("NONE"));
    !silent && alarm_of(a).is_none()
}

struct Ctx<'a> {
    calendar: &'a Component,
    warnings: Vec<String>,
    /// TZIDs already warned about.
    unresolved: Vec<String>,
}

impl Ctx<'_> {
    fn warn(&mut self, msg: String) {
        self.warnings.push(msg);
    }

    fn tz(&mut self, tzid: &str) -> TzRef {
        match resolve_tzid(tzid, self.calendar) {
            Some(tz) => tz,
            None => {
                if !self.unresolved.iter().any(|t| t == tzid) {
                    self.unresolved.push(tzid.to_owned());
                    self.warn(format!("unknown TZID {tzid:?}, treated as local time"));
                }
                TzRef::Unknown
            }
        }
    }

    /// Parse one value using the parameters of `prop`.
    fn time(&mut self, prop: &Property, value: &str) -> Option<EventTime> {
        let value = value.trim();
        let is_date = prop
            .param("VALUE")
            .is_some_and(|v| v.eq_ignore_ascii_case("DATE"))
            || (value.len() == 8 && !value.contains('T'));
        if is_date {
            return parse_date(value).map(EventTime::Date);
        }
        let (local, utc) = parse_datetime(value)?;
        if utc {
            return Some(EventTime::Utc(local.and_utc()));
        }
        match prop.param("TZID") {
            Some(tzid) => {
                let tz = self.tz(tzid);
                Some(EventTime::Zoned {
                    local,
                    tzid: tzid.to_owned(),
                    tz,
                })
            }
            None => Some(EventTime::Floating(local)),
        }
    }

    fn time_prop(&mut self, ev: &Component, name: &str) -> Option<EventTime> {
        let prop = ev.property(name)?;
        let t = self.time(prop, prop.value());
        if t.is_none() {
            self.warn(format!("unparseable {name}: {:?}", prop.value()));
        }
        t
    }

    fn time_list(&mut self, ev: &Component, name: &str) -> Vec<EventTime> {
        let mut out = Vec::new();
        for prop in ev.properties(name) {
            if prop
                .param("VALUE")
                .is_some_and(|v| v.eq_ignore_ascii_case("PERIOD"))
            {
                self.warn(format!("{name};VALUE=PERIOD is not supported, ignored"));
                continue;
            }
            for v in prop.value().split(',').filter(|v| !v.trim().is_empty()) {
                match self.time(prop, v) {
                    Some(t) => out.push(t),
                    None => self.warn(format!("unparseable {name} value: {v:?}")),
                }
            }
        }
        out
    }

    fn map_event(&mut self, ev: &Component) -> Result<EventData, MapError> {
        let start_prop = ev.property("DTSTART").ok_or(MapError::MissingDtStart)?;
        let start = self
            .time(start_prop, start_prop.value())
            .ok_or_else(|| MapError::InvalidDtStart(start_prop.value().to_owned()))?;
        let recurrence_id = self.time_prop(ev, "RECURRENCE-ID");
        let range_this_and_future = ev.property("RECURRENCE-ID").is_some_and(|p| {
            p.param("RANGE")
                .is_some_and(|r| r.eq_ignore_ascii_case("THISANDFUTURE"))
        });
        let (end, end_source) = self.end(ev, &start);

        let text = |name: &str| ev.property(name).map(|p| unescape_text(p.value()));

        let travel_time = ev.property("X-APPLE-TRAVEL-DURATION").and_then(|p| {
            let d = parse_duration(p.value());
            if d.is_none() {
                self.warn(format!(
                    "unparseable X-APPLE-TRAVEL-DURATION: {:?}",
                    p.value()
                ));
            }
            d
        });

        let mut alarms = Vec::new();
        let mut broken_alarms = 0;
        for a in ev.components_named("VALARM") {
            match self.alarm(a) {
                Some(alarm) => alarms.push(alarm),
                None if is_broken_visible_alarm(a) => broken_alarms += 1,
                None => {}
            }
        }

        Ok(EventData {
            recurrence_id,
            range_this_and_future,
            summary: text("SUMMARY").unwrap_or_default(),
            description: text("DESCRIPTION"),
            location: text("LOCATION"),
            start,
            end,
            end_source,
            travel_time,
            alarms,
            broken_alarms,
            rrule: ev.property("RRULE").map(|p| p.value().to_owned()),
            rdates: self.time_list(ev, "RDATE"),
            exdates: self.time_list(ev, "EXDATE"),
            sequence: ev
                .property("SEQUENCE")
                .and_then(|p| p.value().trim().parse().ok())
                .unwrap_or(0),
            cancelled: ev
                .property("STATUS")
                .is_some_and(|p| p.value().trim().eq_ignore_ascii_case("CANCELLED")),
        })
    }

    fn end(&mut self, ev: &Component, start: &EventTime) -> (EventTime, EndSource) {
        if let Some(end) = self.time_prop(ev, "DTEND") {
            if sort_key(&end) < sort_key(start) {
                self.warn("DTEND is before DTSTART, treated as no end".into());
            } else {
                return (end, EndSource::DtEnd);
            }
        } else if let Some(p) = ev.property("DURATION") {
            match parse_duration(p.value()).and_then(|d| add_duration(start, d)) {
                Some(end) => return (end, EndSource::Duration),
                None => self.warn(format!("unparseable DURATION: {:?}", p.value())),
            }
        }
        let end = match start {
            EventTime::Date(d) => d.succ_opt().map_or_else(|| start.clone(), EventTime::Date),
            other => other.clone(),
        };
        (end, EndSource::Implicit)
    }

    fn alarm(&mut self, a: &Component) -> Option<Alarm> {
        let Some(action) = a.property("ACTION") else {
            self.warn("VALARM without ACTION, ignored".into());
            return None;
        };
        let action = match action.value().trim().to_ascii_uppercase().as_str() {
            "DISPLAY" => AlarmAction::Display,
            "AUDIO" => AlarmAction::Audio,
            "EMAIL" => AlarmAction::Email,
            "NONE" => AlarmAction::None,
            other => AlarmAction::Other(other.to_owned()),
        };
        let Some(trig) = a.property("TRIGGER") else {
            self.warn("VALARM without TRIGGER, ignored".into());
            return None;
        };
        let absolute = trig
            .param("VALUE")
            .is_some_and(|v| v.eq_ignore_ascii_case("DATE-TIME"));
        let trigger = if absolute {
            parse_datetime(trig.value()).map(|(t, _)| AlarmTrigger::Absolute(t.and_utc()))
        } else {
            parse_duration(trig.value()).map(|offset| AlarmTrigger::Relative {
                offset,
                from_end: trig
                    .param("RELATED")
                    .is_some_and(|r| r.eq_ignore_ascii_case("END")),
            })
        };
        match trigger {
            Some(trigger) => Some(Alarm { trigger, action }),
            None => {
                self.warn(format!("unparseable TRIGGER: {:?}", trig.value()));
                None
            }
        }
    }
}

/// `start + d`; for all-day values the duration counts whole days.
fn add_duration(start: &EventTime, d: TimeDelta) -> Option<EventTime> {
    Some(match start {
        EventTime::Date(date) => {
            EventTime::Date(date.checked_add_signed(Duration::days(d.num_days()))?)
        }
        EventTime::Floating(n) => EventTime::Floating(n.checked_add_signed(d)?),
        EventTime::Utc(t) => EventTime::Utc(t.checked_add_signed(d)?),
        EventTime::Zoned { local, tzid, tz } => EventTime::Zoned {
            local: local.checked_add_signed(d)?,
            tzid: tzid.clone(),
            tz: *tz,
        },
    })
}

/// Rough comparison key (zones read as UTC); only used to spot `end < start`.
fn sort_key(t: &EventTime) -> NaiveDateTime {
    match t {
        EventTime::Date(d) => midnight(*d),
        EventTime::Floating(n) | EventTime::Zoned { local: n, .. } => *n,
        EventTime::Utc(u) => u.with_timezone(&Utc).naive_utc(),
    }
}

fn midnight(d: NaiveDate) -> NaiveDateTime {
    d.and_time(chrono::NaiveTime::MIN)
}
