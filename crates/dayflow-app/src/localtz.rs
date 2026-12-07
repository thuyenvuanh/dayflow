//! Time zone of the PC. Read once at startup; changing it needs a restart.

use std::str::FromStr;

use chrono_tz::Tz;

/// The zone events are shown in, and why it was chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalZone {
    pub tz: Tz,
    /// Neither the override nor the system name was usable: `UTC` is shown in the
    /// header so the owner notices.
    pub fallback: bool,
}

/// `override_name` is `[ui] timezone` from the config.
pub fn detect(override_name: Option<&str>) -> LocalZone {
    resolve(override_name, || {
        iana_time_zone::get_timezone()
            .map_err(|e| tracing::warn!("cannot read the system time zone: {e}"))
            .ok()
    })
}

fn resolve(override_name: Option<&str>, system: impl FnOnce() -> Option<String>) -> LocalZone {
    if let Some(name) = override_name {
        match Tz::from_str(name) {
            Ok(tz) => {
                return LocalZone {
                    tz,
                    fallback: false,
                };
            }
            Err(_) => tracing::warn!("config time zone {name:?} is not an IANA name; ignoring"),
        }
    }
    match system() {
        Some(name) => match Tz::from_str(&name) {
            Ok(tz) => {
                tracing::info!("system time zone: {name}");
                LocalZone {
                    tz,
                    fallback: false,
                }
            }
            Err(_) => {
                tracing::warn!("system time zone {name:?} is unknown to chrono-tz; using UTC");
                LocalZone {
                    tz: Tz::UTC,
                    fallback: true,
                }
            }
        },
        None => LocalZone {
            tz: Tz::UTC,
            fallback: true,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn override_wins_over_system() {
        let z = resolve(Some("Asia/Ho_Chi_Minh"), || Some("Europe/Berlin".into()));
        assert_eq!(
            z,
            LocalZone {
                tz: chrono_tz::Asia::Ho_Chi_Minh,
                fallback: false
            }
        );
    }

    #[test]
    fn system_name_used_when_valid() {
        let z = resolve(None, || Some("Europe/Berlin".into()));
        assert_eq!(z.tz, chrono_tz::Europe::Berlin);
        assert!(!z.fallback);
    }

    #[test]
    fn unknown_names_fall_back_to_utc() {
        assert!(resolve(None, || Some("SE Asia Standard Time".into())).fallback);
        assert!(resolve(None, || None).fallback);
        // A bad override still lets the system zone through.
        let z = resolve(Some("Nowhere/Land"), || Some("Europe/Berlin".into()));
        assert_eq!(z.tz, chrono_tz::Europe::Berlin);
    }
}
