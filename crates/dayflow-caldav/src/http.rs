//! HTTP plumbing: auth, manual same-origin redirects and status checks.

use reqwest::{Method, StatusCode, header};
use url::Url;

use crate::{CalDavClient, Error, Result};

const MAX_REDIRECTS: u8 = 5;

/// A successful (207) response. `url` is the final URL after redirects; every
/// `href` in the body must be resolved against it.
#[derive(Debug)]
pub(crate) struct Multistatus {
    pub url: Url,
    pub body: String,
}

pub(crate) fn is_local_host(url: &Url) -> bool {
    match url.host() {
        Some(url::Host::Domain(d)) => d.eq_ignore_ascii_case("localhost"),
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    }
}

/// HTTPS only, except for loopback hosts (local Radicale in tests).
pub(crate) fn check_secure(url: &Url) -> Result<()> {
    match url.scheme() {
        "https" => Ok(()),
        "http" if is_local_host(url) => Ok(()),
        _ => Err(Error::InsecureUrl),
    }
}

/// Final non-redirect response plus the URL it came from.
pub(crate) struct Followed {
    pub resp: reqwest::Response,
    pub url: Url,
}

/// Result of a write-side request (`PUT`, `DELETE`, `MOVE`).
#[derive(Debug)]
pub(crate) struct WriteResponse {
    pub etag: Option<String>,
}

impl CalDavClient {
    /// Sends `method url` (decorated by `decorate`) and follows redirects by
    /// hand: at most 5, same origin only, scheme unchanged, so the method,
    /// body, auth and precondition headers survive them.
    async fn send_following_redirects(
        &self,
        method: &Method,
        url: &Url,
        decorate: impl Fn(reqwest::RequestBuilder) -> reqwest::RequestBuilder,
    ) -> Result<Followed> {
        let mut current = url.clone();
        for _ in 0..=MAX_REDIRECTS {
            check_secure(&current)?;
            let resp = decorate(self.request(method.clone(), current.clone()))
                .send()
                .await
                .map_err(Error::from_reqwest)?;
            let status = resp.status();
            if matches!(status.as_u16(), 301 | 302 | 307 | 308) {
                let location = resp
                    .headers()
                    .get(header::LOCATION)
                    .and_then(|v| v.to_str().ok())
                    .ok_or_else(|| Error::Redirect("redirect without Location".into()))?;
                let next = current.join(location)?;
                // Report a downgrade as a redirect problem, not as InsecureUrl.
                if next.scheme() != current.scheme() {
                    return Err(Error::Redirect("redirect changes the URL scheme".into()));
                }
                if next.origin() != self.base_url.origin() {
                    return Err(Error::Redirect(format!(
                        "redirect to another origin ({})",
                        next.host_str().unwrap_or("?")
                    )));
                }
                current = next;
                continue;
            }
            return Ok(Followed { resp, url: current });
        }
        Err(Error::Redirect(format!(
            "more than {MAX_REDIRECTS} redirects"
        )))
    }

    /// Sends a WebDAV request and expects `207 Multi-Status`.
    pub(crate) async fn send_dav(
        &self,
        method: &'static str,
        url: &Url,
        depth: u8,
        body: &str,
    ) -> Result<Multistatus> {
        let method = Method::from_bytes(method.as_bytes()).expect("valid HTTP method token");
        let Followed { resp, url: current } = self
            .send_following_redirects(&method, url, |r| {
                r.header("Depth", depth.to_string())
                    .header(header::CONTENT_TYPE, "application/xml; charset=utf-8")
                    .body(body.to_owned())
            })
            .await?;
        let status = resp.status();
        match status {
            StatusCode::MULTI_STATUS => Ok(Multistatus {
                url: current,
                body: resp.text().await.map_err(Error::from_reqwest)?,
            }),
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(Error::Unauthorized),
            StatusCode::NOT_FOUND => Err(Error::not_found(&current)),
            s if s.is_client_error() || s.is_server_error() => {
                Err(Error::Server { status: s.as_u16() })
            }
            s => Err(Error::NotCalDav(format!(
                "expected 207 Multi-Status, got {}",
                s.as_u16()
            ))),
        }
    }

