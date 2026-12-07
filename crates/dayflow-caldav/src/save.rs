//! DAV-5: the save flow. Patch the cached `.ics`, write it with `If-Match`,
//! read the server's normalised copy back, and turn `412` into a conflict.
//!
//! ```text
//! prepare()  pure: patch the text, build the optimistic `after` (CORE-2)
//! save()     PUT/DELETE/MOVE -> GET   (412 -> GET -> SaveError::Conflict)
//! ```
//!
//! Nothing here retries a conflicting write: the owner decides (dialog in
//! `event-form`), and the next save then uses the fresh ETag.

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use dayflow_core::change::{EventChange, Target, Timing};
use dayflow_core::{EventResource, EventTime};
use dayflow_ical::{
    DeleteOutcome, Document, EditError, NewEvent, WriteCtx, apply_change, delete_occurrence,
    duplicate, new_event, parse_resource,
};
use url::Url;

use crate::{CalDavClient, Error};

/// What the writer needs from the app besides the operation.
#[derive(Debug, Clone, Copy)]
pub struct SaveCtx {
    pub now: DateTime<Utc>,
    /// Zone of the PC (`LocalZone.tz`).
    pub local_tz: Tz,
}

impl From<SaveCtx> for WriteCtx {
    fn from(c: SaveCtx) -> Self {
        WriteCtx {
            now: c.now,
            local_tz: c.local_tz,
        }
    }
}

#[derive(Debug, Clone)]
pub enum SaveOp {
    /// Change one event, or one occurrence of a series (REC-2).
    Edit { target: Target, change: EventChange },
    /// Delete one occurrence of a series (REC-3).
    DeleteOccurrence(EventTime),
    /// Delete the whole resource.
    Delete,
    /// Move the event to another calendar.
    Move { dest: Url },
    /// A plain copy of the event (or one occurrence) at `timing`.
    Duplicate {
        calendar: Url,
        from: Target,
        timing: Timing,
    },
    /// A brand-new event.
    Create { calendar: Url, event: NewEvent },
}

