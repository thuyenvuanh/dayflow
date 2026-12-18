//! Lossless iCalendar (RFC 5545) parsing and mapping for Dayflow.
//!
//! [`Document`] is a tree that writes back byte-for-byte unless a property was
//! modified. [`map_resource`] / [`parse_resource`] turn it into the domain
//! model of `dayflow-core`.

mod create;
mod document;
mod edit;
mod map;
mod parse;
mod todo;
mod tz;
pub mod value;
mod vtimezone;
mod write;

pub use create::{NewEvent, NewResource, duplicate, new_event};
pub use document::{Component, Document, LineEnding, Node, Param, Property};
pub use edit::{DeleteOutcome, EditError, WriteCtx, apply_change, delete_occurrence};
pub use map::{IcalError, MapError, map_resource, parse_resource};
pub use parse::ParseError;
pub use todo::{apply_todo_change, new_todo, parse_todo_resource};
pub use tz::resolve_tzid;
pub use vtimezone::vtimezone;
