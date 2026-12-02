#[cfg(all(feature = "serde", feature = "json"))]
use alloc::borrow::ToOwned;
#[cfg(any(
    feature = "regex",
    all(feature = "serde", feature = "json", feature = "url")
))]
use alloc::format;
#[cfg(all(feature = "serde", feature = "json", feature = "url"))]
use alloc::vec::Vec;

use super::__private::*;
use super::*;
use time::{Month, UtcOffset};

#[cfg(all(feature = "serde", feature = "json"))]
mod required_f64_none_if;

#[cfg(all(feature = "serde", feature = "json"))]
mod optional_f64_none_if;

#[test]
fn parses_range_strings() {
    assert_eq!(parse_range::<u8>("14-17").unwrap(), (Some(14), Some(17)));
    assert_eq!(parse_range::<u8>("14-").unwrap(), (Some(14), None));
    assert_eq!(parse_range::<u8>("-17").unwrap(), (None, Some(17)));
    assert_eq!(parse_range::<u8>("").unwrap(), (None, None));
    assert!(matches!(
        parse_range::<u8>("14-17-20"),
        Err(ParseRangeError::TooManySeparators)
    ));
}

#[test]
fn formats_range_strings() {
    assert_eq!(format_range(&Some(14), &Some(17)), "14-17");
    assert_eq!(format_range(&Some(14), &None::<u8>), "14-");
    assert_eq!(format_range(&None::<u8>, &Some(17)), "-17");
    assert_eq!(format_range(&None::<u8>, &None::<u8>), "");
}

#[test]
fn parses_and_formats_time_strings() {
    let time = parse_time("0620").unwrap();
    assert_eq!(time.hour(), 6);
    assert_eq!(time.minute(), 20);
    assert_eq!(format_time(&time), "0620");
    assert_eq!(parse_time("6:20"), Err(ParseTimeError::InvalidFormat));
    assert_eq!(parse_time("2400"), Err(ParseTimeError::ComponentRange));
}

#[test]
fn parses_and_formats_date_strings() {
    let date = parse_date("2024-07-16").unwrap();
    assert_eq!(
        date,
        Date::from_calendar_date(2024, Month::July, 16).unwrap()
    );
    assert_eq!(format_date(&date), "2024-07-16");
    assert_eq!(parse_date("2024-7-16"), Err(ParseDateError::InvalidFormat));
    assert_eq!(parse_date("not-a-date"), Err(ParseDateError::InvalidFormat));
}

#[test]
fn parses_and_formats_naive_datetime_strings() {
    let datetime = parse_naive_datetime("2024-07-16T23:59:00").unwrap();
    assert_eq!(datetime.hour(), 23);
    assert_eq!(datetime.minute(), 59);
    assert_eq!(datetime.second(), 0);
    assert_eq!(format_naive_datetime(&datetime), "2024-07-16T23:59:00");
    assert_eq!(
        parse_naive_datetime("2024-07-16T23:59"),
        Err(ParseNaiveDateTimeError::InvalidFormat)
    );
    assert_eq!(
        parse_naive_datetime("2024-07-16 23:59:00"),
        Err(ParseNaiveDateTimeError::InvalidFormat)
    );
}

#[test]
fn formats_unix_time_seconds() {
    let datetime = OffsetDateTime::from_unix_timestamp(-1).unwrap();
    assert_eq!(format_unix_time(&datetime), "-1");
}