#[derive(Debug, Clone)]
pub enum SaveError {
    /// `412`: the event changed on the server. `fresh` is the server's copy
    /// (`None`: it was deleted there).
    Conflict {
        fresh: Option<Box<EventResource>>,
    },
    Edit(EditError),
    Dav(Error),
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Conflict { .. } => f.write_str("the event changed on the server"),
            Self::Edit(e) => e.fmt(f),
            Self::Dav(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for SaveError {}

impl From<Error> for SaveError {
    fn from(e: Error) -> Self {
        Self::Dav(e)
    }
}

impl From<EditError> for SaveError {
    fn from(e: EditError) -> Self {
        Self::Edit(e)
    }
}

/// What the server confirmed.
#[derive(Debug, Clone)]
pub struct Saved {
    /// The server's normalised copy (cache `upsert`). `None` after a delete,
    /// or when the `GET` after the write failed (then see `needs_reload`).
    pub fresh: Option<EventResource>,
    /// The write went through but the copy could not be read back: `fresh`
    /// then holds what was sent, with `etag: None`, and the calendar should be
    /// reloaded. The next `save_op` on it reads the ETag first.
    pub needs_reload: bool,
}

#[derive(Debug, Clone)]
enum Request {
    Create { file_name: String, body: String },
    Update { etag: Option<String>, body: String },
    Delete { etag: Option<String> },
    Move { etag: Option<String>, dest: Url },
}

/// A patched, not yet sent operation. `after` is what the view shows while the
/// request runs (parsed from the body that will be sent).
#[derive(Debug, Clone)]
pub struct Prepared {
    /// `None` for deletes.
    pub after: Option<EventResource>,
    /// Where the resource lives now (`None` for a create).
    pub href: Option<Url>,
    /// Calendar the result belongs to (the destination for a move).
    pub calendar: Url,
    /// Calendar the resource lives in now (same as `calendar` except for a move).
    pub source_calendar: Url,
    request: Request,
}

fn parse_after(
    body: &str,
    calendar: &Url,
    href: &Url,
    etag: Option<String>,
) -> Option<EventResource> {
    parse_resource(body, calendar.clone(), href.clone(), etag)
        .ok()
        .flatten()
}

fn to_text(doc: &Document) -> Result<String, SaveError> {
    String::from_utf8(doc.to_bytes())
        .map_err(|_| SaveError::Edit(EditError::Invalid("the event is not valid UTF-8".into())))
}

/// Patch the cached text for `op`. Pure (no network).
pub fn prepare(
    current: Option<&EventResource>,
    op: &SaveOp,
    ctx: &SaveCtx,
) -> Result<Prepared, SaveError> {
    let wctx = WriteCtx::from(*ctx);
    let existing = || current.ok_or(SaveError::Edit(EditError::NoEvent));
    let parse = |c: &EventResource| {
        Document::parse(c.raw.as_bytes())
            .map_err(|e| SaveError::Edit(EditError::Invalid(e.to_string())))
    };

    match op {
        SaveOp::Edit { target, change } => {
            let cur = existing()?;
            if change.is_empty() {
                return Err(EditError::Invalid("no changes to save".into()).into());
            }
            let mut doc = parse(cur)?;
            apply_change(&mut doc, target, change, &wctx)?;
            let body = to_text(&doc)?;
            Ok(Prepared {
                after: parse_after(&body, &cur.calendar, &cur.href, cur.etag.clone()),
                href: Some(cur.href.clone()),
                calendar: cur.calendar.clone(),
                source_calendar: cur.calendar.clone(),
                request: Request::Update {
                    etag: cur.etag.clone(),
                    body,
                },
            })
        }
        SaveOp::DeleteOccurrence(rid) => {
            let cur = existing()?;
            let mut doc = parse(cur)?;
            match delete_occurrence(&mut doc, rid, &wctx)? {
                DeleteOutcome::Patched => {
                    let body = to_text(&doc)?;
                    Ok(Prepared {
                        after: parse_after(&body, &cur.calendar, &cur.href, cur.etag.clone()),
                        href: Some(cur.href.clone()),
                        calendar: cur.calendar.clone(),
                        source_calendar: cur.calendar.clone(),
                        request: Request::Update {
                            etag: cur.etag.clone(),
                            body,
                        },
                    })
                }
                DeleteOutcome::DeleteResource => Ok(delete_request(cur)),
            }
        }
        SaveOp::Delete => Ok(delete_request(existing()?)),
        SaveOp::Move { dest } => {
            let cur = existing()?;
            let name = cur
                .href
                .path_segments()
                .and_then(|mut s| s.next_back())
                .filter(|n| !n.is_empty())
                .ok_or(Error::Rejected { status: 400 })?;
            let mut base = dest.clone();
            if !base.path().ends_with('/') {
                base.set_path(&format!("{}/", base.path()));
            }
            let new_href = base.join(name).map_err(Error::from)?;
            Ok(Prepared {
                after: parse_after(&cur.raw, dest, &new_href, cur.etag.clone()),
                href: Some(cur.href.clone()),
                calendar: dest.clone(),
                source_calendar: cur.calendar.clone(),
                request: Request::Move {
                    etag: cur.etag.clone(),
                    dest: dest.clone(),
                },
            })
        }
        SaveOp::Duplicate {
            calendar,
            from,
            timing,
        } => {
            let cur = existing()?;
            let doc = parse(cur)?;
            let new = duplicate(&doc, from, *timing, &wctx)?;
            Ok(create_request(calendar, new.file_name, new.body))
        }
        SaveOp::Create { calendar, event } => {
            let new = new_event(event, &wctx);
            Ok(create_request(calendar, new.file_name, new.body))
        }
    }
}

fn delete_request(cur: &EventResource) -> Prepared {
    Prepared {
        after: None,
        href: Some(cur.href.clone()),
        calendar: cur.calendar.clone(),
        source_calendar: cur.calendar.clone(),
        request: Request::Delete {
            etag: cur.etag.clone(),
        },
    }
}

fn create_request(calendar: &Url, file_name: String, body: String) -> Prepared {
    let mut base = calendar.clone();
    if !base.path().ends_with('/') {
        base.set_path(&format!("{}/", base.path()));
    }
    // A file name outside `[A-Za-z0-9._-]` is rejected when the request is sent.
    let href = base.join(&file_name).ok();
    Prepared {
        after: href
            .as_ref()
            .and_then(|h| parse_after(&body, calendar, h, None)),
        href: None,
        calendar: calendar.clone(),
        source_calendar: calendar.clone(),
        request: Request::Create { file_name, body },
    }
}

impl Prepared {
    /// The href an optimistic view shows: the resource itself, or the
    /// future href of a create / duplicate / move.
    pub fn after_href(&self) -> Option<&Url> {
        self.after.as_ref().map(|a| &a.href)
    }
}

impl CalDavClient {
    /// Send a prepared operation.
    pub async fn save(&self, prepared: &Prepared) -> Result<Saved, SaveError> {
        let calendar = &prepared.calendar;
        match &prepared.request {
            Request::Create { file_name, body } => {
                let ok = self.create(calendar, file_name, body).await?;
                Ok(self
                    .read_back(calendar, &ok.href, prepared.after.as_ref())
                    .await)
            }
            Request::Update { etag, body } => {
                let href = prepared.href.as_ref().ok_or(Error::NoEtag)?;
                match self.update(href, etag.as_deref(), body).await {
                    Ok(ok) => Ok(self
                        .read_back(calendar, &ok.href, prepared.after.as_ref())
                        .await),
                    Err(Error::Conflict) => Err(self.conflict(calendar, href).await),
                    Err(e) => Err(e.into()),
                }
            }
            Request::Delete { etag } => {
                let href = prepared.href.as_ref().ok_or(Error::NoEtag)?;
                match self.delete(href, etag.as_deref()).await {
                    Ok(()) => Ok(Saved {
                        fresh: None,
                        needs_reload: false,
                    }),
                    Err(Error::Conflict) => {
                        Err(self.conflict(&prepared.source_calendar, href).await)
                    }
                    Err(e) => Err(e.into()),
                }
            }
            Request::Move { etag, dest } => {
                let href = prepared.href.as_ref().ok_or(Error::NoEtag)?;
                match self.move_to(href, etag.as_deref(), dest).await {
                    Ok(ok) => Ok(self
                        .read_back(dest, &ok.href, prepared.after.as_ref())
                        .await),
                    Err(Error::Conflict) => {
                        // The event still lives at its old href, in its old calendar.
                        Err(self.conflict(&prepared.source_calendar, href).await)
                    }
                    Err(e) => Err(e.into()),
                }
            }
        }
    }

    /// Patch + send in one call. When the cached copy has no ETag (a previous
    /// `GET` failed, or the server never sent one) it is read from the server
    /// first, then patched: never an unconditional write, never a spurious
    /// `NoEtag`.
    pub async fn save_op(
        &self,
        current: Option<&EventResource>,
        op: &SaveOp,
        ctx: &SaveCtx,
    ) -> Result<Saved, SaveError> {
        let refreshed;
        let current = match current {
            Some(c) if c.etag.as_deref().is_none_or(|e| e.trim().is_empty()) => {
                refreshed = self.reload(c).await?;
                Some(&refreshed)
            }
            other => other,
        };
        let prepared = prepare(current, op, ctx)?;
        self.save(&prepared).await
    }

    /// `GET` the resource again and parse it.
    async fn reload(&self, c: &EventResource) -> Result<EventResource, SaveError> {
        let f = self.get(&c.href).await?;
        parse_resource(&f.body, c.calendar.clone(), c.href.clone(), f.etag)
            .ok()
            .flatten()
            .ok_or_else(|| SaveError::Dav(Error::NotCalDav("unusable event on the server".into())))
    }

    /// `GET` the saved copy. When that fails the write still counts: `fallback`
    /// (what we sent, without an ETag) is returned so the view does not jump
    /// back, and the next `save_op` reads the ETag first (no spurious `412`).
    async fn read_back(
        &self,
        calendar: &Url,
        href: &Url,
        fallback: Option<&EventResource>,
    ) -> Saved {
        let fetched = match self.get(href).await {
            Ok(f) => parse_resource(&f.body, calendar.clone(), href.clone(), f.etag)
                .ok()
                .flatten(),
            Err(_) => None,
        };
        match fetched {
            Some(fresh) => Saved {
                fresh: Some(fresh),
                needs_reload: false,
            },
            None => Saved {
                fresh: fallback.map(|a| EventResource {
                    etag: None,
                    ..a.clone()
                }),
                needs_reload: true,
            },
        }
    }

    /// `412`: fetch the server's copy for the conflict dialog.
    async fn conflict(&self, calendar: &Url, href: &Url) -> SaveError {
        match self.get(href).await {
            Ok(f) => match parse_resource(&f.body, calendar.clone(), href.clone(), f.etag) {
                Ok(Some(fresh)) => SaveError::Conflict {
                    fresh: Some(Box::new(fresh)),
                },
                _ => SaveError::Dav(Error::NotCalDav("unusable event on the server".into())),
            },
            Err(Error::NotFound { .. }) => SaveError::Conflict { fresh: None },
            Err(e) => SaveError::Dav(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;
    use chrono_tz::Asia::Ho_Chi_Minh;
    use wiremock::matchers::{body_string_contains, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::Credentials;

    const SIMPLE: &str = include_str!("../../dayflow-ical/tests/fixtures/apple-simple.ics");

    fn ctx() -> SaveCtx {
        SaveCtx {
            now: Utc.with_ymd_and_hms(2026, 12, 7, 3, 0, 0).unwrap(),
            local_tz: Ho_Chi_Minh,
        }
    }

    fn client(server: &MockServer) -> CalDavClient {
        CalDavClient::new(
            Url::parse(&server.uri()).unwrap(),
            Credentials {
                username: "a".into(),
                password: "b".into(),
            },
        )
        .unwrap()
    }

    fn current(server: &MockServer, etag: Option<&str>) -> EventResource {
        let cal = Url::parse(&format!("{}/c/", server.uri())).unwrap();
        parse_resource(
            SIMPLE,
            cal.clone(),
            cal.join("e.ics").unwrap(),
            etag.map(str::to_owned),
        )
        .unwrap()
        .unwrap()
    }

    fn retitle(s: &str) -> SaveOp {
        SaveOp::Edit {
            target: Target::Master,
            change: EventChange {
                summary: Some(s.into()),
                ..Default::default()
            },
        }
    }

    fn serve_get(body: &str, etag: &str) -> Mock {
        Mock::given(method("GET"))
            .and(path("/c/e.ics"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("ETag", etag)
                    .set_body_string(body),
            )
    }

    #[test]
    fn prepare_edit_builds_after_from_the_body_it_will_send() {
        let cal = Url::parse("https://example.invalid/c/").unwrap();
        let cur = parse_resource(
            SIMPLE,
            cal.clone(),
            cal.join("e.ics").unwrap(),
            Some("\"e1\"".into()),
        )
        .unwrap()
        .unwrap();
        let p = prepare(Some(&cur), &retitle("Khám răng"), &ctx()).unwrap();
        let after = p.after.expect("after");
        assert_eq!(after.master.unwrap().summary, "Khám răng");
        assert_eq!(after.href, cur.href);
        assert_eq!(after.etag.as_deref(), Some("\"e1\""));
        assert!(after.raw.contains("SUMMARY:Khám răng"));
        // Untouched lines keep their bytes.
        assert!(after.raw.contains("DTSTART:20261001T080000Z\r\n"));
    }

    #[test]
    fn prepare_rejects_empty_change_and_missing_event() {
        let cal = Url::parse("https://example.invalid/c/").unwrap();
        let cur = parse_resource(
            SIMPLE,
            cal.clone(),
            cal.join("e.ics").unwrap(),
            Some("\"e1\"".into()),
        )
        .unwrap()
        .unwrap();
        let empty = SaveOp::Edit {
            target: Target::Master,
            change: EventChange::default(),
        };
        assert!(matches!(
            prepare(Some(&cur), &empty, &ctx()),
            Err(SaveError::Edit(EditError::Invalid(_)))
        ));
        assert!(matches!(
            prepare(None, &retitle("x"), &ctx()),
            Err(SaveError::Edit(EditError::NoEvent))
        ));
    }

    #[test]
    fn prepare_delete_move_create() {
        let cal = Url::parse("https://example.invalid/c/").unwrap();
        let other = Url::parse("https://example.invalid/d/").unwrap();
        let cur = parse_resource(
            SIMPLE,
            cal.clone(),
            cal.join("e.ics").unwrap(),
            Some("\"e1\"".into()),
        )
        .unwrap()
        .unwrap();
        let del = prepare(Some(&cur), &SaveOp::Delete, &ctx()).unwrap();
        assert!(del.after.is_none());

        let mv = prepare(
            Some(&cur),
            &SaveOp::Move {
                dest: other.clone(),
            },
            &ctx(),
        )
        .unwrap();
        let after = mv.after.expect("after");
        assert_eq!(after.href.as_str(), "https://example.invalid/d/e.ics");
        assert_eq!(after.calendar, other);

        let event = NewEvent {
            summary: "New".into(),
            location: None,
            description: None,
            timing: Timing::AllDay {
                first: chrono::NaiveDate::from_ymd_opt(2026, 12, 20).unwrap(),
                last: chrono::NaiveDate::from_ymd_opt(2026, 12, 20).unwrap(),
            },
            travel: None,
            reminder: None,
        };
        let c = prepare(
            None,
            &SaveOp::Create {
                calendar: cal.clone(),
                event,
            },
            &ctx(),
        )
        .unwrap();
        let after = c.after.expect("after");
        assert!(
            after
                .href
                .as_str()
                .starts_with("https://example.invalid/c/")
        );
        assert_eq!(after.etag, None);
    }

    #[tokio::test]
    async fn edit_sends_if_match_then_reads_the_normalised_copy_back() {
        let server = MockServer::start().await;
        Mock::given(method("PUT"))
            .and(path("/c/e.ics"))
            .and(header("if-match", "\"e1\""))
            .and(body_string_contains("SUMMARY:Retitled"))
            .respond_with(ResponseTemplate::new(204))
            .expect(1)
            .mount(&server)
            .await;
        // Radicale rewrites the file: the GET differs from what was sent.
        let normalised = SIMPLE.replace("SUMMARY:Dentist", "SUMMARY:Retitled");
        serve_get(&normalised, "\"e2\"")
            .expect(1)
            .mount(&server)
            .await;

        let cur = current(&server, Some("\"e1\""));
        let saved = client(&server)
            .save_op(Some(&cur), &retitle("Retitled"), &ctx())
            .await
            .unwrap();
        let fresh = saved.fresh.expect("fresh");
        assert_eq!(fresh.etag.as_deref(), Some("\"e2\""));
        assert_eq!(fresh.master.unwrap().summary, "Retitled");
        assert!(!saved.needs_reload);
    }

    #[tokio::test]
    async fn conflict_fetches_the_server_copy_and_never_retries() {
        let server = MockServer::start().await;
        Mock::given(method("PUT"))
            .respond_with(ResponseTemplate::new(412))
            .expect(1) // exactly one attempt
            .mount(&server)
            .await;
        let theirs = SIMPLE.replace("SUMMARY:Dentist", "SUMMARY:Edited on the phone");
        serve_get(&theirs, "\"e9\"").mount(&server).await;

        let cur = current(&server, Some("\"e1\""));
        let err = client(&server)
            .save_op(Some(&cur), &retitle("Mine"), &ctx())
            .await
            .unwrap_err();
        let SaveError::Conflict { fresh: Some(fresh) } = err else {
            panic!("expected conflict with a server copy, got {err:?}");
        };
        assert_eq!(fresh.etag.as_deref(), Some("\"e9\""));
        assert_eq!(fresh.master.unwrap().summary, "Edited on the phone");
    }

    #[tokio::test]
    async fn conflict_on_a_deleted_event_has_no_server_copy() {
        let server = MockServer::start().await;
        Mock::given(method("PUT"))
            .respond_with(ResponseTemplate::new(412))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(404))
            .mount(&server)
            .await;
        let cur = current(&server, Some("\"e1\""));
        let err = client(&server)
            .save_op(Some(&cur), &retitle("Mine"), &ctx())
            .await
            .unwrap_err();
        assert!(
            matches!(err, SaveError::Conflict { fresh: None }),
            "{err:?}"
        );
    }

    #[tokio::test]
    async fn failed_read_back_still_counts_as_saved() {
        let server = MockServer::start().await;
        Mock::given(method("PUT"))
            .respond_with(ResponseTemplate::new(204))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&server)
            .await;
        let cur = current(&server, Some("\"e1\""));
        let saved = client(&server)
            .save_op(Some(&cur), &retitle("Mine"), &ctx())
            .await
            .unwrap();
        let fresh = saved.fresh.expect("sent copy is returned");
        assert!(fresh.etag.is_none());
        assert!(saved.needs_reload);
    }

    #[tokio::test]
    async fn missing_etag_reads_the_server_first_then_patches() {
        let server = MockServer::start().await;
        serve_get(SIMPLE, "\"server-etag\"")
            .expect(2)
            .mount(&server)
            .await; // reload + read back
        Mock::given(method("PUT"))
            .and(header("if-match", "\"server-etag\""))
            .respond_with(ResponseTemplate::new(204))
            .expect(1)
            .mount(&server)
            .await;
        let cur = current(&server, None);
        client(&server)
            .save_op(Some(&cur), &retitle("Mine"), &ctx())
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn prepared_without_etag_is_refused_without_a_request() {
        let server = MockServer::start().await;
        let cur = current(&server, None);
        let p = prepare(Some(&cur), &retitle("Mine"), &ctx()).unwrap();
        let err = client(&server).save(&p).await.unwrap_err();
        assert!(matches!(err, SaveError::Dav(Error::NoEtag)), "{err:?}");
        assert!(server.received_requests().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn read_only_calendar_is_forbidden_not_an_auth_error() {
        let server = MockServer::start().await;
        Mock::given(method("PUT"))
            .respond_with(ResponseTemplate::new(403))
            .mount(&server)
            .await;
        let cur = current(&server, Some("\"e1\""));
        let err = client(&server)
            .save_op(Some(&cur), &retitle("Mine"), &ctx())
            .await
            .unwrap_err();
        assert!(matches!(err, SaveError::Dav(Error::Forbidden)), "{err:?}");
    }

    #[tokio::test]
    async fn delete_uses_if_match_and_conflict_returns_the_server_copy() {
        let server = MockServer::start().await;
        Mock::given(method("DELETE"))
            .and(header("if-match", "\"e1\""))
            .respond_with(ResponseTemplate::new(204))
            .expect(1)
            .mount(&server)
            .await;
        let cur = current(&server, Some("\"e1\""));
        let saved = client(&server)
            .save_op(Some(&cur), &SaveOp::Delete, &ctx())
            .await
            .unwrap();
        assert!(saved.fresh.is_none() && !saved.needs_reload);

        let server = MockServer::start().await;
        Mock::given(method("DELETE"))
            .respond_with(ResponseTemplate::new(412))
            .mount(&server)
            .await;
        serve_get(SIMPLE, "\"e5\"").mount(&server).await;
        let cur = current(&server, Some("\"e1\""));
        let err = client(&server)
            .save_op(Some(&cur), &SaveOp::Delete, &ctx())
            .await
            .unwrap_err();
        assert!(
            matches!(err, SaveError::Conflict { fresh: Some(_) }),
            "{err:?}"
        );
    }

    #[tokio::test]
    async fn create_then_read_back() {
        let server = MockServer::start().await;
        Mock::given(method("PUT"))
            .and(header("if-none-match", "*"))
            .respond_with(ResponseTemplate::new(201))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("ETag", "\"n1\"")
                    .set_body_string(SIMPLE),
            )
            .mount(&server)
            .await;
        let cal = Url::parse(&format!("{}/c/", server.uri())).unwrap();
        let event = NewEvent {
            summary: "New".into(),
            location: None,
            description: None,
            timing: Timing::AllDay {
                first: chrono::NaiveDate::from_ymd_opt(2026, 12, 20).unwrap(),
                last: chrono::NaiveDate::from_ymd_opt(2026, 12, 20).unwrap(),
            },
            travel: None,
            reminder: None,
        };
        let saved = client(&server)
            .save_op(
                None,
                &SaveOp::Create {
                    calendar: cal,
                    event,
                },
                &ctx(),
            )
            .await
            .unwrap();
        assert_eq!(saved.fresh.unwrap().etag.as_deref(), Some("\"n1\""));
    }
}
