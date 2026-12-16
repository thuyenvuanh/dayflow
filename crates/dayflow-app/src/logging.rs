//! Logging to a daily-rotated file (plus stderr in debug builds).
//!
//! Privacy rules for every `tracing::*` call in the repo (see PRP caldav-read §8):
//! never log passwords, `Authorization` headers or request/response bodies;
//! never log event content above `trace`; log URLs through
//! [`dayflow_core::redact_url`].

use std::path::PathBuf;

use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::{EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt};

/// Libraries are quiet unless they warn: `iced_winit` logs the window icon's
/// pixels at INFO (16k lines per window open) and wgpu dumps adapter details.
const DEFAULT_FILTER: &str = "info,dayflow=debug,reqwest=warn,hyper=warn,rustls=warn,\
iced_winit=warn,iced_wgpu=warn,wgpu_core=warn,wgpu_hal=warn,naga=warn,cosmic_text=warn";
const KEEP_FILES: usize = 7;

/// `%LOCALAPPDATA%\Dayflow\data\logs` on Windows.
pub fn log_dir() -> Option<PathBuf> {
    directories::ProjectDirs::from("", "", "Dayflow").map(|d| d.data_local_dir().join("logs"))
}

fn file_writer() -> Option<(tracing_appender::non_blocking::NonBlocking, WorkerGuard)> {
    let dir = log_dir()?;
    std::fs::create_dir_all(&dir).ok()?;
    let appender = tracing_appender::rolling::RollingFileAppender::builder()
        .rotation(tracing_appender::rolling::Rotation::DAILY)
        .filename_prefix("dayflow")
        .filename_suffix("log")
        .max_log_files(KEEP_FILES)
        .build(&dir)
        .ok()?;
    Some(tracing_appender::non_blocking(appender))
}

/// Installs the global subscriber. Keep the returned guard alive until exit so
/// buffered lines are flushed. If the log directory cannot be created the app
/// still runs, logging to stderr only.
pub fn init() -> Option<WorkerGuard> {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(DEFAULT_FILTER));
    let (file_layer, guard) = match file_writer() {
        Some((writer, guard)) => (
            Some(fmt::layer().with_ansi(false).with_writer(writer)),
            Some(guard),
        ),
        None => (None, None),
    };
    let stderr_layer = (cfg!(debug_assertions) || file_layer.is_none())
        .then(|| fmt::layer().with_writer(std::io::stderr));
    tracing_subscriber::registry()
        .with(filter)
        .with(file_layer)
        .with(stderr_layer)
        .init();
    if guard.is_none() {
        tracing::warn!("log directory unavailable, logging to stderr only");
    }
    guard
}
