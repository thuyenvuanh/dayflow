//! Calendar domain model, independent of the CalDAV wire format.

use chrono::{DateTime, NaiveDate, Utc};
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
}

/// Start or end of an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventTime {
    /// All-day value (`VALUE=DATE`).
    Date(NaiveDate),
    /// Timed value, normalised to UTC.
    DateTime(DateTime<Utc>),
}

impl EventTime {
    pub fn is_all_day(&self) -> bool {
        matches!(self, Self::Date(_))
    }

    /// Calendar date of this value in UTC.
    pub fn date_utc(&self) -> NaiveDate {
        match self {
            Self::Date(d) => *d,
            Self::DateTime(dt) => dt.date_naive(),
        }
    }
}

/// A single VEVENT.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    /// iCalendar UID.
    pub uid: String,
    /// URL of the `.ics` resource that holds this event.
    pub href: Option<Url>,
    /// ETag of the resource, needed for safe updates (`If-Match`).
    pub etag: Option<String>,
    pub summary: String,
    pub description: Option<String>,
    pub location: Option<String>,
    pub start: EventTime,
    pub end: Option<EventTime>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_day_detection() {
        let d = EventTime::Date(NaiveDate::from_ymd_opt(2026, 12, 25).unwrap());
        assert!(d.is_all_day());
        let t = EventTime::DateTime(Utc::now());
        assert!(!t.is_all_day());
    }
}
