use super::*;

#[test]
fn escapes_rust_keywords_for_types_and_values() {
    assert_eq!(type_ident("type"), "Type");
    assert_eq!(field_ident("type"), "r#type");
    assert_eq!(field_ident("self"), "self_");
    assert_eq!(function_ident("async"), "async_");
    assert_eq!(group_ident("Bus Service"), "bus_service");
    assert_eq!(variant_ident("Self"), "Self_");
}

#[test]
fn recognizes_rust_keywords() {
    for keyword in [
        "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn",
        "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref",
        "return", "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe",
        "use", "where", "while", "async", "await", "dyn", "abstract", "become", "box", "do",
        "final", "macro", "override", "priv", "typeof", "unsized", "virtual", "yield", "try",
    ] {
        assert!(
            is_rust_keyword(keyword),
            "expected {keyword} to be a keyword"
        );
    }

    for non_keyword in ["Type", "self_", "async_", "satay"] {
        assert!(
            !is_rust_keyword(non_keyword),
            "expected {non_keyword} not to be a keyword"
        );
    }
}

#[test]
fn prefixes_identifiers_that_start_with_digits() {
    assert_eq!(type_ident("123 status"), "GeneratedType123Status");
    assert_eq!(field_ident("123 status"), "_123_status");
    assert_eq!(function_ident("404"), "_404");
    assert_eq!(group_ident("404"), "_404");
}

#[test]
fn replaces_invalid_characters_and_uses_fallback_for_empty_names() {
    assert_eq!(field_ident("$skip"), "skip");
    assert_eq!(field_ident("user/id"), "user_id");
    assert_eq!(field_ident(" user--id "), "user_id");
    assert_eq!(field_ident(""), "field");
    assert_eq!(type_ident(""), "GeneratedType");
    assert_eq!(group_ident(""), "group");
    assert_eq!(variant_ident(""), "Value");
}

#[test]
fn allocates_stable_duplicate_suffixes() {
    let mut used = BTreeSet::new();

    assert_eq!(unique_ident("body".to_owned(), &mut used), "body");
    assert_eq!(unique_ident("body".to_owned(), &mut used), "body_2");
    assert_eq!(unique_ident("body".to_owned(), &mut used), "body_3");
}

#[test]
fn names_common_http_response_statuses_and_falls_back_for_unmapped() {
    let cases = [
        (100, "Continue"),
        (101, "SwitchingProtocols"),
        (103, "EarlyHints"),
        (200, "Ok"),
        (201, "Created"),
        (202, "Accepted"),
        (203, "NonAuthoritativeInformation"),
        (204, "NoContent"),
        (205, "ResetContent"),
        (206, "PartialContent"),
        (300, "MultipleChoices"),
        (301, "MovedPermanently"),
        (302, "Found"),
        (303, "SeeOther"),
        (304, "NotModified"),
        (307, "TemporaryRedirect"),
        (308, "PermanentRedirect"),
        (400, "BadRequest"),
        (401, "Unauthorized"),
        (402, "PaymentRequired"),
        (403, "Forbidden"),
        (404, "NotFound"),
        (405, "MethodNotAllowed"),
        (406, "NotAcceptable"),
        (407, "ProxyAuthenticationRequired"),
        (408, "RequestTimeout"),
        (409, "Conflict"),
        (410, "Gone"),
        (411, "LengthRequired"),
        (412, "PreconditionFailed"),
        (413, "PayloadTooLarge"),
        (414, "UriTooLong"),
        (415, "UnsupportedMediaType"),
        (416, "RangeNotSatisfiable"),
        (417, "ExpectationFailed"),
        (421, "MisdirectedRequest"),
        (422, "UnprocessableEntity"),
        (425, "TooEarly"),
        (426, "UpgradeRequired"),
        (428, "PreconditionRequired"),
        (429, "TooManyRequests"),
        (431, "RequestHeaderFieldsTooLarge"),
        (451, "UnavailableForLegalReasons"),
        (500, "InternalServerError"),
        (501, "NotImplemented"),
        (502, "BadGateway"),
        (503, "ServiceUnavailable"),
        (504, "GatewayTimeout"),
        (505, "HttpVersionNotSupported"),
        (511, "NetworkAuthenticationRequired"),
        (102, "Status102"),
        (207, "Status207"),
        (305, "Status305"),
        (418, "Status418"),
        (499, "Status499"),
        (520, "Status520"),
    ];

    for (code, expected) in cases {
        assert_eq!(
            response_variant_ident(code),
            expected,
            "unexpected variant name for HTTP {code}"
        );
    }
}

#[test]
fn response_variant_idents_are_unique_valid_and_disjoint_from_reserved() {
    let mut reserved = (1..=5)
        .map(response_range_variant_ident)
        .collect::<BTreeSet<_>>();
    reserved.insert("UnexpectedStatus".to_owned());

    let mut seen = BTreeSet::new();
    for code in 100..=599 {
        let ident = response_variant_ident(code);
        assert!(
            syn::parse_str::<syn::Ident>(&ident).is_ok(),
            "HTTP {code} variant {ident:?} must parse as a Rust identifier"
        );
        assert!(
            ident.as_bytes().first().is_some_and(u8::is_ascii_uppercase),
            "HTTP {code} variant {ident:?} must start with an uppercase ASCII letter"
        );
        assert!(
            ident.bytes().all(|b| b.is_ascii_alphanumeric()),
            "HTTP {code} variant {ident:?} must be ASCII alphanumeric"
        );
        assert!(
            !ident
                .as_bytes()
                .windows(2)
                .any(|w| w[0].is_ascii_uppercase() && w[1].is_ascii_uppercase()),
            "HTTP {code} variant {ident:?} must use UpperCamelCase acronyms"
        );
        assert!(
            !is_rust_keyword(&ident),
            "HTTP {code} variant {ident:?} must not be a Rust keyword"
        );
        assert!(
            !reserved.contains(&ident),
            "HTTP {code} variant {ident:?} collides with a reserved response variant"
        );
        assert!(
            seen.insert(ident.clone()),
            "HTTP {code} variant {ident:?} duplicates another status code"
        );
    }
}
