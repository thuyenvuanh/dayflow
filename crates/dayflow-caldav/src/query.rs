//! DAV-2: reading events of a time range (`REPORT calendar-query`).

use chrono::{DateTime, Duration, Utc};
use dayflow_core::{Components, EventResource, TodoResource};
use url::Url;

use crate::xml;
use crate::{CalDavClient, Result};

/// Half-open `[start, end)` in UTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeRange {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

impl TimeRange {
    pub fn new(start: DateTime<Utc>, end: DateTime<Utc>) -> Self {
        Self { start, end }
    }

    /// The same range widened by `days` on both sides.
    pub fn widened(&self, days: i64) -> Self {
        Self {
            start: self.start - Duration::days(days),
            end: self.end + Duration::days(days),
        }
    }

    /// True when `other` lies entirely inside `self`.
    pub fn contains(&self, other: &TimeRange) -> bool {
        self.start <= other.start && other.end <= self.end
    }

    fn ical(dt: DateTime<Utc>) -> String {
        dt.format("%Y%m%dT%H%M%SZ").to_string()
    }
}

/// A resource the server returned but we could not use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedResource {
    pub href: Url,
    pub reason: String,
}

#[derive(Debug, Default)]
pub struct FetchResult {
    pub resources: Vec<EventResource>,
    /// TODO-1: the `VTODO` resources (empty when the calendar holds none or
    /// does not accept them).
    pub todos: Vec<TodoResource>,
    /// Logged at `warn`, never fatal.
    pub skipped: Vec<SkippedResource>,
}

fn report_body(range: TimeRange) -> String {
    report_body_for("VEVENT", range)
}

fn report_body_for(component: &str, range: TimeRange) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<c:calendar-query xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">
  <d:prop><d:getetag/><c:calendar-data/></d:prop>
  <c:filter>
    <c:comp-filter name="VCALENDAR">
      <c:comp-filter name="{}">
        <c:time-range start="{}" end="{}"/>
      </c:comp-filter>
    </c:comp-filter>
  </c:filter>
</c:calendar-query>"#,
        component,
        TimeRange::ical(range.start),
        TimeRange::ical(range.end)
    )
}

impl CalDavClient {
    /// Events and tasks of `calendar` in one go (the two `REPORT`s run
    /// concurrently). A collection that does not accept a type is not asked
    /// for it.
    pub async fn fetch_calendar(
        &self,
        calendar: &Url,
        range: TimeRange,
        components: Components,
    ) -> Result<FetchResult> {
        let events = async {
            if components.events {
                self.fetch_events(calendar, range).await
            } else {
                Ok(FetchResult::default())
            }
        };
        let todos = async {
            if components.todos {
                self.fetch_todos(calendar, range).await
            } else {
                Ok(FetchResult::default())
            }
        };
        let (events, todos) = tokio::join!(events, todos);
        let mut out = events?;
        // A failing task query must not hide the events: log it, keep the rest.
        match todos {
            Ok(t) => {
                out.todos = t.todos;
                out.skipped.extend(t.skipped);
            }
            Err(e) if matches!(e.kind(), crate::ErrorKind::Auth | crate::ErrorKind::Offline) => {
                return Err(e);
            }
            Err(e) => {
                tracing::warn!(
                    calendar = %dayflow_core::redact_url(calendar),
                    reason = %e,
                    "tasks could not be loaded"
                );
            }
        }
        Ok(out)
    }

    /// Loads the tasks (`VTODO`) of `calendar` that touch `range`. Tasks with
    /// neither `DUE` nor `DTSTART` match every range on the server (RFC 4791
    /// §9.9); they carry no time, so they are dropped here.
    pub async fn fetch_todos(&self, calendar: &Url, range: TimeRange) -> Result<FetchResult> {
        let started = std::time::Instant::now();
        let resp = self
            .send_dav("REPORT", calendar, 1, &report_body_for("VTODO", range))
            .await?;
        let responses = xml::parse_multistatus(&resp.body)?;
        let mut result = FetchResult::default();
        let mut undated = 0;
        for r in responses {
            let Ok(href) = resp.url.join(&r.href) else {
                continue;
            };
            let Some(raw) = r.calendar_data else {
                continue;
            };
            match dayflow_ical::parse_todo_resource(&raw, calendar.clone(), href.clone(), r.etag) {
                Ok(Some(t)) if t.data.when().is_some() => result.todos.push(t),
                Ok(Some(_)) => undated += 1,
                Ok(None) => {}
                Err(e) => {
                    tracing::warn!(href = %href.path(), reason = %e, "skipping unusable task");
                    result.skipped.push(SkippedResource {
                        href,
                        reason: e.to_string(),
                    });
                }
            }
        }
        tracing::debug!(
            calendar = %dayflow_core::redact_url(calendar),
            todos = result.todos.len(),
            undated,
            ms = started.elapsed().as_millis() as u64,
            "fetched tasks"
        );
        Ok(result)
    }

