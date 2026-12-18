//! Calendar domain model, independent of the CalDAV and iCalendar wire formats.

use chrono::{DateTime, FixedOffset, NaiveDate, NaiveDateTime, Offset, TimeDelta, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use url::Url;

/// A calendar collection on the server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Calendar {
    /// Absolute URL of the calendar collection.
    pub url: Url,
    pub display_name: String,
    /// Color as `#RRGGBB`, if the server provides one.
    pub color: Option<String>,
    /// Server sync token / CTag, used later for incremental sync.
    pub ctag: Option<String>,
    /// Which component types the collection accepts (TODO-1).
    #[serde(default)]
    pub components: Components,
}

/// `supported-calendar-component-set` of a collection. A server that does not
/// declare the set is treated as accepting both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Components {
    pub events: bool,
    pub todos: bool,
}

impl Default for Components {
    fn default() -> Self {
        Self {
            events: true,
            todos: true,
        }
    }
}

impl Components {
    pub const EVENTS_ONLY: Self = Self {
        events: true,
        todos: false,
    };
}

/// What a TZID resolved to. Resolved once while mapping, so core never needs the `.ics`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TzRef {
    Iana(chrono_tz::Tz),
    /// From a `VTIMEZONE` with a single fixed offset.
    Fixed(FixedOffset),
    /// Unresolvable; treated as floating (local time of the PC), with a warning.
    Unknown,
}

/// Start, end or recurrence-id of an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventTime {
    /// `VALUE=DATE` (all-day).
    Date(NaiveDate),
    /// No `Z`, no `TZID`.
    Floating(NaiveDateTime),
    Utc(DateTime<Utc>),
    /// `TZID=...`; `tzid` is kept verbatim so it can be written back unchanged.
    Zoned {
        local: NaiveDateTime,
        tzid: String,
        tz: TzRef,
    },
}

impl EventTime {
    pub fn is_all_day(&self) -> bool {
        matches!(self, Self::Date(_))
    }

    /// The instant for timed values, `None` for `Date`. Floating and
    /// [`TzRef::Unknown`] values are read in `local_tz`.
    ///
    /// DST (RFC 5545 §3.3.5): an ambiguous local time takes the earlier
    /// instant; a nonexistent one uses the offset in effect before the gap.
    pub fn to_utc(&self, local_tz: &chrono_tz::Tz) -> Option<DateTime<Utc>> {
        match self {
            Self::Date(_) => None,
            Self::Utc(dt) => Some(*dt),
            Self::Floating(local) => resolve_local(local_tz, *local),
            Self::Zoned { local, tz, .. } => match tz {
                TzRef::Iana(tz) => resolve_local(tz, *local),
                TzRef::Fixed(off) => resolve_local(off, *local),
                TzRef::Unknown => resolve_local(local_tz, *local),
            },
        }
    }
}

fn resolve_local<T: TimeZone>(tz: &T, local: NaiveDateTime) -> Option<DateTime<Utc>> {
    if let Some(dt) = tz.from_local_datetime(&local).earliest() {
        return Some(dt.with_timezone(&Utc));
    }
    // In a DST gap: use the offset that was in effect just before it.
    let before = tz
        .from_local_datetime(&local.checked_sub_signed(TimeDelta::hours(3))?)
        .earliest()?;
    let offset = before.offset().fix();
    local.checked_sub_offset(offset).map(|n| n.and_utc())
}

