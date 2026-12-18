//! TODO-4/5: the save flow for tasks. Same shape as `save.rs`: patch the
//! cached `.ics`, write it with `If-Match`, read the server's copy back, and
//! turn `412` into a conflict.

use dayflow_core::{NewTodo, TodoChange, TodoResource};
use dayflow_ical::{
    Document, EditError, WriteCtx, apply_todo_change, new_todo, parse_todo_resource,
};
use url::Url;

use crate::save::SaveCtx;
use crate::{CalDavClient, Error};

#[derive(Debug, Clone)]
pub enum TodoOp {
    /// Tick, retitle, move the due time, change the reminder.
    Edit(TodoChange),
    Delete,
    Create {
        calendar: Url,
        todo: NewTodo,
    },
}

#[derive(Debug, Clone)]
pub enum TodoSaveError {
    /// `412`: the task changed on the server. `fresh` is its copy (`None`: deleted there).
    Conflict {
        fresh: Option<Box<TodoResource>>,
    },
    Edit(EditError),
    Dav(Error),
}

impl std::fmt::Display for TodoSaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Conflict { .. } => f.write_str("the task changed on the server"),
            Self::Edit(e) => e.fmt(f),
            Self::Dav(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for TodoSaveError {}

impl From<Error> for TodoSaveError {
    fn from(e: Error) -> Self {
        Self::Dav(e)
    }
}

impl From<EditError> for TodoSaveError {
    fn from(e: EditError) -> Self {
        Self::Edit(e)
    }
}

/// What the server confirmed.
#[derive(Debug, Clone)]
pub struct TodoSaved {
    /// The server's copy; `None` after a delete. When the read-back failed it
    /// is what was sent, without an ETag (then `needs_reload`).
    pub fresh: Option<TodoResource>,
    pub needs_reload: bool,
}

#[derive(Debug, Clone)]
enum Request {
    Create { file_name: String, body: String },
    Update { etag: Option<String>, body: String },
    Delete { etag: Option<String> },
}

/// A patched, not yet sent operation.
#[derive(Debug, Clone)]
pub struct PreparedTodo {
    /// What the view shows while the request runs. `None` for deletes.
    pub after: Option<TodoResource>,
    /// Where the task lives now (`None` for a create).
    pub href: Option<Url>,
    pub calendar: Url,
    request: Request,
}

fn to_text(doc: &Document) -> Result<String, TodoSaveError> {
    String::from_utf8(doc.to_bytes())
        .map_err(|_| TodoSaveError::Edit(EditError::Invalid("the task is not valid UTF-8".into())))
}

fn parse_after(
    body: &str,
    calendar: &Url,
    href: &Url,
    etag: Option<String>,
) -> Option<TodoResource> {
    parse_todo_resource(body, calendar.clone(), href.clone(), etag)
        .ok()
        .flatten()
}

/// Patch the cached text for `op`. Pure (no network).
pub fn prepare_todo(
    current: Option<&TodoResource>,
    op: &TodoOp,
    ctx: &SaveCtx,
) -> Result<PreparedTodo, TodoSaveError> {
    let wctx = WriteCtx::from(*ctx);
    let existing = || current.ok_or(TodoSaveError::Edit(EditError::NoEvent));
    match op {
        TodoOp::Edit(change) => {
            let cur = existing()?;
            if change.is_empty() {
                return Err(EditError::Invalid("no changes to save".into()).into());
            }
            let mut doc = Document::parse(cur.raw.as_bytes())
                .map_err(|e| TodoSaveError::Edit(EditError::Invalid(e.to_string())))?;
            apply_todo_change(&mut doc, change, &wctx)?;
            let body = to_text(&doc)?;
            Ok(PreparedTodo {
                after: parse_after(&body, &cur.calendar, &cur.href, cur.etag.clone()),
                href: Some(cur.href.clone()),
                calendar: cur.calendar.clone(),
                request: Request::Update {
                    etag: cur.etag.clone(),
                    body,
                },
            })
        }
        TodoOp::Delete => {
            let cur = existing()?;
            Ok(PreparedTodo {
                after: None,
                href: Some(cur.href.clone()),
                calendar: cur.calendar.clone(),
                request: Request::Delete {
                    etag: cur.etag.clone(),
                },
            })
        }
        TodoOp::Create { calendar, todo } => {
            let new = new_todo(todo, &wctx);
            let mut base = calendar.clone();
            if !base.path().ends_with('/') {
                base.set_path(&format!("{}/", base.path()));
            }
            let href = base.join(&new.file_name).ok();
            Ok(PreparedTodo {
                after: href
                    .as_ref()
                    .and_then(|h| parse_after(&new.body, calendar, h, None)),
                href: None,
                calendar: calendar.clone(),
                request: Request::Create {
                    file_name: new.file_name,
                    body: new.body,
                },
            })
        }
    }
}

impl PreparedTodo {
    /// The href the optimistic view shows.
    pub fn after_href(&self) -> Option<&Url> {
        self.after.as_ref().map(|a| &a.href)
    }
}

impl CalDavClient {
    /// Send a prepared task operation.
    pub async fn save_todo(&self, p: &PreparedTodo) -> Result<TodoSaved, TodoSaveError> {
        let calendar = &p.calendar;
        match &p.request {
            Request::Create { file_name, body } => {
                let ok = self.create(calendar, file_name, body).await?;
                Ok(self
                    .read_back_todo(calendar, &ok.href, p.after.as_ref())
                    .await)
            }
            Request::Update { etag, body } => {
                let href = p.href.as_ref().ok_or(Error::NoEtag)?;
                match self.update(href, etag.as_deref(), body).await {
                    Ok(ok) => Ok(self
                        .read_back_todo(calendar, &ok.href, p.after.as_ref())
                        .await),
                    Err(Error::Conflict) => Err(self.todo_conflict(calendar, href).await),
                    Err(e) => Err(e.into()),
                }
            }
            Request::Delete { etag } => {
                let href = p.href.as_ref().ok_or(Error::NoEtag)?;
                match self.delete(href, etag.as_deref()).await {
                    Ok(()) => Ok(TodoSaved {
                        fresh: None,
                        needs_reload: false,
                    }),
                    Err(Error::Conflict) => Err(self.todo_conflict(calendar, href).await),
                    Err(e) => Err(e.into()),
                }
            }
        }
    }

    /// Patch + send. A cached copy without an ETag is read from the server
    /// first (never an unconditional write).
    pub async fn save_todo_op(
        &self,
        current: Option<&TodoResource>,
        op: &TodoOp,
        ctx: &SaveCtx,
    ) -> Result<TodoSaved, TodoSaveError> {
        let refreshed;
        let current = match current {
            Some(c) if c.etag.as_deref().is_none_or(|e| e.trim().is_empty()) => {
                let f = self.get(&c.href).await?;
                refreshed =
                    parse_todo_resource(&f.body, c.calendar.clone(), c.href.clone(), f.etag)
                        .ok()
                        .flatten()
                        .ok_or_else(|| {
                            TodoSaveError::Dav(Error::NotCalDav(
                                "unusable task on the server".into(),
                            ))
                        })?;
                Some(&refreshed)
            }
            other => other,
        };
        let prepared = prepare_todo(current, op, ctx)?;
        self.save_todo(&prepared).await
    }

    async fn read_back_todo(
        &self,
        calendar: &Url,
        href: &Url,
        fallback: Option<&TodoResource>,
    ) -> TodoSaved {
        let fetched = match self.get(href).await {
            Ok(f) => parse_todo_resource(&f.body, calendar.clone(), href.clone(), f.etag)
                .ok()
                .flatten(),
            Err(_) => None,
        };
        match fetched {
            Some(fresh) => TodoSaved {
                fresh: Some(fresh),
                needs_reload: false,
            },
            None => TodoSaved {
                fresh: fallback.map(|a| TodoResource {
                    etag: None,
                    ..a.clone()
                }),
                needs_reload: true,
            },
        }
    }

    async fn todo_conflict(&self, calendar: &Url, href: &Url) -> TodoSaveError {
        match self.get(href).await {
            Ok(f) => match parse_todo_resource(&f.body, calendar.clone(), href.clone(), f.etag) {
                Ok(Some(fresh)) => TodoSaveError::Conflict {
                    fresh: Some(Box::new(fresh)),
                },
                _ => TodoSaveError::Dav(Error::NotCalDav("unusable task on the server".into())),
            },
            Err(Error::NotFound { .. }) => TodoSaveError::Conflict { fresh: None },
            Err(e) => TodoSaveError::Dav(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};
    use chrono_tz::Asia::Ho_Chi_Minh;
    use dayflow_core::TodoDue;
    use wiremock::matchers::{header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::Credentials;

    const TIMED: &str = include_str!("../../dayflow-ical/tests/fixtures/todo-timed.ics");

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

    fn current(server: &MockServer, etag: Option<&str>) -> TodoResource {
        let cal = Url::parse(&format!("{}/c/", server.uri())).unwrap();
        parse_todo_resource(
            TIMED,
            cal.clone(),
            cal.join("t.ics").unwrap(),
            etag.map(str::to_owned),
        )
        .unwrap()
        .unwrap()
    }

    fn tick() -> TodoOp {
        TodoOp::Edit(TodoChange {
            done: Some(true),
            ..Default::default()
        })
    }

    #[tokio::test]
    async fn prepare_tick_builds_after_from_the_body_it_sends() {
        let server = MockServer::start().await;
        let cur = current(&server, Some("\"e1\""));
        let p = prepare_todo(Some(&cur), &tick(), &ctx()).unwrap();
        let after = p.after.expect("after");
        assert!(after.data.is_done());
        assert_eq!(after.etag.as_deref(), Some("\"e1\""));
        assert_eq!(after.href, cur.href);
        assert!(after.raw.contains("X-APPLE-SORT-ORDER:1"));
    }

    #[tokio::test]
    async fn prepare_rejects_empty_and_missing() {
        let server = MockServer::start().await;
        let cur = current(&server, Some("\"e1\""));
        assert!(prepare_todo(Some(&cur), &TodoOp::Edit(TodoChange::default()), &ctx()).is_err());
        assert!(prepare_todo(None, &tick(), &ctx()).is_err());
    }

    #[tokio::test]
    async fn tick_puts_with_if_match_and_reads_back() {
        let server = MockServer::start().await;
        Mock::given(method("PUT"))
            .and(path("/c/t.ics"))
            .and(header("If-Match", "\"e1\""))
            .respond_with(ResponseTemplate::new(204).insert_header("ETag", "\"e2\""))
            .expect(1)
            .mount(&server)
            .await;
        let done = TIMED.replace("STATUS:NEEDS-ACTION", "STATUS:COMPLETED");
        Mock::given(method("REPORT"))
            .and(path("/c/"))
            .respond_with(crate::xml::Multiget::new(&done, "\"e2\""))
            .mount(&server)
            .await;
        let cur = current(&server, Some("\"e1\""));
        let saved = client(&server)
            .save_todo_op(Some(&cur), &tick(), &ctx())
            .await
            .unwrap();
        let fresh = saved.fresh.expect("fresh");
        assert!(fresh.data.is_done());
        assert_eq!(fresh.etag.as_deref(), Some("\"e2\""));
        assert!(!saved.needs_reload);
    }

    #[tokio::test]
    async fn precondition_failed_is_a_conflict_with_the_servers_copy() {
        let server = MockServer::start().await;
        Mock::given(method("PUT"))
            .respond_with(ResponseTemplate::new(412))
            .mount(&server)
            .await;
        Mock::given(method("REPORT"))
            .and(path("/c/"))
            .respond_with(crate::xml::Multiget::new(
                &TIMED.replace("Read a book", "Changed elsewhere"),
                "\"e9\"",
            ))
            .mount(&server)
            .await;
        let cur = current(&server, Some("\"e1\""));
        let err = client(&server)
            .save_todo_op(Some(&cur), &tick(), &ctx())
            .await
            .unwrap_err();
        match err {
            TodoSaveError::Conflict { fresh: Some(f) } => {
                assert_eq!(f.data.summary, "Changed elsewhere");
            }
            other => panic!("{other:?}"),
        }
    }

    #[tokio::test]
    async fn create_uses_if_none_match_and_delete_if_match() {
        let server = MockServer::start().await;
        Mock::given(method("PUT"))
            .and(header("If-None-Match", "*"))
            .respond_with(ResponseTemplate::new(201).insert_header("ETag", "\"n1\""))
            .expect(1)
            .mount(&server)
            .await;

        Mock::given(method("DELETE"))
            .and(header("If-Match", "\"e1\""))
            .respond_with(ResponseTemplate::new(204))
            .expect(1)
            .mount(&server)
            .await;
        let cal = Url::parse(&format!("{}/c/", server.uri())).unwrap();
        let op = TodoOp::Create {
            calendar: cal,
            todo: NewTodo {
                summary: "New".into(),
                description: None,
                due: TodoDue::Date(chrono::NaiveDate::from_ymd_opt(2026, 12, 20).unwrap()),
                reminder: None,
            },
        };
        let saved = client(&server)
            .save_todo_op(None, &op, &ctx())
            .await
            .unwrap();
        assert!(saved.needs_reload, "read-back failed, what we sent is kept");
        assert_eq!(saved.fresh.unwrap().data.summary, "New");

        let cur = current(&server, Some("\"e1\""));
        let del = client(&server)
            .save_todo_op(Some(&cur), &TodoOp::Delete, &ctx())
            .await
            .unwrap();
        assert!(del.fresh.is_none());
    }
}
