#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

use alloc::string::String;
use core::fmt::Debug;

mod datetime;
#[cfg(feature = "regex")]
mod pattern;
mod range;
#[cfg(feature = "serde")]
#[allow(clippy::missing_errors_doc)]
mod serde_integer;
#[cfg(feature = "serde")]
#[allow(clippy::missing_errors_doc)]
mod serde_string;
#[cfg(feature = "json")]
mod treat_error_as_none;

/// Re-exported `serde_json` crate for working with free-form [`JsonValue`] fields.
#[cfg(feature = "json")]
pub use serde_json;
/// Free-form JSON value used by untyped `OpenAPI` schemas.
#[cfg(feature = "json")]
pub use serde_json::Value as JsonValue;
/// Re-exported `time` crate for constructing date/time values (e.g., `Month`, `UtcOffset`).
pub use time;
/// Date and time value types used by generated models and parameters.
pub use time::{Date, OffsetDateTime, PrimitiveDateTime, Time};
/// Re-exported `url` crate for parsing and inspecting [`Url`] values.
#[cfg(feature = "url")]
pub use url;
/// Parsed URI value type used by `format: uri` schemas.
#[cfg(feature = "url")]
pub use url::Url;

/// Error returned when parsing a generated range type from its wire string representation.
pub use crate::range::ParseRangeError;

mod format {
    /// Formats a boolean as `"1"` or `"0"`.
    #[must_use]
    pub fn format_bool(value: &bool) -> &'static str {
        if *value { "1" } else { "0" }
    }
}

/// Operations required of dynamic strings in generated models and builders.
///
/// Serde bounds are applied separately by generated codecs. Implemented
/// automatically for compatible containers, including `String` and `Box<str>`.
pub trait StringStorage: AsRef<str> + From<String> + Clone + Debug + Eq + Ord {}

impl<T> StringStorage for T where T: AsRef<str> + From<String> + Clone + Debug + Eq + Ord {}

/// Internal helpers called by Satay-generated code. Not part of the public API.
#[doc(hidden)]
pub mod __private {
    #[cfg(feature = "regex")]
    pub use crate::pattern::{Pattern, compile_pattern};

    pub use crate::datetime::{
        ParseDateError, ParseNaiveDateTimeError, ParseTimeError, format_date,
        format_naive_datetime, format_offset_datetime, format_time, format_unix_time, parse_date,
        parse_naive_datetime, parse_time,
    };
    pub use crate::format::format_bool;
    pub use crate::range::{format_range, parse_range};
    #[cfg(feature = "serde")]
    pub mod serde_integer {
        pub use crate::serde_integer::*;
    }
    #[cfg(feature = "serde")]
    pub mod serde_string {
        pub use crate::serde_string::*;
    }
    #[cfg(feature = "json")]
    pub mod treat_error_as_none {
        pub use crate::treat_error_as_none::*;
    }
}

#[cfg(test)]
mod tests;