/// Which property the writer must patch when the end changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndSource {
    DtEnd,
    Duration,
    Implicit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlarmTrigger {
    Relative { offset: TimeDelta, from_end: bool },
    Absolute(DateTime<Utc>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlarmAction {
    Display,
    Audio,
    Email,
    None,
    Other(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alarm {
    pub trigger: AlarmTrigger,
    pub action: AlarmAction,
}

impl Alarm {
    /// `false` for `ACTION:NONE` (Apple's placeholder alarm).
    pub fn is_user_visible(&self) -> bool {
        self.action != AlarmAction::None
    }
}

/// One `VEVENT`: the master or one override.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventData {
    /// `None` = master.
    pub recurrence_id: Option<EventTime>,
    /// `RECURRENCE-ID;RANGE=THISANDFUTURE` (iPhone "this and following"):
    /// readable, never written by Dayflow.
    pub range_this_and_future: bool,
    /// Empty when missing.
    pub summary: String,
    /// TEXT-unescaped.
    pub description: Option<String>,
    /// TEXT-unescaped.
    pub location: Option<String>,
    pub start: EventTime,
    /// Always resolved.
    pub end: EventTime,
    pub end_source: EndSource,
    /// `X-APPLE-TRAVEL-DURATION`.
    pub travel_time: Option<TimeDelta>,
    pub alarms: Vec<Alarm>,
    /// `VALARM`s that are not `ACTION:NONE` but could not be read (missing or
    /// broken `TRIGGER`). They still ring on other devices, so the reminder is
    /// locked while any exist.
    pub broken_alarms: u32,
    /// Raw `RRULE` value, expanded later.
    pub rrule: Option<String>,
    pub rdates: Vec<EventTime>,
    pub exdates: Vec<EventTime>,
    pub sequence: u32,
    /// `STATUS:CANCELLED`.
    pub cancelled: bool,
}

/// One CalDAV resource (`.ics` file) = one UID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventResource {
    /// Calendar collection URL.
    pub calendar: Url,
    pub href: Url,
    pub etag: Option<String>,
    pub uid: String,
    /// `None`: overrides only (allowed by the RFC).
    pub master: Option<EventData>,
    pub overrides: Vec<EventData>,
    /// Original body; the writer re-parses it to patch.
    pub raw: String,
    /// Non-fatal mapping issues, for logs.
    pub warnings: Vec<String>,
}

/// One displayed instance of an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Occurrence {
    pub href: Url,
    pub recurrence_id: Option<EventTime>,
    pub start: EventTime,
    pub end: EventTime,
    pub is_override: bool,
    /// Index into `EventResource::overrides` for an override; `None` = master data.
    pub override_index: Option<usize>,
}

/// Stable identity of one displayed occurrence: selection, popover, drag & drop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OccKey {
    pub href: Url,
    /// `None` for a non-recurring event.
    pub recurrence_id: Option<EventTime>,
}

impl Occurrence {
    pub fn key(&self) -> OccKey {
        OccKey {
            href: self.href.clone(),
            recurrence_id: self.recurrence_id.clone(),
        }
    }
}

impl EventResource {
    /// The master has an `RRULE` or `RDATE`s.
    pub fn is_recurring(&self) -> bool {
        self.master
            .as_ref()
            .is_some_and(|m| m.rrule.is_some() || !m.rdates.is_empty())
    }

    /// The single occurrence of a non-recurring event.
    pub fn single_occurrence(&self) -> Option<Occurrence> {
        if self.is_recurring() {
            return None;
        }
        let m = self.master.as_ref()?;
        Some(Occurrence {
            href: self.href.clone(),
            recurrence_id: None,
            start: m.start.clone(),
            end: m.end.clone(),
            is_override: false,
            override_index: None,
        })
    }

