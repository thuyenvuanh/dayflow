//! Lossless iCalendar (RFC 5545) parsing and mapping for Dayflow.
//!
//! [`Document`] is a tree that writes back byte-for-byte unless a property was
//! modified. [`map_resource`] / [`parse_resource`] turn it into the domain
//! model of `dayflow-core`.

mod document;
mod map;
mod parse;
mod tz;
pub mod value;
mod write;

pub use document::{Component, Document, LineEnding, Node, Param, Property};
pub use map::{IcalError, MapError, map_resource, parse_resource};
pub use parse::ParseError;
pub use tz::resolve_tzid;
