//! DAV-4: `PUT`, `DELETE`, read (multiget) and `MOVE` of single resources.
//!
//! Every `PUT`/`DELETE`/`MOVE` carries `If-Match` (or `If-None-Match: *` for
//! a create). A resource without an ETag is refused ([`Error::NoEtag`]); there
//! is no unconditional write anywhere in this client.

use url::Url;

use crate::{CalDavClient, Error, Result, xml};

/// Result of a successful `PUT` / `MOVE`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteOk {
    pub href: Url,
    /// The server may not send an `ETag` with the response (then `GET` it).
    pub etag: Option<String>,
}

/// Result of [`CalDavClient::get`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fetched {
    pub body: String,
    pub etag: Option<String>,
}

fn require_etag(etag: Option<&str>) -> Result<&str> {
    etag.map(str::trim)
        .filter(|e| !e.is_empty())
        .ok_or(Error::NoEtag)
}

/// File names come from UIDs; anything that could leave the collection is refused.
fn check_file_name(name: &str) -> Result<()> {
    let ok = !name.is_empty()
        && name != "."
        && name != ".."
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
    if ok {
        Ok(())
    } else {
        Err(Error::Rejected { status: 400 })
    }
}

fn collection(url: &Url) -> Url {
    let mut c = url.clone();
    if !c.path().ends_with('/') {
        c.set_path(&format!("{}/", c.path()));
    }
    c
}

impl CalDavClient {
    /// Create a new resource; fails with [`Error::Conflict`] when the file name is taken.
    pub async fn create(&self, calendar: &Url, file_name: &str, body: &str) -> Result<WriteOk> {
        check_file_name(file_name)?;
        let href = collection(calendar).join(file_name)?;
        let r = self
            .send_write(
                "PUT",
                &href,
                &[("If-None-Match", "*".to_owned())],
                Some(body.to_owned()),
            )
            .await?;
        Ok(WriteOk { href, etag: r.etag })
    }

    /// Replace a resource, only if it still has `etag`.
    pub async fn update(&self, href: &Url, etag: Option<&str>, body: &str) -> Result<WriteOk> {
        let etag = require_etag(etag)?;
        let r = self
            .send_write(
                "PUT",
                href,
                &[("If-Match", etag.to_owned())],
                Some(body.to_owned()),
            )
            .await?;
        Ok(WriteOk {
            href: href.clone(),
            etag: r.etag,
        })
    }

    /// Delete a resource, only if it still has `etag`. A resource that is
    /// already gone (`404`) counts as deleted.
    pub async fn delete(&self, href: &Url, etag: Option<&str>) -> Result<()> {
        let etag = require_etag(etag)?;
        match self
            .send_write("DELETE", href, &[("If-Match", etag.to_owned())], None)
            .await
        {
            Ok(_) | Err(Error::NotFound { .. }) => Ok(()),
            Err(e) => Err(e),
        }
    }

    /// Read one resource (body + ETag). Missing is [`Error::NotFound`].
    ///
    /// Sent as a `calendar-multiget` `REPORT` on the parent collection, not a
    /// `GET`: a caching proxy in front of the server can answer a `GET` with
    /// an old copy (old body, old ETag), and every later `If-Match` then fails
    /// with `412` (seen on the owner's server). `REPORT` is never cached.
    pub async fn get(&self, href: &Url) -> Result<Fetched> {
        let parent = href
            .join("./")
            .map_err(|_| Error::Rejected { status: 400 })?;
        let resp = self
            .send_dav("REPORT", &parent, 1, &xml::multiget_body(href.path()))
            .await?;
        for r in xml::parse_multistatus(&resp.body)? {
            let same = resp
                .url
                .join(&r.href)
                .is_ok_and(|u| u.path() == href.path());
            if let (true, Some(body)) = (same, r.calendar_data) {
                tracing::debug!(
                    url = %dayflow_core::redact_url(href),
                    etag = r.etag.as_deref().unwrap_or("-"),
                    "read one"
                );
                return Ok(Fetched { body, etag: r.etag });
            }
        }
        Err(Error::not_found(href))
    }