#[test]
fn formats_offset_datetime_as_rfc3339() {
    let utc = PrimitiveDateTime::new(
        Date::from_calendar_date(2024, Month::July, 16).unwrap(),
        Time::from_hms(12, 34, 56).unwrap(),
    )
    .assume_utc();
    assert_eq!(format_offset_datetime(&utc), "2024-07-16T12:34:56Z");

    let with_millis = PrimitiveDateTime::new(
        Date::from_calendar_date(2024, Month::July, 16).unwrap(),
        Time::from_hms_nano(12, 34, 56, 123_000_000).unwrap(),
    )
    .assume_offset(UtcOffset::from_hms(8, 0, 0).unwrap());
    assert_eq!(
        format_offset_datetime(&with_millis),
        "2024-07-16T12:34:56.123+08:00"
    );

    let with_nanos = PrimitiveDateTime::new(
        Date::from_calendar_date(2024, Month::July, 16).unwrap(),
        Time::from_hms_nano(0, 1, 2, 5).unwrap(),
    )
    .assume_offset(UtcOffset::from_hms(-5, -30, 0).unwrap());
    assert_eq!(
        format_offset_datetime(&with_nanos),
        "2024-07-16T00:01:02.000000005-05:30"
    );

    let year_zero = PrimitiveDateTime::new(
        Date::from_calendar_date(0, Month::January, 1).unwrap(),
        Time::MIDNIGHT,
    )
    .assume_utc();
    assert_eq!(format_offset_datetime(&year_zero), "0000-01-01T00:00:00Z");

    let year_max = PrimitiveDateTime::new(
        Date::from_calendar_date(9999, Month::December, 31).unwrap(),
        Time::from_hms(23, 59, 59).unwrap(),
    )
    .assume_utc();
    assert_eq!(format_offset_datetime(&year_max), "9999-12-31T23:59:59Z");

    let neg_sub_hour = utc.to_offset(UtcOffset::from_hms(0, -30, 0).unwrap());
    assert_eq!(
        format_offset_datetime(&neg_sub_hour),
        "2024-07-16T12:04:56-00:30"
    );

    let pos_sub_hour = utc.to_offset(UtcOffset::from_hms(0, 30, 0).unwrap());
    assert_eq!(
        format_offset_datetime(&pos_sub_hour),
        "2024-07-16T13:04:56+00:30"
    );

    let sub_minute = utc.to_offset(UtcOffset::from_hms(1, 0, 30).unwrap());
    assert_eq!(
        format_offset_datetime(&sub_minute),
        "2024-07-16 13:35:26.0 +01:00:30"
    );

    let out_of_range_offset = utc.to_offset(UtcOffset::from_hms(24, 0, 0).unwrap());
    assert_eq!(
        format_offset_datetime(&out_of_range_offset),
        "2024-07-17 12:34:56.0 +24:00:00"
    );
}

#[cfg(all(feature = "serde", feature = "json"))]
#[test]
fn serde_string_offset_datetime_round_trips_and_rejects_non_rfc3339_offsets() {
    #[derive(serde::Deserialize, serde::Serialize)]
    struct Value {
        #[serde(with = "crate::serde_string::as_offset_datetime")]
        at: OffsetDateTime,
    }

    let at = PrimitiveDateTime::new(
        Date::from_calendar_date(2024, Month::July, 16).unwrap(),
        Time::from_hms_nano(12, 34, 56, 780_000_000).unwrap(),
    )
    .assume_offset(UtcOffset::from_hms(8, 0, 0).unwrap());
    let encoded = serde_json::to_value(Value { at }).unwrap();
    assert_eq!(
        encoded,
        serde_json::json!({ "at": "2024-07-16T12:34:56.78+08:00" })
    );

    let decoded = serde_json::from_value::<Value>(encoded).unwrap();
    assert_eq!(decoded.at, at);

    let sub_minute = at.to_offset(UtcOffset::from_hms(1, 0, 30).unwrap());
    assert!(serde_json::to_value(Value { at: sub_minute }).is_err());

    let pos_24h = at.to_offset(UtcOffset::from_hms(24, 0, 0).unwrap());
    assert!(serde_json::to_value(Value { at: pos_24h }).is_err());

    let neg_24h = at.to_offset(UtcOffset::from_hms(-24, 0, 0).unwrap());
    assert!(serde_json::to_value(Value { at: neg_24h }).is_err());

    let negative_year = PrimitiveDateTime::new(
        Date::from_calendar_date(-1, Month::January, 1).unwrap(),
        Time::MIDNIGHT,
    )
    .assume_utc();
    assert!(serde_json::to_value(Value { at: negative_year }).is_err());
}

#[cfg(feature = "regex")]
#[test]
fn pattern_matches_lazily_without_std() {
    static TAG: Pattern = Pattern::new(|| compile_pattern("^[a-z][a-z0-9-]*$"));

    assert!(!format!("{TAG:?}").contains("^[a-z][a-z0-9-]*$"));
    assert!(TAG.is_match("good-boy-1"));
    assert!(!TAG.is_match("Bad Tag"));
    assert!(format!("{TAG:?}").contains("^[a-z][a-z0-9-]*$"));
}

