#![forbid(unsafe_code)]

mod action;
mod encoding;
mod error;
mod http_parts;
#[cfg(feature = "json")]
mod json;

#[cfg(feature = "url")]
pub use satay_model::Url;
pub use satay_model::{
    Date, OffsetDateTime, ParseDateError, ParseNaiveDateTimeError, ParseRangeError, ParseTimeError,
    PrimitiveDateTime, StringStorage, Time, format_bool, format_date, format_naive_datetime,
    format_offset_datetime, format_range, format_time, format_unix_time, parse_date,
    parse_naive_datetime, parse_range, parse_time,
};
#[cfg(feature = "json")]
pub use satay_model::{JsonValue, treat_error_as_none};
#[cfg(feature = "regex")]
pub use satay_model::{Pattern, compile_pattern};
#[cfg(feature = "serde")]
pub use satay_model::{serde_integer, serde_string};

pub use crate::action::{Action, BufferedResponse, OwnedAction};
pub use crate::encoding::{append_path_segment, append_query_pair};
pub use crate::error::Error;
pub use crate::http_parts::{
    RequestParts, ResponseParts, has_json_content_type, insert_header, into_empty_request,
    into_request,
};
#[cfg(feature = "json")]
pub use crate::json::{
    from_json_slice, from_projected_json_slice, into_json_request, into_optional_json_request,
};

#[cfg(test)]
mod tests;

#[cfg(all(test, feature = "json"))]
mod buffered_response_tests;
