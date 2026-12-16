//! UI-11: "Tự chạy cùng Windows". The truth lives in the registry, not in
//! `config.toml`: the installer (OPS-4) writes the same value, and the owner can
//! switch it off in Task Manager > Startup apps.
//!
//! `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\Dayflow` holds
//! `"<exe>" --minimized`. Task Manager records its on/off choice in
//! `...\Explorer\StartupApproved\Run` (first byte odd = disabled).

use std::io;
use std::path::Path;

/// Registry value name; the installer uses the same one.
#[cfg_attr(not(windows), allow(dead_code))]
pub const VALUE_NAME: &str = "Dayflow";

/// What the registry offers, so the logic can be tested with a fake.
pub trait RunKey {
    /// The command line stored under `Run`, if any.
    fn command(&self) -> io::Result<Option<String>>;
    fn set_command(&self, command: &str) -> io::Result<()>;
    fn remove_command(&self) -> io::Result<()>;
    /// Task Manager turned the entry off.
    fn disabled_by_user(&self) -> io::Result<bool>;
    /// Forget Task Manager's "off", so a fresh "on" takes effect.
    fn clear_disabled(&self) -> io::Result<()>;
}

/// `"C:\...\dayflow.exe" --minimized`, the same text the installer writes;
/// without `--minimized` the window opens normally at sign-in.
pub fn command_for(exe: &Path, minimized: bool) -> String {
    if minimized {
        format!("\"{}\" --minimized", exe.display())
    } else {
        format!("\"{}\"", exe.display())
    }
}

/// The entry opens the window minimized. `None` when there is no entry.
pub fn is_minimized(key: &dyn RunKey) -> io::Result<Option<bool>> {
    Ok(key
        .command()?
        .map(|c| c.split_whitespace().any(|a| a == "--minimized")))
}

/// Rewrites the existing entry with or without `--minimized`.
pub fn set_minimized(key: &dyn RunKey, exe: &Path, minimized: bool) -> io::Result<()> {
    if key.command()?.is_some() {
        key.set_command(&command_for(exe, minimized))?;
    }
    Ok(())
}

/// Starts with Windows: an entry exists and Task Manager has not turned it off.
pub fn is_enabled(key: &dyn RunKey) -> io::Result<bool> {
    if key.command()?.is_none() {
        return Ok(false);
    }
    Ok(!key.disabled_by_user()?)
}

pub fn set_enabled(key: &dyn RunKey, exe: &Path, on: bool, minimized: bool) -> io::Result<()> {
    if on {
        key.set_command(&command_for(exe, minimized))?;
        key.clear_disabled()
    } else {
        key.remove_command()
    }
}

/// The real registry on Windows; a per-process stand-in elsewhere (dev only).
pub fn system() -> Box<dyn RunKey> {
    #[cfg(windows)]
    {
        Box::new(registry::Registry)
    }
    #[cfg(not(windows))]
    {
        Box::new(fake::Memory::default())
    }
}

#[cfg(windows)]
mod registry {
    use std::io;

    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};

    use super::{RunKey, VALUE_NAME};

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const APPROVED: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

    pub struct Registry;

    fn not_found(e: &io::Error) -> bool {
        e.kind() == io::ErrorKind::NotFound
    }

    impl RunKey for Registry {
        fn command(&self) -> io::Result<Option<String>> {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let key = match hkcu.open_subkey_with_flags(RUN, KEY_READ) {
                Ok(k) => k,
                Err(e) if not_found(&e) => return Ok(None),
                Err(e) => return Err(e),
            };
            match key.get_value::<String, _>(VALUE_NAME) {
                Ok(v) => Ok(Some(v)),
                Err(e) if not_found(&e) => Ok(None),
                Err(e) => Err(e),
            }
        }

        fn set_command(&self, command: &str) -> io::Result<()> {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let (key, _) = hkcu.create_subkey_with_flags(RUN, KEY_WRITE)?;
            key.set_value(VALUE_NAME, &command)
        }

        fn remove_command(&self) -> io::Result<()> {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let key = match hkcu.open_subkey_with_flags(RUN, KEY_WRITE) {
                Ok(k) => k,
                Err(e) if not_found(&e) => return Ok(()),
                Err(e) => return Err(e),
            };
            match key.delete_value(VALUE_NAME) {
                Ok(()) => Ok(()),
                Err(e) if not_found(&e) => Ok(()),
                Err(e) => Err(e),
            }
        }

        fn disabled_by_user(&self) -> io::Result<bool> {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let key = match hkcu.open_subkey_with_flags(APPROVED, KEY_READ) {
                Ok(k) => k,
                Err(e) if not_found(&e) => return Ok(false),
                Err(e) => return Err(e),
            };
            match key.get_raw_value(VALUE_NAME) {
                Ok(v) => Ok(v.bytes.first().is_some_and(|b| b & 1 == 1)),
                Err(e) if not_found(&e) => Ok(false),
                Err(e) => Err(e),
            }
        }

        fn clear_disabled(&self) -> io::Result<()> {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let key = match hkcu.open_subkey_with_flags(APPROVED, KEY_WRITE) {
                Ok(k) => k,
                Err(e) if not_found(&e) => return Ok(()),
                Err(e) => return Err(e),
            };
            match key.delete_value(VALUE_NAME) {
                Ok(()) => Ok(()),
                Err(e) if not_found(&e) => Ok(()),
                Err(e) => Err(e),
            }
        }
    }
}

