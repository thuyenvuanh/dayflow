//! Core types shared by every Dayflow crate.
//!
//! This crate has no network or UI dependencies, so it stays fast to compile
//! and easy to unit test.

pub mod config;
pub mod model;

pub use config::{AppConfig, ConfigError, ServerConfig};
pub use model::{
    Alarm, AlarmAction, AlarmTrigger, Calendar, EndSource, EventData, EventResource, EventTime,
    Occurrence, TzRef,
};
