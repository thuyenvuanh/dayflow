//! Error type of the CalDAV client.
//!
//! No variant ever holds a password or an `Authorization` header, and URLs are
//! stored without `user:pass@`.

use url::Url;

#[derive(Debug, Clone, thiserror::Error)]
pub enum Error {
    #[error("refusing to send credentials over plain HTTP to a non-local host")]
    InsecureUrl,
    #[error("authentication failed (HTTP 401, or 403 while reading)")]
    Unauthorized,
    #[error("not found: {url}")]
    NotFound { url: String },
    #[error("server does not look like CalDAV: {0}")]
    NotCalDav(String),
    #[error("TLS/certificate problem: {0}")]
    Tls(String),
    #[error("network error: {0}")]
    Network(String),
    #[error("request timed out")]
    Timeout,
    #[error("unacceptable redirect: {0}")]
    Redirect(String),
    #[error("server error: HTTP {status}")]
    Server { status: u16 },
    /// `412 Precondition Failed`: the resource changed (or already exists) on the server.
    #[error("the resource changed on the server")]
    Conflict,
    /// `403` on a write: usually a read-only calendar, not a wrong password.
    #[error("the server refused the write (read-only calendar?)")]
    Forbidden,
    /// `400`, `409`, `415`, `422`... on a write (broken file, duplicate UID).
    #[error("the server rejected the write: HTTP {status}")]
    Rejected { status: u16 },
    /// Writes are refused without an `ETag` (never unconditional).
    #[error("the resource has no ETag; refusing an unconditional write")]
    NoEtag,
    #[error("malformed XML response: {0}")]
    Xml(String),
    #[error("invalid URL: {0}")]
    Url(#[from] url::ParseError),
}

/// Coarse category used by the app to decide what to do and what to tell the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// Wrong or rejected credentials: stop automatic refresh.
    Auth,
    /// No connection, timeout or certificate trouble: keep data, retry later.
    Offline,
    /// Wrong URL or unusable server setup.
    Config,
    /// Anything else the server answered.
    Server,
    /// A write found the resource changed on the server (`412`).
    Conflict,
    /// A write was refused: read-only calendar, invalid file, no ETag.
    Rejected,
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn kind(&self) -> ErrorKind {
        match self {
            Error::Unauthorized => ErrorKind::Auth,
            Error::Network(_) | Error::Timeout | Error::Tls(_) => ErrorKind::Offline,
            Error::InsecureUrl
            | Error::NotFound { .. }
            | Error::NotCalDav(_)
            | Error::Redirect(_)
            | Error::Url(_) => ErrorKind::Config,
            Error::Server { .. } | Error::Xml(_) => ErrorKind::Server,
            Error::Conflict => ErrorKind::Conflict,
            Error::Forbidden | Error::Rejected { .. } | Error::NoEtag => ErrorKind::Rejected,
        }
    }

    pub(crate) fn not_found(url: &Url) -> Self {
        Error::NotFound {
            url: dayflow_core::redact_url(url),
        }
    }

    /// Classifies a transport error. The URL is dropped from the message.
    pub(crate) fn from_reqwest(e: reqwest::Error) -> Self {
        if e.is_timeout() {
            return Error::Timeout;
        }
        let e = e.without_url();
        let mut chain = String::new();
        let mut cur: Option<&dyn std::error::Error> = Some(&e);
        while let Some(err) = cur {
            if !chain.is_empty() {
                chain.push_str(": ");
            }
            chain.push_str(&err.to_string());
            cur = err.source();
        }
        let lower = chain.to_lowercase();
        if ["certificate", "rustls", "tls", "handshake"]
            .iter()
            .any(|k| lower.contains(k))
        {
            Error::Tls(chain)
        } else {
            Error::Network(chain)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_mapping() {
        use ErrorKind::*;
        let cases = [
            (Error::Unauthorized, Auth),
            (Error::Network("x".into()), Offline),
            (Error::Timeout, Offline),
            (Error::Tls("x".into()), Offline),
            (Error::InsecureUrl, Config),
            (
                Error::NotFound {
                    url: "https://x/".into(),
                },
                Config,
            ),
            (Error::NotCalDav("x".into()), Config),
            (Error::Redirect("x".into()), Config),
            (Error::Url(url::ParseError::EmptyHost), Config),
            (Error::Server { status: 500 }, Server),
            (Error::Xml("x".into()), Server),
            (Error::Conflict, Conflict),
            (Error::Forbidden, Rejected),
            (Error::Rejected { status: 422 }, Rejected),
            (Error::NoEtag, Rejected),
        ];
        for (err, kind) in cases {
            assert_eq!(err.kind(), kind, "{err}");
        }
    }

    #[test]
    fn not_found_hides_userinfo() {
        let url = Url::parse("https://alice:hunter2@cal.example.com/a/").unwrap();
        let text = Error::not_found(&url).to_string();
        assert!(
            !text.contains("hunter2") && !text.contains("alice"),
            "{text}"
        );
    }
}
