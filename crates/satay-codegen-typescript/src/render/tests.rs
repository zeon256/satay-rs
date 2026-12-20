use super::ts_string_prefer_raw;

#[test]
fn prefers_string_raw_only_when_the_value_survives_verbatim() {
    let cases = [
        (r"^\d+$", r"String.raw`^\d+$`"),
        // Nothing to unescape.
        ("^[a-z]+$", r#""^[a-z]+$""#),
        // A backtick or `${` would end or interpolate the template.
        (r"^`\d`$", r#""^`\\d`$""#),
        (r"\d${x}", r#""\\d${x}""#),
        // An odd trailing backslash would escape the closing backtick.
        (r"a\\\", r#""a\\\\\\""#),
        (r"a\\", r"String.raw`a\\`"),
        // Control and line-separator characters cannot be written raw.
        ("\\d\n", r#""\\d\n""#),
        ("\\d\u{2028}", "\"\\\\d\u{2028}\""),
    ];
    for (value, expected) in cases {
        assert_eq!(ts_string_prefer_raw(value), expected, "{value:?}");
    }
}