#[cfg(all(feature = "serde", feature = "json"))]
#[test]
fn serde_string_naive_datetime_round_trips() {
    #[derive(serde::Deserialize, serde::Serialize)]
    struct Value {
        #[serde(with = "crate::serde_string::as_naive_datetime")]
        at: PrimitiveDateTime,
    }

    let at = parse_naive_datetime("2024-07-16T23:59:00").unwrap();
    let encoded = serde_json::to_value(Value { at }).unwrap();
    assert_eq!(encoded, serde_json::json!({ "at": "2024-07-16T23:59:00" }));

    let decoded = serde_json::from_value::<Value>(encoded).unwrap();
    assert_eq!(decoded.at, at);
}

#[cfg(all(feature = "serde", feature = "json", feature = "url"))]
#[test]
fn serde_string_url_round_trips_and_rejects_invalid_values() {
    #[derive(Debug, serde::Serialize, serde::Deserialize)]
    struct Links {
        #[serde(with = "crate::serde_string::as_url")]
        url: Url,
        #[serde(default, with = "crate::serde_string::as_url::option")]
        optional: Option<Url>,
        #[serde(default)]
        related: Vec<Url>,
        #[serde(default, with = "crate::treat_error_as_none")]
        lenient: Option<Url>,
    }

    let links: Links = serde_json::from_str(
        r#"{"url":"https://EXAMPLE.com:443/path","optional":"mailto:hello@example.com","related":["https://example.org/a"],"lenient":"/not-absolute"}"#,
    )
    .unwrap();
    assert_eq!(links.url.as_str(), "https://example.com/path");
    assert_eq!(links.optional.as_ref().unwrap().scheme(), "mailto");
    assert_eq!(links.related.len(), 1);
    assert_eq!(links.related[0].as_str(), "https://example.org/a");
    assert_eq!(links.lenient, None);
    let encoded = serde_json::to_value(&links).unwrap();
    assert_eq!(encoded["url"], "https://example.com/path");
    assert_eq!(
        encoded["related"],
        serde_json::json!(["https://example.org/a"])
    );
    for optional in ["null", "\"/relative\"", "42"] {
        let json = format!(r#"{{"url":"https://example.com/","optional":{optional}}}"#);
        let result = serde_json::from_str::<Links>(&json);
        if optional == "null" {
            assert!(result.unwrap().optional.is_none());
        } else {
            assert!(result.is_err());
        }
    }
    assert!(serde_json::from_str::<Links>(r#"{"url":"/relative"}"#).is_err());
    assert!(serde_json::from_str::<Links>(r#"{"url":42}"#).is_err());
}

#[cfg(all(feature = "serde", feature = "json"))]
#[test]
fn serde_string_date_round_trips() {
    #[derive(serde::Deserialize, serde::Serialize)]
    struct Value {
        #[serde(with = "crate::serde_string::as_date")]
        day: Date,
    }

    let date = Date::from_calendar_date(2024, Month::July, 16).unwrap();
    let encoded = serde_json::to_value(Value { day: date }).unwrap();
    assert_eq!(encoded, serde_json::json!({ "day": "2024-07-16" }));

    let decoded = serde_json::from_value::<Value>(encoded).unwrap();
    assert_eq!(decoded.day, date);
}

#[cfg(all(feature = "serde", feature = "json"))]
#[test]
fn serde_string_bool_accepts_string_and_numeric_values() {
    #[derive(serde::Deserialize, serde::Serialize)]
    struct Value {
        #[serde(with = "crate::serde_string::as_bool")]
        monitored: bool,
    }

    let numeric = serde_json::from_str::<Value>(r#"{"monitored":0}"#).unwrap();
    assert!(!numeric.monitored);

    let string = serde_json::from_str::<Value>(r#"{"monitored":"1"}"#).unwrap();
    assert!(string.monitored);

    let encoded = serde_json::to_value(Value { monitored: false }).unwrap();
    assert_eq!(encoded, serde_json::json!({ "monitored": "0" }));
}

#[cfg(all(feature = "serde", feature = "json"))]
#[test]
fn serde_string_none_if_is_strict_and_canonical() {
    #[derive(Debug, serde::Deserialize, serde::Serialize)]
    struct Value {
        #[serde(with = "required_f64_none_if")]
        required: Option<f64>,
        #[serde(default, with = "optional_f64_none_if")]
        optional: Option<f64>,
    }

    let valid = serde_json::from_str::<Value>(r#"{"required":"28.7","optional":"10.5"}"#).unwrap();
    assert_eq!(valid.required, Some(28.7));
    assert_eq!(valid.optional, Some(10.5));

    let sentinel = serde_json::from_str::<Value>(r#"{"required":"-","optional":"NA"}"#).unwrap();
    assert_eq!(sentinel.required, None);
    assert_eq!(sentinel.optional, None);

    let null_optional =
        serde_json::from_str::<Value>(r#"{"required":"28.7","optional":null}"#).unwrap();
    assert_eq!(null_optional.optional, None);
    assert!(serde_json::from_str::<Value>(r#"{"required":null}"#).is_err());
    assert!(serde_json::from_str::<Value>(r#"{"required":"unexpected"}"#).is_err());

    let encoded = serde_json::to_value(Value {
        required: None,
        optional: Some(10.5),
    })
    .unwrap();
    assert_eq!(
        encoded,
        serde_json::json!({"required": "NA", "optional": "10.5"})
    );
}

#[cfg(all(feature = "serde", feature = "json"))]
#[test]
fn serde_string_none_if_preserves_bool_and_time_parsers() {
    use crate::serde_string::{as_bool, as_time::option as time_option};
    use serde_json::Value;

    let bool_sentinel =
        as_bool::deserialize_none_if(Value::String("NA".to_owned()), &["NA"]).unwrap();
    assert_eq!(bool_sentinel, None);

    let bool_numeric = as_bool::deserialize_none_if(Value::from(1), &["NA"]).unwrap();
    assert_eq!(bool_numeric, Some(true));

    let empty_time =
        time_option::deserialize_none_if(Value::String("  ".to_owned()), &["-"]).unwrap();
    assert_eq!(empty_time, None);
    assert!(time_option::deserialize_none_if(Value::String("invalid".to_owned()), &["-"]).is_err());
}

#[cfg(all(feature = "serde", feature = "json"))]
#[test]
fn serde_integer_bool_accepts_numeric_values() {
    #[derive(serde::Deserialize, serde::Serialize)]
    struct Value {
        #[serde(with = "crate::serde_integer::as_bool")]
        monitored: bool,
    }

    let numeric = serde_json::from_str::<Value>(r#"{"monitored":0}"#).unwrap();
    assert!(!numeric.monitored);

    let encoded = serde_json::to_value(Value { monitored: true }).unwrap();
    assert_eq!(encoded, serde_json::json!({ "monitored": 1 }));
}

#[cfg(all(feature = "serde", feature = "json"))]
#[test]
fn serde_string_unix_time_round_trips() {
    #[derive(serde::Deserialize, serde::Serialize)]
    struct Value {
        #[serde(with = "crate::serde_string::as_unix_time")]
        at: OffsetDateTime,
    }

    let at = OffsetDateTime::from_unix_timestamp(1_719_892_800).unwrap();
    let encoded = serde_json::to_value(Value { at }).unwrap();
    assert_eq!(encoded, serde_json::json!({ "at": "1719892800" }));

    let decoded = serde_json::from_value::<Value>(encoded).unwrap();
    assert_eq!(decoded.at, at);
}

#[cfg(all(feature = "serde", feature = "json"))]
#[test]
fn serde_integer_unix_time_round_trips_and_handles_null() {
    #[derive(serde::Deserialize, serde::Serialize)]
    struct Value {
        #[serde(with = "crate::serde_integer::as_unix_time")]
        at: OffsetDateTime,
        #[serde(with = "crate::serde_integer::as_unix_time::option")]
        maybe_at: Option<OffsetDateTime>,
    }

    let at = OffsetDateTime::from_unix_timestamp(1_719_892_800).unwrap();
    let encoded = serde_json::to_value(Value { at, maybe_at: None }).unwrap();
    assert_eq!(
        encoded,
        serde_json::json!({ "at": 1_719_892_800, "maybe_at": null })
    );

    let decoded = serde_json::from_value::<Value>(encoded).unwrap();
    assert_eq!(decoded.at, at);
    assert_eq!(decoded.maybe_at, None);
}

#[cfg(all(feature = "serde", feature = "json"))]
#[test]
fn serde_integer_unix_time_rejects_out_of_range_values() {
    #[derive(serde::Deserialize)]
    #[allow(dead_code)]
    struct Value {
        #[serde(with = "crate::serde_integer::as_unix_time")]
        at: OffsetDateTime,
    }

    assert!(serde_json::from_str::<Value>(r#"{"at":9223372036854775807}"#).is_err());
}
