//! Password storage. The password lives in Windows Credential Manager under
//! service `Dayflow`, account `username@host`; it is never written to the
//! config file or to logs.

#[cfg(any(test, not(windows)))]
use std::collections::HashMap;
#[cfg(any(test, not(windows)))]
use std::sync::Mutex;

use dayflow_core::ServerConfig;

#[cfg(windows)]
const SERVICE: &str = "Dayflow";

/// Error from a secret store. Never contains the password.
#[derive(Debug, Clone, thiserror::Error)]
#[error("credential store error: {0}")]
pub struct SecretError(pub String);

pub trait SecretStore {
    fn get(&self, account: &str) -> Result<Option<String>, SecretError>;
    fn set(&self, account: &str, password: &str) -> Result<(), SecretError>;
    /// Deleting a missing entry is not an error.
    fn delete(&self, account: &str) -> Result<(), SecretError>;
}

/// `<username>@<host>`, so several accounts can be added later.
pub fn account_key(server: &ServerConfig) -> String {
    format!(
        "{}@{}",
        server.username,
        server.url.host_str().unwrap_or("unknown")
    )
}

/// In-memory store for tests and non-Windows dev builds.
#[cfg(any(test, not(windows)))]
#[derive(Default)]
pub struct MemoryStore {
    map: Mutex<HashMap<String, String>>,
}

#[cfg(any(test, not(windows)))]
impl MemoryStore {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, String>> {
        self.map.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[cfg(any(test, not(windows)))]
impl SecretStore for MemoryStore {
    fn get(&self, account: &str) -> Result<Option<String>, SecretError> {
        Ok(self.lock().get(account).cloned())
    }
    fn set(&self, account: &str, password: &str) -> Result<(), SecretError> {
        self.lock().insert(account.to_owned(), password.to_owned());
        Ok(())
    }
    fn delete(&self, account: &str) -> Result<(), SecretError> {
        self.lock().remove(account);
        Ok(())
    }
}

/// Windows Credential Manager, through `keyring-core`.
#[cfg(windows)]
pub struct OsStore {
    store: std::sync::Arc<keyring_core::api::CredentialStore>,
    service: String,
}

#[cfg(windows)]
impl OsStore {
    pub fn new() -> Result<Self, SecretError> {
        Self::with_service(SERVICE)
    }

    fn with_service(service: &str) -> Result<Self, SecretError> {
        let store = windows_native_keyring_store::Store::new().map_err(map_err)?;
        Ok(Self {
            store,
            service: service.to_owned(),
        })
    }