    /// Move a resource to another calendar (`MOVE`, `Overwrite: F`).
    ///
    /// Radicale 3.9.3 ignores `If-Match` on `MOVE` (verified in
    /// `tests/radicale.rs`), so the ETag is also checked with a `GET` first.
    /// A change between the check and the `MOVE` only relocates the newer
    /// version; it cannot overwrite anything.
    pub async fn move_to(
        &self,
        href: &Url,
        etag: Option<&str>,
        dest_calendar: &Url,
    ) -> Result<WriteOk> {
        let etag = require_etag(etag)?;
        let name = href
            .path_segments()
            .and_then(|mut s| s.next_back())
            .filter(|n| !n.is_empty())
            .ok_or(Error::Rejected { status: 400 })?;
        let dest = collection(dest_calendar).join(name)?;

        let current = self.get(href).await?;
        if current.etag.as_deref().map(str::trim) != Some(etag) {
            return Err(Error::Conflict);
        }
        let r = match self
            .send_write(
                "MOVE",
                href,
                &[
                    ("Destination", dest.to_string()),
                    ("Overwrite", "F".to_owned()),
                    ("If-Match", etag.to_owned()),
                ],
                None,
            )
            .await
        {
            Ok(r) => r,
            // The ETag matched above, so 412 here means the destination
            // already has a file with this name.
            Err(Error::Conflict) => return Err(Error::Rejected { status: 412 }),
            // DE010: behind a reverse proxy Radicale answers 502 to every
            // MOVE (its `Host` differs from the `Destination` host); other
            // servers answer 405/501. Copy + delete works everywhere.
            Err(Error::Server { .. })
            | Err(Error::Rejected {
                status: 400 | 405 | 501,
            }) => {
                return self
                    .copy_then_delete(href, etag, &current.body, dest_calendar, name)
                    .await;
            }
            Err(e) => return Err(e),
        };
        Ok(WriteOk {
            href: dest,
            etag: r.etag,
        })
    }

    /// `MOVE` fallback: `PUT` into the destination (`If-None-Match: *`), then
    /// `DELETE` the source (`If-Match`). If the delete fails the new copy is
    /// removed again (best effort), so a failure never leaves a duplicate.
    async fn copy_then_delete(
        &self,
        href: &Url,
        etag: &str,
        body: &str,
        dest_calendar: &Url,
        name: &str,
    ) -> Result<WriteOk> {
        tracing::warn!("MOVE refused by the server; falling back to PUT + DELETE");
        let copy = match self.create(dest_calendar, name, body).await {
            Ok(c) => c,
            Err(Error::Conflict) => return Err(Error::Rejected { status: 412 }),
            Err(e) => return Err(e),
        };
        if let Err(e) = self.delete(href, Some(etag)).await {
            let undo_etag = match copy.etag.clone() {
                Some(t) => Some(t),
                None => self.get(&copy.href).await.ok().and_then(|f| f.etag),
            };
            if let Err(u) = self.delete(&copy.href, undo_etag.as_deref()).await {
                tracing::error!("could not undo the copy after a failed move: {u}");
            }
            return Err(e);
        }
        Ok(copy)
    }
}

#[cfg(test)]
mod tests {
    use wiremock::matchers::{
        body_string, body_string_contains, header, header_exists, method, path,
    };
    use wiremock::{Mock, MockServer, Request, ResponseTemplate};

    use super::*;
    use crate::{Credentials, ErrorKind};

    fn client(server: &MockServer) -> CalDavClient {
        CalDavClient::new(
            Url::parse(&server.uri()).expect("url"),
            Credentials {
                username: "alice".into(),
                password: "hunter2".into(),
            },
        )
        .expect("client")
    }

    fn url(server: &MockServer, p: &str) -> Url {
        Url::parse(&format!("{}{p}", server.uri())).expect("url")
    }

    const BODY: &str = "BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n";

    /// One row of the status table: what a write maps to.
    async fn put_status(code: u16) -> Result<WriteOk> {
        let server = MockServer::start().await;
        Mock::given(method("PUT"))
            .respond_with(ResponseTemplate::new(code))
            .mount(&server)
            .await;
        client(&server)
            .update(&url(&server, "/c/e.ics"), Some("\"e1\""), BODY)
            .await
    }

    async fn delete_status(code: u16) -> Result<()> {
        let server = MockServer::start().await;
        Mock::given(method("DELETE"))
            .respond_with(ResponseTemplate::new(code))
            .mount(&server)
            .await;
        client(&server)
            .delete(&url(&server, "/c/e.ics"), Some("\"e1\""))
            .await
    }

