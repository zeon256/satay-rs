use super::__private::*;
use super::*;
use http::header::CONTENT_TYPE;

#[test]
fn encodes_path_segments() {
    let mut out = String::new();
    append_path_segment(&mut out, "a/b c");
    assert_eq!(out, "a%2Fb%20c");
}

#[test]
fn appends_query_pairs() {
    let mut out = String::from("/pets");
    let mut first = true;
    append_query_pair(&mut out, &mut first, "tag name", "small/dog");
    append_query_pair(&mut out, &mut first, "limit", "10");
    assert_eq!(out, "/pets?tag%20name=small%2Fdog&limit=10");
}

#[test]
fn recognizes_json_content_types() {
    let mut headers = http::HeaderMap::new();
    headers.insert(
        CONTENT_TYPE,
        http::HeaderValue::from_static("application/problem+json; charset=utf-8"),
    );
    assert!(has_json_content_type(&headers));
}

#[test]
fn response_parts_holds_status_headers_body() {
    let mut headers = http::HeaderMap::new();
    headers.insert(
        CONTENT_TYPE,
        http::HeaderValue::from_static("application/json"),
    );
    let body = br#"{"ok":true}"#.to_vec();
    let parts = ResponseParts {
        status: http::StatusCode::OK,
        headers,
        body,
    };
    assert_eq!(parts.status, http::StatusCode::OK);
    assert_eq!(parts.headers.get(CONTENT_TYPE).unwrap(), "application/json");
    assert_eq!(parts.body, br#"{"ok":true}"#);
}

#[cfg(feature = "json")]
#[test]
fn projected_json_unwraps_and_maps_fields() {
    let body = br#"{
            "odata.metadata": "https://example.test/metadata",
            "value": [
                {"Link": "https://example.test/a", "Name": "A"},
                {"Link": "https://example.test/b", "Name": "B"}
            ]
        }"#;

    let rows = from_projected_json_slice::<Vec<JsonValue>>(body, "value", None).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["Name"], "A");

    let links = from_projected_json_slice::<Vec<String>>(body, "value", Some("Link")).unwrap();
    assert_eq!(
        links,
        vec![
            "https://example.test/a".to_owned(),
            "https://example.test/b".to_owned()
        ]
    );
}

#[cfg(feature = "json")]
#[test]
fn projected_json_preserves_optional_missing_fields_as_null() {
    let missing = br#"{"metadata":"present"}"#;
    let value = from_projected_json_slice::<Option<Vec<String>>>(missing, "value", None)
        .expect("optional missing projection");
    assert_eq!(value, None);

    let rows = br#"{"value":[{}, {"Link":"present"}]}"#;
    let links = from_projected_json_slice::<Vec<Option<String>>>(rows, "value", Some("Link"))
        .expect("optional mapped field");
    assert_eq!(links, vec![None, Some("present".to_owned())]);
}

#[cfg(feature = "json")]
#[test]
fn projected_json_rejects_invalid_container_shapes() {
    let scalar = from_projected_json_slice::<Vec<String>>(
        br#"{"value":"not-an-array"}"#,
        "value",
        Some("Link"),
    );
    assert!(matches!(scalar, Err(Error::InvalidResponse(_))));

    let scalar_item = from_projected_json_slice::<Vec<String>>(
        br#"{"value":["not-an-object"]}"#,
        "value",
        Some("Link"),
    );
    assert!(matches!(scalar_item, Err(Error::InvalidResponse(_))));
}
