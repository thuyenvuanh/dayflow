//! Minimal CalDAV client.
//!
//! Only the connection plumbing exists for now. Discovery (PROPFIND),
//! event queries (REPORT) and writes (PUT with `If-Match`) land in the PoC
//! milestone.

use std::time::Duration;

use url::Url;

mod discover;
mod error;
mod http;
mod query;
mod save;
mod save_todo;
mod sync;
mod write;
mod xml;

pub use dayflow_ical::{EditError, NewEvent};
pub use discover::Discovery;
pub use error::{Error, ErrorKind, Result};
pub use query::{FetchResult, SkippedResource, TimeRange};
pub use save::{Prepared, SaveCtx, SaveError, SaveOp, Saved, prepare};
pub use save_todo::{PreparedTodo, TodoOp, TodoSaveError, TodoSaved, prepare_todo};
pub use sync::{
    PREFETCH_DAYS, RANGE_MARGIN_DAYS, REFRESH_INTERVAL, SyncAction, SyncState, SyncStatus,
};
pub use write::{Fetched, WriteOk};

/// Credentials for HTTP Basic auth. Kept in memory only.
#[derive(Clone)]
pub struct Credentials {
    pub username: String,
    pub password: String,
}

impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Credentials")
            .field("username", &self.username)
            .field("password", &"***")
            .finish()
    }
}

/// Handle to one CalDAV server. Cheap to clone.
#[derive(Debug, Clone)]
pub struct CalDavClient {
    http: reqwest::Client,
    base_url: Url,
    credentials: Credentials,
}

impl CalDavClient {
    /// Fails with [`Error::InsecureUrl`] for `http://` to a non-loopback host.
    pub fn new(base_url: Url, credentials: Credentials) -> Result<Self> {
        http::check_secure(&base_url)?;
        let http = reqwest::Client::builder()
            .user_agent(concat!("Dayflow/", env!("CARGO_PKG_VERSION")))
            // Redirects are followed by hand in `http.rs` (same origin, same method).
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(Error::from_reqwest)?;
        Ok(Self {
            http,
            base_url,
            credentials,
        })
    }

    pub fn base_url(&self) -> &Url {
        &self.base_url
    }

    /// Builds a request with auth applied. Used by the CalDAV methods.
    fn request(&self, method: reqwest::Method, url: Url) -> reqwest::RequestBuilder {
        self.http
            .request(method, url)
            .basic_auth(&self.credentials.username, Some(&self.credentials.password))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_hides_password() {
        let creds = Credentials {
            username: "alice".into(),
            password: "secret".into(),
        };
        assert!(!format!("{creds:?}").contains("secret"));
    }
}