    #[tokio::test]
    async fn put_status_table() {
        for code in [200, 201, 204] {
            assert!(put_status(code).await.is_ok(), "{code}");
        }
        assert!(matches!(put_status(401).await, Err(Error::Unauthorized)));
        assert!(matches!(put_status(403).await, Err(Error::Forbidden)));
        assert!(matches!(put_status(404).await, Err(Error::NotFound { .. })));
        assert!(matches!(put_status(412).await, Err(Error::Conflict)));
        for code in [400, 409, 415, 422] {
            assert!(
                matches!(put_status(code).await, Err(Error::Rejected { status }) if status == code),
                "{code}"
            );
        }
        for code in [500, 502, 503] {
            assert!(
                matches!(put_status(code).await, Err(Error::Server { status }) if status == code),
                "{code}"
            );
        }
    }

    #[tokio::test]
    async fn delete_status_table() {
        for code in [200, 204] {
            assert!(delete_status(code).await.is_ok(), "{code}");
        }
        // Already gone counts as deleted.
        assert!(delete_status(404).await.is_ok());
        assert!(matches!(delete_status(401).await, Err(Error::Unauthorized)));
        assert!(matches!(delete_status(403).await, Err(Error::Forbidden)));
        assert!(matches!(delete_status(412).await, Err(Error::Conflict)));
        for code in [400, 409, 415, 422] {
            assert!(
                matches!(delete_status(code).await, Err(Error::Rejected { status }) if status == code),
                "{code}"
            );
        }
        assert!(matches!(
            delete_status(503).await,
            Err(Error::Server { status: 503 })
        ));
    }

    #[tokio::test]
    async fn forbidden_write_is_not_an_auth_failure() {
        let e = put_status(403).await.expect_err("403");
        assert_eq!(e.kind(), ErrorKind::Rejected);
        let e = put_status(401).await.expect_err("401");
        assert_eq!(e.kind(), ErrorKind::Auth);
        let e = put_status(412).await.expect_err("412");
        assert_eq!(e.kind(), ErrorKind::Conflict);
    }

    #[tokio::test]
    async fn update_sends_if_match_body_and_content_type() {
        let server = MockServer::start().await;
        Mock::given(method("PUT"))
            .and(path("/c/e.ics"))
            .and(header("if-match", "\"e1\""))
            .and(header("content-type", "text/calendar; charset=utf-8"))
            .and(body_string(BODY))
            .respond_with(ResponseTemplate::new(204).insert_header("ETag", "\"e2\""))
            .expect(1)
            .mount(&server)
            .await;
        let ok = client(&server)
            .update(&url(&server, "/c/e.ics"), Some("\"e1\""), BODY)
            .await
            .expect("ok");
        assert_eq!(ok.etag.as_deref(), Some("\"e2\""));
        // No `Depth` header on writes.
        let reqs = server.received_requests().await.expect("recorded");
        assert!(reqs.iter().all(|r| !r.headers.contains_key("depth")));
    }

    #[tokio::test]
    async fn create_uses_if_none_match_star() {
        let server = MockServer::start().await;
        Mock::given(method("PUT"))
            .and(path("/c/NEW-1.ics"))
            .and(header("if-none-match", "*"))
            .respond_with(ResponseTemplate::new(201))
            .expect(1)
            .mount(&server)
            .await;
        let ok = client(&server)
            .create(&url(&server, "/c"), "NEW-1.ics", BODY)
            .await
            .expect("ok");
        assert_eq!(ok.href.path(), "/c/NEW-1.ics");
        assert_eq!(ok.etag, None);
    }

    #[tokio::test]
    async fn create_on_existing_name_is_a_conflict() {
        let server = MockServer::start().await;
        Mock::given(method("PUT"))
            .respond_with(ResponseTemplate::new(412))
            .mount(&server)
            .await;
        let e = client(&server)
            .create(&url(&server, "/c/"), "A.ics", BODY)
            .await
            .expect_err("412");
        assert!(matches!(e, Error::Conflict));
    }

    #[tokio::test]
    async fn file_names_cannot_escape_the_collection() {
        let server = MockServer::start().await;
        let c = client(&server);
        for bad in [
            "", "..", "../x.ics", "a/b.ics", "a b.ics", "a?b.ics", "é.ics",
        ] {
            let e = c
                .create(&url(&server, "/c/"), bad, BODY)
                .await
                .expect_err(bad);
            assert!(matches!(e, Error::Rejected { status: 400 }), "{bad}: {e}");
        }
        assert!(server.received_requests().await.expect("rec").is_empty());
    }