    /// Loads the events of `calendar` that touch `range`.
    ///
    /// The server compares floating and all-day events in *its own* time zone,
    /// so callers should widen the visible range by ±1 day
    /// ([`TimeRange::widened`]); exact filtering is up to the layout code.
    /// Recurring events that started before the range are returned too
    /// (RFC 4791 §9.9). `calendar-data` is requested whole, never `<expand>`,
    /// so the original text survives for lossless writes.
    pub async fn fetch_events(&self, calendar: &Url, range: TimeRange) -> Result<FetchResult> {
        let started = std::time::Instant::now();
        let resp = self
            .send_dav("REPORT", calendar, 1, &report_body(range))
            .await?;
        let network = started.elapsed();
        let responses = xml::parse_multistatus(&resp.body)?;
        let cal_ref = calendar.clone();
        let mut result = FetchResult::default();
        for r in responses {
            let Ok(href) = resp.url.join(&r.href) else {
                continue;
            };
            let Some(raw) = r.calendar_data else {
                // Collection itself or a resource without data.
                if r.href.ends_with('/') {
                    continue;
                }
                result.skipped.push(SkippedResource {
                    href,
                    reason: "no calendar-data".into(),
                });
                continue;
            };
            match dayflow_ical::parse_resource(&raw, cal_ref.clone(), href.clone(), r.etag) {
                Ok(Some(res)) => {
                    for w in &res.warnings {
                        tracing::debug!(href = %href.path(), warning = %w, "iCalendar warning");
                    }
                    result.resources.push(res);
                }
                Ok(None) => {}
                Err(e) => {
                    tracing::warn!(href = %href.path(), reason = %e, "skipping unusable resource");
                    result.skipped.push(SkippedResource {
                        href,
                        reason: e.to_string(),
                    });
                }
            }
        }
        // OPS-6 / PERF-7: real numbers from the owner's server, in the log.
        tracing::debug!(
            calendar = %dayflow_core::redact_url(calendar),
            resources = result.resources.len(),
            bytes = resp.body.len(),
            network_ms = network.as_millis() as u64,
            parse_ms = (started.elapsed() - network).as_millis() as u64,
            "fetched events"
        );
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;
    use wiremock::matchers::{body_string_contains, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::Credentials;

    const SIMPLE: &str = include_str!("../../dayflow-ical/tests/fixtures/apple-simple.ics");
    const RECURRING: &str = include_str!("../../dayflow-ical/tests/fixtures/apple-recurring.ics");
    const TODO: &str = include_str!("../../dayflow-ical/tests/fixtures/vtodo-only.ics");

    fn utc(y: i32, m: u32, d: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, m, d, 0, 0, 0).unwrap()
    }

    #[test]
    fn range_formatting_and_widening() {
        let r = TimeRange::new(utc(2026, 12, 7), utc(2026, 12, 14));
        let body = report_body(r);
        assert!(body.contains(r#"start="20261207T000000Z" end="20261214T000000Z""#));
        let w = r.widened(1);
        assert_eq!((w.start, w.end), (utc(2026, 12, 6), utc(2026, 12, 15)));
        assert!(w.contains(&r) && !r.contains(&w));
    }

    fn entry(href: &str, etag: &str, data: Option<String>) -> String {
        let data = data
            .map(|d| format!("<c:calendar-data><![CDATA[{d}]]></c:calendar-data>"))
            .unwrap_or_default();
        format!(
            r#"<d:response><d:href>{href}</d:href><d:propstat><d:prop>
            <d:getetag>{etag}</d:getetag>{data}</d:prop>
            <d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>"#
        )
    }

    #[tokio::test]
    async fn fetch_splits_ok_broken_and_todo() {
        let server = MockServer::start().await;
        let body = format!(
            r#"<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">{}{}{}{}</d:multistatus>"#,
            entry("/alice/work/a.ics", "\"etag-a\"", Some(SIMPLE.into())),
            entry("/alice/work/b.ics", "\"etag-b\"", Some(RECURRING.into())),
            entry(
                "/alice/work/broken.ics",
                "\"etag-c\"",
                Some("BEGIN:VCALENDAR\nGARBAGE".into())
            ),
            entry("/alice/work/todo.ics", "\"etag-d\"", Some(TODO.into())),
        );
        Mock::given(method("REPORT"))
            .and(path("/alice/work/"))
            .and(body_string_contains("time-range"))
            .respond_with(ResponseTemplate::new(207).set_body_string(body))
            .mount(&server)
            .await;
        let c = CalDavClient::new(
            Url::parse(&server.uri()).unwrap(),
            Credentials {
                username: "a".into(),
                password: "b".into(),
            },
        )
        .unwrap();
        let cal = Url::parse(&format!("{}/alice/work/", server.uri())).unwrap();
        let r = c
            .fetch_events(&cal, TimeRange::new(utc(2026, 12, 7), utc(2026, 12, 14)))
            .await
            .unwrap();
        assert_eq!(r.resources.len(), 2);
        assert_eq!(r.skipped.len(), 1, "VTODO-only is dropped silently");
        assert_eq!(r.skipped[0].href.path(), "/alice/work/broken.ics");
        let a = r
            .resources
            .iter()
            .find(|x| x.href.path().ends_with("a.ics"))
            .unwrap();
        assert_eq!(a.etag.as_deref(), Some("\"etag-a\""), "quotes kept");
        assert_eq!(a.calendar, cal);
        assert_eq!(a.raw, SIMPLE, "calendar-data kept verbatim");
    }

    #[tokio::test]
    async fn fetch_error_statuses_propagate() {
        let server = MockServer::start().await;
        Mock::given(method("REPORT"))
            .respond_with(ResponseTemplate::new(401))
            .mount(&server)
            .await;
        let c = CalDavClient::new(
            Url::parse(&server.uri()).unwrap(),
            Credentials {
                username: "a".into(),
                password: "b".into(),
            },
        )
        .unwrap();
        let err = c
            .fetch_events(
                c.base_url(),
                TimeRange::new(utc(2026, 1, 1), utc(2026, 1, 2)),
            )
            .await
            .unwrap_err();
        assert!(matches!(err, crate::Error::Unauthorized));
    }
}