    /// Sends a write-side request. Unlike [`send_dav`](Self::send_dav) it sends
    /// no `Depth`, accepts `200/201/204`, and maps statuses for writing:
    /// `403` is "read-only" (not a wrong password), `412` is a conflict.
    ///
    /// Only the method and the final status are logged, never the body.
    pub(crate) async fn send_write(
        &self,
        method: &'static str,
        url: &Url,
        headers: &[(&'static str, String)],
        body: Option<String>,
    ) -> Result<WriteResponse> {
        if url.origin() != self.base_url.origin() {
            return Err(Error::NotCalDav(
                "URL is not on the configured server".into(),
            ));
        }
        let m = Method::from_bytes(method.as_bytes()).expect("valid HTTP method token");
        let Followed { resp, url: current } = self
            .send_following_redirects(&m, url, |mut r| {
                for (k, v) in headers {
                    r = r.header(*k, v);
                }
                if let Some(b) = &body {
                    r = r
                        .header(header::CONTENT_TYPE, "text/calendar; charset=utf-8")
                        .body(b.clone());
                }
                r
            })
            .await?;
        let status = resp.status();
        // ETags are opaque version tags, not secrets; they make 412s traceable.
        let if_match = headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("If-Match"))
            .map_or("-", |(_, v)| v.as_str());
        let new_etag = resp
            .headers()
            .get(header::ETAG)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("-");
        tracing::debug!(
            method,
            url = %dayflow_core::redact_url(&current),
            status = status.as_u16(),
            if_match,
            etag = new_etag,
            "write request"
        );
        match status.as_u16() {
            200 | 201 | 204 => {
                let etag = resp
                    .headers()
                    .get(header::ETAG)
                    .and_then(|v| v.to_str().ok())
                    .map(str::to_owned);
                Ok(WriteResponse { etag })
            }
            401 => Err(Error::Unauthorized),
            403 => Err(Error::Forbidden),
            404 => Err(Error::not_found(&current)),
            412 => Err(Error::Conflict),
            s if (500..600).contains(&s) => Err(Error::Server { status: s }),
            s => Err(Error::Rejected { status: s }),
        }
    }
}

#[cfg(test)]
mod tests {
    use wiremock::matchers::{header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::Credentials;

    fn client(server: &MockServer) -> CalDavClient {
        CalDavClient::new(
            Url::parse(&server.uri()).unwrap(),
            Credentials {
                username: "alice".into(),
                password: "hunter2".into(),
            },
        )
        .unwrap()
    }

    // base64("alice:hunter2")
    const AUTH: &str = "Basic YWxpY2U6aHVudGVyMg==";

    #[test]
    fn https_only_except_loopback() {
        let c = |u: &str| check_secure(&Url::parse(u).unwrap());
        assert!(c("https://cal.example.com/").is_ok());
        assert!(c("http://127.0.0.1:5232/").is_ok());
        assert!(c("http://localhost/").is_ok());
        assert!(c("http://[::1]/").is_ok());
        assert!(matches!(
            c("http://cal.example.com/"),
            Err(Error::InsecureUrl)
        ));
        assert!(matches!(c("ftp://127.0.0.1/"), Err(Error::InsecureUrl)));
    }

    #[test]
    fn new_rejects_insecure_url() {
        let r = CalDavClient::new(
            Url::parse("http://cal.example.com/").unwrap(),
            Credentials {
                username: "a".into(),
                password: "b".into(),
            },
        );
        assert!(matches!(r, Err(Error::InsecureUrl)));
    }

    #[tokio::test]
    async fn redirect_keeps_method_and_auth() {
        let server = MockServer::start().await;
        Mock::given(method("PROPFIND"))
            .and(path("/start"))
            .respond_with(ResponseTemplate::new(308).insert_header("Location", "/final/"))
            .mount(&server)
            .await;
        Mock::given(method("PROPFIND"))
            .and(path("/final/"))
            .and(header("authorization", AUTH))
            .respond_with(ResponseTemplate::new(207).set_body_string("<x/>"))
            .expect(1)
            .mount(&server)
            .await;
        let c = client(&server);
        let url = Url::parse(&format!("{}/start", server.uri())).unwrap();
        let r = c.send_dav("PROPFIND", &url, 0, "<x/>").await.unwrap();
        assert_eq!(r.url.path(), "/final/");
        assert_eq!(r.body, "<x/>");
    }

    #[tokio::test]
    async fn redirect_to_other_host_is_rejected() {
        let server = MockServer::start().await;
        Mock::given(method("PROPFIND"))
            .respond_with(
                ResponseTemplate::new(301).insert_header("Location", "http://localhost:1/x"),
            )
            .mount(&server)
            .await;
        let c = client(&server);
        let err = c
            .send_dav("PROPFIND", c.base_url(), 0, "")
            .await
            .unwrap_err();
        assert!(matches!(err, Error::Redirect(_)), "{err}");
    }

    #[tokio::test]
    async fn redirect_scheme_downgrade_is_a_redirect_error() {
        let server = MockServer::start().await;
        let location = server.uri().replacen("http://", "https://", 1);
        Mock::given(method("PROPFIND"))
            .respond_with(ResponseTemplate::new(301).insert_header("Location", location))
            .mount(&server)
            .await;
        let c = client(&server);
        let err = c
            .send_dav("PROPFIND", c.base_url(), 0, "")
            .await
            .unwrap_err();
        assert!(matches!(err, Error::Redirect(_)), "{err}");
    }

    #[tokio::test]
    async fn redirect_loop_is_rejected() {
        let server = MockServer::start().await;
        Mock::given(method("PROPFIND"))
            .respond_with(ResponseTemplate::new(302).insert_header("Location", "/loop"))
            .mount(&server)
            .await;
        let c = client(&server);
        let err = c
            .send_dav("PROPFIND", c.base_url(), 0, "")
            .await
            .unwrap_err();
        assert!(matches!(err, Error::Redirect(_)), "{err}");
    }

    #[tokio::test]
    async fn status_mapping() {
        let server = MockServer::start().await;
        for (p, code) in [
            ("/401", 401),
            ("/403", 403),
            ("/404", 404),
            ("/500", 500),
            ("/200", 200),
        ] {
            Mock::given(method("PROPFIND"))
                .and(path(p))
                .respond_with(ResponseTemplate::new(code))
                .mount(&server)
                .await;
        }
        let c = client(&server);
        let get = |p: &str| Url::parse(&format!("{}{p}", server.uri())).unwrap();
        let e = |p: &'static str| {
            let c = c.clone();
            let u = get(p);
            async move { c.send_dav("PROPFIND", &u, 0, "").await.unwrap_err() }
        };
        assert!(matches!(e("/401").await, Error::Unauthorized));
        assert!(matches!(e("/403").await, Error::Unauthorized));
        assert!(matches!(e("/404").await, Error::NotFound { .. }));
        assert!(matches!(e("/500").await, Error::Server { status: 500 }));
        assert!(matches!(e("/200").await, Error::NotCalDav(_)));
    }

    #[tokio::test]
    async fn connection_refused_is_network_error_without_password() {
        let c = CalDavClient::new(
            Url::parse("http://127.0.0.1:1/").unwrap(),
            Credentials {
                username: "alice".into(),
                password: "hunter2".into(),
            },
        )
        .unwrap();
        let err = c
            .send_dav("PROPFIND", c.base_url(), 0, "")
            .await
            .unwrap_err();
        assert!(matches!(err, Error::Network(_)), "{err}");
        assert!(!err.to_string().contains("hunter2"));
    }
}
