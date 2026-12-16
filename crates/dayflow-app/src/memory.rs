//! OPS-7 (PRP `memory`, ADR D13): the process's memory while it waits in the
//! tray, and its memory counters for the log.
//!
//! - MEM-2 [`enter_background`]: the window is closed (the renderer is gone),
//!   so lower the memory priority (Windows takes these pages first when it runs
//!   short), turn on EcoQoS (efficiency cores, low clocks for the notify timer
//!   and sync) and trim the working set once: the GPU driver's leftovers are
//!   paged out until a window opens again. [`leave_background`] undoes the
//!   priorities when a window is wanted.
//! - MEM-4 [`usage`]: working set and private bytes, logged around both.
//!
//! Windows only; elsewhere every call does nothing and [`usage`] is `None`.

/// Process memory counters, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Usage {
    /// Pages in RAM now (Task Manager "Working set").
    pub working_set: u64,
    /// Committed private memory (Task Manager "Commit size").
    pub private: u64,
}

impl std::fmt::Display for Usage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "working set {} MB, private {} MB",
            mb(self.working_set),
            mb(self.private)
        )
    }
}

fn mb(bytes: u64) -> u64 {
    (bytes + 512 * 1024) / (1024 * 1024)
}

/// Logs the current counters with `what` (e.g. "window open").
pub fn log_usage(what: &str) {
    if let Some(u) = usage() {
        tracing::info!("memory, {what}: {u}");
    }
}

/// MEM-2: no window is open. Lowers the process's priorities, then trims its
/// working set and logs the counters before and after.
pub fn enter_background() {
    let before = usage();
    imp::set_background_priority(true);
    let trimmed = imp::trim_working_set();
    if let (Some(b), Some(a)) = (before, usage()) {
        tracing::info!("memory, background mode (trimmed: {trimmed}): before {b}; after {a}");
    } else {
        tracing::debug!("background mode (trimmed: {trimmed})");
    }
}

/// MEM-2: a window is wanted: normal memory priority, EcoQoS left to Windows.
pub fn leave_background() {
    imp::set_background_priority(false);
}

/// MEM-4: the process's memory counters, `None` off Windows or on failure.
pub fn usage() -> Option<Usage> {
    imp::usage()
}

#[cfg(windows)]
#[allow(unsafe_code)] // ADR D13: Win32 FFI, one call per `unsafe` block.
mod imp {
    use super::Usage;
    use windows_sys::Win32::System::ProcessStatus::{
        K32EmptyWorkingSet, K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
        PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, MEMORY_PRIORITY_INFORMATION, MEMORY_PRIORITY_LOW,
        MEMORY_PRIORITY_NORMAL, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
        ProcessMemoryPriority, ProcessPowerThrottling, SetProcessInformation,
    };

    /// Pages the working set out; they stay in RAM as standby pages until
    /// Windows needs the memory. False when that failed.
    pub(super) fn trim_working_set() -> bool {
        // SAFETY: GetCurrentProcess returns a pseudo handle that needs no
        // closing; it is valid for the whole call.
        unsafe { K32EmptyWorkingSet(GetCurrentProcess()) != 0 }
    }

    /// Memory priority low + EcoQoS on (`background`), or normal + EcoQoS
    /// left to Windows.
    pub(super) fn set_background_priority(background: bool) {
        let memory = MEMORY_PRIORITY_INFORMATION {
            MemoryPriority: if background {
                MEMORY_PRIORITY_LOW
            } else {
                MEMORY_PRIORITY_NORMAL
            },
        };
        set_info(ProcessMemoryPriority, &memory, "memory priority");
        // Control mask 0 with state 0 hands the decision back to Windows.
        let mask = if background {
            PROCESS_POWER_THROTTLING_EXECUTION_SPEED
        } else {
            0
        };
        let throttle = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: mask,
            StateMask: mask,
        };
        set_info(ProcessPowerThrottling, &throttle, "power throttling");
    }

    /// `SetProcessInformation` with the structure `class` takes.
    fn set_info<T>(class: i32, value: &T, what: &str) {
        let size = u32::try_from(size_of::<T>()).expect("small Win32 struct");
        // SAFETY: `value` is the structure this information class takes, passed
        // with its size and alive for the call; the handle is this process's
        // pseudo handle.
        let ok = unsafe {
            SetProcessInformation(
                GetCurrentProcess(),
                class,
                std::ptr::from_ref(value).cast(),
                size,
            )
        };
        if ok == 0 {
            tracing::debug!("could not set {what}: {}", std::io::Error::last_os_error());
        }
    }

    pub(super) fn usage() -> Option<Usage> {
        let cb = u32::try_from(size_of::<PROCESS_MEMORY_COUNTERS_EX>()).ok()?;
        // SAFETY: an all-zero PROCESS_MEMORY_COUNTERS_EX is a valid value (plain
        // integers).
        let mut counters: PROCESS_MEMORY_COUNTERS_EX = unsafe { std::mem::zeroed() };
        counters.cb = cb;
        // SAFETY: `counters` is a PROCESS_MEMORY_COUNTERS_EX of `cb` bytes, which
        // the call accepts in place of PROCESS_MEMORY_COUNTERS (same prefix);
        // the handle is this process's pseudo handle.
        let ok = unsafe {
            K32GetProcessMemoryInfo(
                GetCurrentProcess(),
                std::ptr::from_mut(&mut counters).cast::<PROCESS_MEMORY_COUNTERS>(),
                cb,
            )
        };
        (ok != 0).then_some(Usage {
            working_set: counters.WorkingSetSize as u64,
            private: counters.PrivateUsage as u64,
        })
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Usage;

    pub(super) fn trim_working_set() -> bool {
        false
    }

    pub(super) fn set_background_priority(_background: bool) {}

    pub(super) fn usage() -> Option<Usage> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_displays_rounded_megabytes() {
        let u = Usage {
            working_set: 96 * 1024 * 1024 + 600 * 1024,
            private: 70 * 1024 * 1024,
        };
        assert_eq!(u.to_string(), "working set 97 MB, private 70 MB");
    }

    #[test]
    fn background_calls_never_panic() {
        enter_background();
        leave_background();
        log_usage("test");
    }
}
