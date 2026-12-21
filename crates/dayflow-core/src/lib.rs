//! Core types shared by every Dayflow crate.
//!
//! This crate has no network or UI dependencies, so it stays fast to compile
//! and easy to unit test.

pub mod change;
pub mod config;
pub mod duration;
pub mod layout;
pub mod model;
pub mod notify;
pub mod pending;
pub mod plan;
pub mod recur;
pub mod redact;
pub mod todo;
pub mod view;

pub use config::{
    AppConfig, CloseBehavior, ConfigError, NotifyConfig, ServerConfig, ThemePref, UiState,
    WindowGeometry,
};
pub use model::{
    Alarm, AlarmAction, AlarmTrigger, Calendar, Components, EndSource, EventData, EventResource,
    EventTime, OccKey, Occurrence, TzRef,
};
pub use redact::redact_url;
pub use todo::{NewTodo, TodoChange, TodoData, TodoDue, TodoResource, TodoStatus};
pub use view::ViewKind;
