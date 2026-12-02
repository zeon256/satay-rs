#![forbid(unsafe_code)]

mod action;
mod encoding;
mod error;
mod http_parts;
#[cfg(feature = "json")]
mod json;

/// Re-exported `http` crate for working with requests, headers, methods, and status codes.
pub use http;
/// HTTP status code carried by `UnexpectedStatus` and wildcard range response variants.
pub use http::StatusCode;
/// Model value types, traits, and backing crates forwarded from `satay-model`.
pub use satay_model::{
    Date, OffsetDateTime, ParseRangeError, PrimitiveDateTime, StringStorage, Time, time,
};
/// Free-form JSON value and `serde_json` crate forwarded from `satay-model`.
#[cfg(feature = "json")]
pub use satay_model::{JsonValue, serde_json};
/// Parsed URI type and `url` crate forwarded from `satay-model`.
#[cfg(feature = "url")]
pub use satay_model::{Url, url};

/// Transport-agnostic action traits and buffered response container.
pub use crate::action::{Action, BufferedResponse, OwnedAction};
/// Error returned when building requests or decoding responses.
pub use crate::error::Error;
/// Low-level request and response parts used by generated operation codecs.
pub use crate::http_parts::{RequestParts, ResponseParts};

/// Internal helpers called by Satay-generated code. Not part of the public API.
#[doc(hidden)]
pub mod __private {
    pub use satay_model::__private::*;

    pub use crate::encoding::{append_path_segment, append_query_pair};
    pub use crate::http_parts::{
        has_json_content_type, insert_header, into_empty_request, into_request,
    };
    #[cfg(feature = "json")]
    pub use crate::json::{
        from_json_slice, from_projected_json_slice, into_json_request, into_optional_json_request,
    };
}

#[cfg(test)]
mod tests;

#[cfg(all(test, feature = "json"))]
mod buffered_response_tests;