/// In-memory registry for tests and for dev runs off Windows.
#[cfg(any(test, not(windows)))]
pub mod fake {
    use std::cell::RefCell;
    use std::io;

    use super::RunKey;

    #[derive(Default)]
    pub struct Memory {
        pub command: RefCell<Option<String>>,
        pub disabled: RefCell<bool>,
        /// Make every write fail (access denied).
        pub fail_writes: bool,
    }

    impl RunKey for Memory {
        fn command(&self) -> io::Result<Option<String>> {
            Ok(self.command.borrow().clone())
        }
        fn set_command(&self, command: &str) -> io::Result<()> {
            if self.fail_writes {
                return Err(io::Error::from(io::ErrorKind::PermissionDenied));
            }
            *self.command.borrow_mut() = Some(command.to_owned());
            Ok(())
        }
        fn remove_command(&self) -> io::Result<()> {
            if self.fail_writes {
                return Err(io::Error::from(io::ErrorKind::PermissionDenied));
            }
            *self.command.borrow_mut() = None;
            Ok(())
        }
        fn disabled_by_user(&self) -> io::Result<bool> {
            Ok(*self.disabled.borrow())
        }
        fn clear_disabled(&self) -> io::Result<()> {
            *self.disabled.borrow_mut() = false;
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fake::Memory;
    use super::*;

    const EXE: &str = r"C:\Users\a\AppData\Local\Programs\Dayflow\dayflow.exe";

    #[test]
    fn command_matches_the_installer_value() {
        assert_eq!(
            command_for(Path::new(EXE), true),
            format!("\"{EXE}\" --minimized")
        );
        assert_eq!(command_for(Path::new(EXE), false), format!("\"{EXE}\""));
    }

    #[test]
    fn turning_on_writes_and_off_removes() {
        let k = Memory::default();
        assert!(!is_enabled(&k).unwrap());
        set_enabled(&k, Path::new(EXE), true, true).unwrap();
        assert!(is_enabled(&k).unwrap());
        assert!(k.command().unwrap().unwrap().ends_with("--minimized"));
        set_enabled(&k, Path::new(EXE), false, true).unwrap();
        assert!(!is_enabled(&k).unwrap());
    }

    #[test]
    fn minimized_flag_is_read_and_rewritten() {
        let k = Memory::default();
        assert_eq!(is_minimized(&k).unwrap(), None);
        set_minimized(&k, Path::new(EXE), false).unwrap();
        assert_eq!(k.command().unwrap(), None, "no entry: nothing written");
        set_enabled(&k, Path::new(EXE), true, false).unwrap();
        assert_eq!(is_minimized(&k).unwrap(), Some(false));
        set_minimized(&k, Path::new(EXE), true).unwrap();
        assert_eq!(is_minimized(&k).unwrap(), Some(true));
        assert!(k.command().unwrap().unwrap().ends_with("--minimized"));
    }

    #[test]
    fn task_manager_off_reads_as_off_and_on_clears_it() {
        let k = Memory::default();
        k.set_command("x").unwrap();
        *k.disabled.borrow_mut() = true;
        assert!(!is_enabled(&k).unwrap());
        set_enabled(&k, Path::new(EXE), true, true).unwrap();
        assert!(is_enabled(&k).unwrap());
    }

    #[test]
    fn a_failed_write_is_an_error_and_changes_nothing() {
        let k = Memory {
            fail_writes: true,
            ..Memory::default()
        };
        assert!(set_enabled(&k, Path::new(EXE), true, true).is_err());
        assert!(!is_enabled(&k).unwrap());
    }
}