    /// The `EventData` an occurrence displays (override or master).
    pub fn data_of(&self, occ: &Occurrence) -> Option<&EventData> {
        match occ.override_index {
            Some(i) => self.overrides.get(i),
            None => self.master.as_ref(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono_tz::{Asia::Ho_Chi_Minh, Europe::Berlin};

    fn ndt(y: i32, mo: u32, d: u32, h: u32, mi: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(y, mo, d)
            .and_then(|d| d.and_hms_opt(h, mi, 0))
            .expect("valid test datetime")
    }

    fn zoned(local: NaiveDateTime, tz: TzRef) -> EventTime {
        EventTime::Zoned {
            local,
            tzid: "X".into(),
            tz,
        }
    }

    #[test]
    fn all_day_detection() {
        let d = EventTime::Date(NaiveDate::from_ymd_opt(2026, 12, 25).expect("date"));
        assert!(d.is_all_day());
        assert_eq!(d.to_utc(&Ho_Chi_Minh), None);
        assert!(!EventTime::Utc(Utc::now()).is_all_day());
    }

    #[test]
    fn to_utc_variants() {
        let local = ndt(2026, 9, 7, 9, 0);
        let want = ndt(2026, 9, 7, 2, 0).and_utc();
        assert_eq!(EventTime::Utc(want).to_utc(&Berlin), Some(want));
        assert_eq!(EventTime::Floating(local).to_utc(&Ho_Chi_Minh), Some(want));
        assert_eq!(
            zoned(local, TzRef::Iana(Ho_Chi_Minh)).to_utc(&Berlin),
            Some(want)
        );
        let fixed = FixedOffset::east_opt(7 * 3600).expect("offset");
        assert_eq!(
            zoned(local, TzRef::Fixed(fixed)).to_utc(&Berlin),
            Some(want)
        );
        assert_eq!(
            zoned(local, TzRef::Unknown).to_utc(&Ho_Chi_Minh),
            Some(want)
        );
    }

    #[test]
    fn dst_ambiguous_takes_earlier() {
        // 2026-10-25 02:30 happens twice in Berlin (CEST then CET).
        let t = zoned(ndt(2026, 10, 25, 2, 30), TzRef::Iana(Berlin));
        assert_eq!(t.to_utc(&Berlin), Some(ndt(2026, 10, 25, 0, 30).and_utc()));
    }

    #[test]
    fn dst_gap_uses_offset_before_gap() {
        // 2026-03-29 02:30 does not exist in Berlin; CET (+1) applies before the gap.
        let t = zoned(ndt(2026, 3, 29, 2, 30), TzRef::Iana(Berlin));
        assert_eq!(t.to_utc(&Berlin), Some(ndt(2026, 3, 29, 1, 30).and_utc()));
    }

    #[test]
    fn dummy_alarm_is_not_visible() {
        let trigger = AlarmTrigger::Absolute(Utc::now());
        let a = |action| Alarm {
            trigger: trigger.clone(),
            action,
        };
        assert!(!a(AlarmAction::None).is_user_visible());
        assert!(a(AlarmAction::Display).is_user_visible());
        assert!(a(AlarmAction::Other("X".into())).is_user_visible());
    }

    fn resource(rrule: Option<&str>) -> EventResource {
        let url = Url::parse("https://example.invalid/cal/e.ics").expect("url");
        let start = EventTime::Date(NaiveDate::from_ymd_opt(2026, 12, 25).expect("date"));
        EventResource {
            calendar: url.clone(),
            href: url,
            etag: None,
            uid: "u".into(),
            master: Some(EventData {
                recurrence_id: None,
                range_this_and_future: false,
                summary: String::new(),
                description: None,
                location: None,
                end: start.clone(),
                start,
                end_source: EndSource::Implicit,
                travel_time: None,
                alarms: vec![],
                broken_alarms: 0,
                rrule: rrule.map(str::to_owned),
                rdates: vec![],
                exdates: vec![],
                sequence: 0,
                cancelled: false,
            }),
            overrides: vec![],
            raw: String::new(),
            warnings: vec![],
        }
    }

    #[test]
    fn single_occurrence_only_for_non_recurring() {
        let plain = resource(None);
        assert!(!plain.is_recurring());
        let occ = plain.single_occurrence().expect("one occurrence");
        assert!(!occ.is_override);
        assert_eq!(occ.href, plain.href);
        let rec = resource(Some("FREQ=DAILY"));
        assert!(rec.is_recurring());
        assert_eq!(rec.single_occurrence(), None);
    }
}
