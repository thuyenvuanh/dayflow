//! One Dayflow per Windows session. A second launch (taskbar, Start menu)
//! wakes the running one, which shows its window, and exits.
//!
//! A named mutex decides who is first; the first also waits on a named event
//! and turns each signal into the tray's "Mở Dayflow". Both live in the
//! session namespace (`Local\`), so two signed-in users do not interfere.

/// `true` when another Dayflow runs and was asked to show its window
/// (`wake`: not for the autostart launch, which must stay quiet). The caller
/// should exit then. Always `false` where there is no such mechanism.
pub fn another_is_running(wake: bool) -> bool {
    #[cfg(windows)]
    {
        win::another_is_running(wake)
    }
    #[cfg(not(windows))]
    {
        let _ = wake;
        false
    }
}

#[cfg(windows)]
mod win {
    use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{
        CreateEventW, CreateMutexW, INFINITE, SetEvent, WaitForSingleObject,
    };
    use windows::core::w;

    use crate::notify::{TrayCmd, send_tray};

    pub fn another_is_running(wake: bool) -> bool {
        // SAFETY: plain Win32 calls with constant names; the handles are never
        // closed on purpose: the mutex must outlive `main`, the event is waited
        // on by the thread below.
        unsafe {
            let Ok(_) = CreateMutexW(None, false, w!("Local\\Dayflow-Single-Instance")) else {
                tracing::warn!("single instance: cannot create the mutex, starting anyway");
                return false;
            };
            let exists = GetLastError() == ERROR_ALREADY_EXISTS;
            let Ok(event) = CreateEventW(None, false, false, w!("Local\\Dayflow-Show")) else {
                return false;
            };
            if exists {
                if wake {
                    let _ = SetEvent(event);
                }
                tracing::info!("another Dayflow is running (woken: {wake}); exiting");
                return true;
            }
            // First instance: turn signals into "show the window".
            let raw = event.0 as usize;
            std::thread::spawn(move || {
                let event = HANDLE(raw as *mut _);
                // `event` stays open for the whole process.
                while WaitForSingleObject(event, INFINITE) == WAIT_OBJECT_0 {
                    send_tray(TrayCmd::Open);
                }
            });
            false
        }
    }
}
