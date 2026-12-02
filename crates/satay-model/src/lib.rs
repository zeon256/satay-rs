#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

use alloc::string::String;
use core::fmt::Debug;

mod datetime;
#[cfg(feature = "regex")]
mod pattern;
mod range;

#[cfg(feature = "regex")]
pub use crate::pattern::{Pattern, compile_pattern};
#[cfg(feature = "json")]
pub use serde_json::Value as JsonValue;
pub use time::{Date, OffsetDateTime, PrimitiveDateTime, Time};
#[cfg(feature = "url")]
pub use url::Url;

pub use crate::datetime::{
    ParseDateError, ParseNaiveDateTimeError, ParseTimeError, format_date, format_naive_datetime,
    format_offset_datetime, format_time, format_unix_time, parse_date, parse_naive_datetime,
    parse_time,
};
pub use crate::range::{ParseRangeError, format_range, parse_range};

/// Formats a boolean as `"1"` or `"0"`.
#[must_use]
pub fn format_bool(value: &bool) -> &'static str {
    if *value { "1" } else { "0" }
}

/// Operations required of dynamic strings in generated models and builders.
///
/// Serde bounds are applied separately by generated codecs. Implemented
/// automatically for compatible containers, including `String` and `Box<str>`.
pub trait StringStorage: AsRef<str> + From<String> + Clone + Debug + Eq + Ord {}

impl<T> StringStorage for T where T: AsRef<str> + From<String> + Clone + Debug + Eq + Ord {}

#[cfg(feature = "serde")]
#[allow(clippy::missing_errors_doc)]
pub mod serde_string;

#[cfg(feature = "serde")]
#[allow(clippy::missing_errors_doc)]
pub mod serde_integer;

#[cfg(feature = "json")]
pub mod treat_error_as_none;

#[cfg(test)]
mod tests;