    #[tokio::test]
    async fn writes_without_etag_are_refused_without_sending() {
        let server = MockServer::start().await;
        let c = client(&server);
        let href = url(&server, "/c/e.ics");
        for etag in [None, Some(""), Some("  ")] {
            assert!(matches!(
                c.update(&href, etag, BODY).await,
                Err(Error::NoEtag)
            ));
            assert!(matches!(c.delete(&href, etag).await, Err(Error::NoEtag)));
            assert!(matches!(
                c.move_to(&href, etag, &url(&server, "/d/")).await,
                Err(Error::NoEtag)
            ));
        }
        assert!(server.received_requests().await.expect("rec").is_empty());
    }

    #[tokio::test]
    async fn redirect_keeps_if_match_and_body() {
        let server = MockServer::start().await;
        Mock::given(method("PUT"))
            .and(path("/old/e.ics"))
            .respond_with(ResponseTemplate::new(308).insert_header("Location", "/new/e.ics"))
            .mount(&server)
            .await;
        Mock::given(method("PUT"))
            .and(path("/new/e.ics"))
            .and(header("if-match", "\"e1\""))
            .and(header_exists("authorization"))
            .and(body_string(BODY))
            .respond_with(ResponseTemplate::new(204))
            .expect(1)
            .mount(&server)
            .await;
        client(&server)
            .update(&url(&server, "/old/e.ics"), Some("\"e1\""), BODY)
            .await
            .expect("followed");
    }

    #[tokio::test]
    async fn redirect_to_other_origin_is_refused_on_write() {
        let server = MockServer::start().await;
        Mock::given(method("PUT"))
            .respond_with(
                ResponseTemplate::new(307).insert_header("Location", "http://localhost:1/x"),
            )
            .mount(&server)
            .await;
        let e = client(&server)
            .update(&url(&server, "/c/e.ics"), Some("\"e1\""), BODY)
            .await
            .expect_err("redirect");
        assert!(matches!(e, Error::Redirect(_)), "{e}");
    }

    #[tokio::test]
    async fn url_on_another_server_is_never_contacted() {
        let server = MockServer::start().await;
        let other = Url::parse("https://other.example.invalid/c/e.ics").expect("url");
        let e = client(&server)
            .update(&other, Some("\"e1\""), BODY)
            .await
            .expect_err("foreign");
        assert!(matches!(e, Error::NotCalDav(_)), "{e}");
    }

    #[tokio::test]
    async fn get_returns_body_and_etag_and_maps_404() {
        let server = MockServer::start().await;
        Mock::given(method("REPORT"))
            .and(path("/c/"))
            .and(body_string_contains("/c/e.ics"))
            .respond_with(crate::xml::Multiget::new(BODY, "\"e9\""))
            .mount(&server)
            .await;
        Mock::given(method("REPORT"))
            .and(path("/c/"))
            .and(body_string_contains("/c/missing.ics"))
            .respond_with(ResponseTemplate::new(207).set_body_string(
                r#"<d:multistatus xmlns:d="DAV:"><d:response><d:href>/c/missing.ics</d:href><d:status>HTTP/1.1 404 Not Found</d:status></d:response></d:multistatus>"#,
            ))
            .mount(&server)
            .await;
        let c = client(&server);
        let f = c.get(&url(&server, "/c/e.ics")).await.expect("get");
        assert_eq!((f.body.as_str(), f.etag.as_deref()), (BODY, Some("\"e9\"")));
        let e = c
            .get(&url(&server, "/c/missing.ics"))
            .await
            .expect_err("404");
        assert!(matches!(e, Error::NotFound { .. }));
    }

