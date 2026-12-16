//! One Dayflow per Windows user. A second launch (taskbar, Start menu) wakes
//! the running one, which shows its window, and exits.
//!
//! The first instance holds an exclusive lock on `instance.lock` in the
//! per-user data dir (released by the OS if it crashes) and listens on a
//! loopback port that it writes to `instance.port`; a later launch reads the
//! port and sends one line. Safe Rust only (the workspace denies `unsafe`, ADR D12).

use std::fs::{File, OpenOptions, TryLockError};
use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

use crate::notify::{TrayCmd, send_tray};

const WAKE: &str = "dayflow-show";

/// The lock is held for the life of the process.
static LOCK: OnceLock<File> = OnceLock::new();

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// This is the first instance (or the mechanism is unavailable).
    First,
    /// Another Dayflow runs; it was woken if `wake`.
    Existing,
}

/// `true` when another Dayflow runs and should be left alone (the caller exits).
/// `wake`: ask it to show its window (not for the autostart launch, which must
/// stay quiet).
pub fn another_is_running(wake: bool) -> bool {
    let Some(dir) =
        directories::ProjectDirs::from("", "", "Dayflow").map(|d| d.data_local_dir().to_path_buf())
    else {
        return false;
    };
    acquire(&dir, wake, || send_tray(TrayCmd::Open)) == Outcome::Existing
}

/// `on_wake` runs (on another thread) each time a later launch asks to show the window.
pub fn acquire(dir: &Path, wake: bool, on_wake: impl Fn() + Send + 'static) -> Outcome {
    if let Err(e) = std::fs::create_dir_all(dir) {
        tracing::warn!("single instance: no data dir ({e}), starting anyway");
        return Outcome::First;
    }
    let file = match OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("instance.lock"))
    {
        Ok(f) => f,
        Err(e) => {
            tracing::warn!("single instance: cannot open the lock ({e}), starting anyway");
            return Outcome::First;
        }
    };
    match file.try_lock() {
        Ok(()) => {
            match listen(dir, on_wake) {
                Ok(()) => {}
                Err(e) => tracing::warn!(
                    "single instance: cannot listen ({e}); second launches will not wake this one"
                ),
            }
            let _ = LOCK.set(file);
            Outcome::First
        }
        Err(TryLockError::WouldBlock) => {
            if wake {
                notify_running(dir);
            }
            tracing::info!("another Dayflow is running (woken: {wake}); exiting");
            Outcome::Existing
        }
        Err(TryLockError::Error(e)) => {
            tracing::warn!("single instance: lock failed ({e}), starting anyway");
            Outcome::First
        }
    }
}

fn listen(dir: &Path, on_wake: impl Fn() + Send + 'static) -> std::io::Result<()> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let port = listener.local_addr()?.port();
    std::fs::write(dir.join("instance.port"), port.to_string())?;
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
            let mut line = String::new();
            if BufReader::new(stream).read_line(&mut line).is_ok() && line.trim() == WAKE {
                on_wake();
            }
        }
    });
    Ok(())
}

/// The first instance may still be writing its port: retry for about a second.
fn notify_running(dir: &Path) {
    for _ in 0..10 {
        let port = std::fs::read_to_string(dir.join("instance.port"))
            .ok()
            .and_then(|t| t.trim().parse::<u16>().ok());
        if let Some(port) = port
            && let Ok(mut s) = TcpStream::connect_timeout(
                &(Ipv4Addr::LOCALHOST, port).into(),
                Duration::from_millis(300),
            )
            && writeln!(s, "{WAKE}").is_ok()
        {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    tracing::warn!("single instance: could not reach the running Dayflow");
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    #[test]
    fn second_launch_is_refused_and_wakes_the_first() {
        let dir = std::env::temp_dir().join(format!("dayflow-single-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (tx, rx) = mpsc::channel();
        assert_eq!(
            acquire(&dir, true, move || {
                let _ = tx.send(());
            }),
            Outcome::First
        );
        // Same process, a second open file description: the lock refuses it.
        assert_eq!(acquire(&dir, true, || {}), Outcome::Existing);
        rx.recv_timeout(Duration::from_secs(3))
            .expect("first instance woken");
        // A quiet launch (autostart) does not wake it.
        assert_eq!(acquire(&dir, false, || {}), Outcome::Existing);
        assert!(rx.recv_timeout(Duration::from_millis(400)).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