    fn entry(&self, account: &str) -> Result<keyring_core::Entry, SecretError> {
        keyring_core::Entry::new_in_store(&self.store, &self.service, account).map_err(map_err)
    }
}

#[cfg(windows)]
fn map_err(e: keyring_core::Error) -> SecretError {
    // keyring errors describe the failure, not the secret.
    SecretError(e.to_string())
}

#[cfg(windows)]
impl SecretStore for OsStore {
    fn get(&self, account: &str) -> Result<Option<String>, SecretError> {
        match self.entry(account)?.get_password() {
            Ok(p) => Ok(Some(p)),
            Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(e) => Err(map_err(e)),
        }
    }
    fn set(&self, account: &str, password: &str) -> Result<(), SecretError> {
        self.entry(account)?.set_password(password).map_err(map_err)
    }
    fn delete(&self, account: &str) -> Result<(), SecretError> {
        match self.entry(account)?.delete_credential() {
            Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
            Err(e) => Err(map_err(e)),
        }
    }
}

/// `OsStore` on Windows, `MemoryStore` elsewhere.
pub fn default_store() -> Result<Box<dyn SecretStore>, SecretError> {
    #[cfg(windows)]
    {
        Ok(Box::new(OsStore::new()?))
    }
    #[cfg(not(windows))]
    {
        Ok(Box::new(MemoryStore::default()))
    }
}

/// Reads the password from the store. In debug builds only, falls back to the
/// `DAYFLOW_PASSWORD` environment variable; that value is used in memory and is
/// never written to the store.
pub fn load_password(
    store: &dyn SecretStore,
    server: &ServerConfig,
) -> Result<Option<String>, SecretError> {
    #[cfg(debug_assertions)]
    let env = std::env::var("DAYFLOW_PASSWORD").ok();
    #[cfg(not(debug_assertions))]
    let env = None;
    load_password_with(store, server, env)
}

/// Testable core of [`load_password`]: `env_fallback` is the dev-only value.
fn load_password_with(
    store: &dyn SecretStore,
    server: &ServerConfig,
    env_fallback: Option<String>,
) -> Result<Option<String>, SecretError> {
    if let Some(p) = store.get(&account_key(server))? {
        return Ok(Some(p));
    }
    Ok(env_fallback.filter(|p| !p.is_empty()))
}

/// UI-11: is a password stored for `server`? Never returns the password, and
/// ignores the debug-only `DAYFLOW_PASSWORD`.
pub fn has_saved_password(store: &dyn SecretStore, server: &ServerConfig) -> bool {
    matches!(store.get(&account_key(server)), Ok(Some(_)))
}

/// OPS-4 `--forget-credentials`: deletes the password saved for the
/// configured server. No server in the config, or no saved entry, is not an
/// error: the uninstaller calls this blindly.
pub fn forget(store: &dyn SecretStore, server: Option<&ServerConfig>) -> Result<bool, SecretError> {
    match server {
        Some(server) => store.delete(&account_key(server)).map(|()| true),
        None => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use url::Url;

    fn server() -> ServerConfig {
        ServerConfig {
            url: Url::parse("https://cal.example.com/alice/").unwrap(),
            username: "alice".into(),
        }
    }

    #[test]
    fn account_key_is_user_at_host() {
        assert_eq!(account_key(&server()), "alice@cal.example.com");
    }

    #[test]
    fn memory_store_round_trip() {
        let s = MemoryStore::default();
        assert_eq!(s.get("a").unwrap(), None);
        s.set("a", "pw").unwrap();
        assert_eq!(s.get("a").unwrap().as_deref(), Some("pw"));
        s.delete("a").unwrap();
        assert_eq!(s.get("a").unwrap(), None);
    }

    #[test]
    fn delete_missing_is_ok() {
        MemoryStore::default().delete("nope").unwrap();
    }

    /// Store that fails the test if anything is written.
    struct ReadOnly(Option<String>);
    impl SecretStore for ReadOnly {
        fn get(&self, _: &str) -> Result<Option<String>, SecretError> {
            Ok(self.0.clone())
        }
        fn set(&self, _: &str, _: &str) -> Result<(), SecretError> {
            panic!("load_password must never write");
        }
        fn delete(&self, _: &str) -> Result<(), SecretError> {
            panic!("load_password must never delete");
        }
    }

    #[test]
    fn store_value_wins_and_nothing_is_written() {
        let got = load_password_with(
            &ReadOnly(Some("from-store".into())),
            &server(),
            Some("env".into()),
        )
        .unwrap();
        assert_eq!(got.as_deref(), Some("from-store"));
    }

    #[test]
    fn env_fallback_does_not_write_to_store() {
        let got =
            load_password_with(&ReadOnly(None), &server(), Some("fake-env-pw".into())).unwrap();
        assert_eq!(got.as_deref(), Some("fake-env-pw"));
        assert_eq!(
            load_password_with(&ReadOnly(None), &server(), None).unwrap(),
            None
        );
    }

    #[cfg(windows)]
    #[test]
    fn os_store_round_trip_with_fake_password() {
        struct Cleanup(OsStore, String);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = self.0.delete(&self.1);
            }
        }
        let service = format!("Dayflow-test-{}", std::process::id());
        let account = "alice@cal.example.com".to_owned();
        let guard = Cleanup(OsStore::with_service(&service).unwrap(), account.clone());
        let s = &guard.0;
        assert_eq!(s.get(&account).unwrap(), None);
        s.set(&account, "fake-password").unwrap();
        assert_eq!(s.get(&account).unwrap().as_deref(), Some("fake-password"));
        s.delete(&account).unwrap();
        assert_eq!(s.get(&account).unwrap(), None);
    }

    #[test]
    fn forget_deletes_the_configured_account_only() {
        let s = MemoryStore::default();
        s.set(&account_key(&server()), "pw").unwrap();
        s.set("bob@other.example", "pw2").unwrap();
        assert!(forget(&s, Some(&server())).unwrap());
        assert_eq!(s.get(&account_key(&server())).unwrap(), None);
        assert_eq!(s.get("bob@other.example").unwrap().as_deref(), Some("pw2"));
    }

    #[test]
    fn forget_without_server_or_entry_is_ok() {
        let s = MemoryStore::default();
        assert!(!forget(&s, None).unwrap());
        assert!(forget(&s, Some(&server())).unwrap());
    }
}