    /// DE010: a proxy-fronted Radicale answers 502 to MOVE.
    #[tokio::test]
    async fn move_falls_back_to_put_and_delete_when_move_is_refused() {
        let server = MockServer::start().await;
        Mock::given(method("REPORT"))
            .and(path("/a/"))
            .respond_with(crate::xml::Multiget::new(BODY, "\"e1\""))
            .mount(&server)
            .await;
        Mock::given(method("MOVE"))
            .respond_with(ResponseTemplate::new(502))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("PUT"))
            .and(path("/b/e.ics"))
            .and(header("if-none-match", "*"))
            .and(body_string(BODY))
            .respond_with(ResponseTemplate::new(201).insert_header("ETag", "\"n1\""))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("DELETE"))
            .and(path("/a/e.ics"))
            .and(header("if-match", "\"e1\""))
            .respond_with(ResponseTemplate::new(204))
            .expect(1)
            .mount(&server)
            .await;
        let ok = client(&server)
            .move_to(
                &url(&server, "/a/e.ics"),
                Some("\"e1\""),
                &url(&server, "/b/"),
            )
            .await
            .expect("moved");
        assert_eq!(ok.href.path(), "/b/e.ics");
        assert_eq!(ok.etag.as_deref(), Some("\"n1\""));
    }

    #[tokio::test]
    async fn failed_delete_after_fallback_copy_removes_the_copy() {
        let server = MockServer::start().await;
        Mock::given(method("REPORT"))
            .and(path("/a/"))
            .respond_with(crate::xml::Multiget::new(BODY, "\"e1\""))
            .mount(&server)
            .await;
        Mock::given(method("MOVE"))
            .respond_with(ResponseTemplate::new(502))
            .mount(&server)
            .await;
        Mock::given(method("PUT"))
            .and(path("/b/e.ics"))
            .respond_with(ResponseTemplate::new(201).insert_header("ETag", "\"n1\""))
            .mount(&server)
            .await;
        Mock::given(method("DELETE"))
            .and(path("/a/e.ics"))
            .respond_with(ResponseTemplate::new(412))
            .mount(&server)
            .await;
        Mock::given(method("DELETE"))
            .and(path("/b/e.ics"))
            .and(header("if-match", "\"n1\""))
            .respond_with(ResponseTemplate::new(204))
            .expect(1)
            .mount(&server)
            .await;
        let e = client(&server)
            .move_to(
                &url(&server, "/a/e.ics"),
                Some("\"e1\""),
                &url(&server, "/b/"),
            )
            .await
            .expect_err("conflict");
        assert!(matches!(e, Error::Conflict), "{e}");
    }

    #[tokio::test]
    async fn move_checks_etag_first_then_sends_headers() {
        let server = MockServer::start().await;
        Mock::given(method("REPORT"))
            .and(path("/a/"))
            .respond_with(crate::xml::Multiget::new(BODY, "\"e1\""))
            .mount(&server)
            .await;
        Mock::given(method("MOVE"))
            .and(path("/a/e.ics"))
            .and(header("if-match", "\"e1\""))
            .and(header("overwrite", "F"))
            .and(move |r: &Request| {
                r.headers
                    .get("destination")
                    .and_then(|v| v.to_str().ok())
                    .is_some_and(|d| d.ends_with("/b/e.ics"))
            })
            .respond_with(ResponseTemplate::new(201))
            .expect(1)
            .mount(&server)
            .await;
        let ok = client(&server)
            .move_to(
                &url(&server, "/a/e.ics"),
                Some("\"e1\""),
                &url(&server, "/b"),
            )
            .await
            .expect("moved");
        assert_eq!(ok.href.path(), "/b/e.ics");
    }

    #[tokio::test]
    async fn move_with_stale_etag_is_a_conflict_and_sends_no_move() {
        let server = MockServer::start().await;
        Mock::given(method("REPORT"))
            .respond_with(crate::xml::Multiget::new(BODY, "\"newer\""))
            .mount(&server)
            .await;
        Mock::given(method("MOVE"))
            .respond_with(ResponseTemplate::new(201))
            .expect(0)
            .mount(&server)
            .await;
        let e = client(&server)
            .move_to(
                &url(&server, "/a/e.ics"),
                Some("\"e1\""),
                &url(&server, "/b/"),
            )
            .await
            .expect_err("stale");
        assert!(matches!(e, Error::Conflict));
    }

    #[tokio::test]
    async fn move_412_means_destination_exists_not_a_conflict() {
        let server = MockServer::start().await;
        Mock::given(method("REPORT"))
            .respond_with(crate::xml::Multiget::new(BODY, "\"e1\""))
            .mount(&server)
            .await;
        Mock::given(method("MOVE"))
            .respond_with(ResponseTemplate::new(412))
            .mount(&server)
            .await;
        let e = client(&server)
            .move_to(
                &url(&server, "/a/e.ics"),
                Some("\"e1\""),
                &url(&server, "/b/"),
            )
            .await
            .expect_err("412");
        assert!(matches!(e, Error::Rejected { status: 412 }));
    }
}
