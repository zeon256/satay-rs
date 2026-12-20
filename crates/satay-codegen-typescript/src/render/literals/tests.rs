use super::{escape_backslashes, group_numeric_literal, normalize_literals};

#[test]
fn groups_numeric_literals_like_numeric_separators_style() {
    let cases = [
        ("65535", Some("65_535")),
        ("1234", None),
        ("0x7fffffff", Some("0x7f_ff_ff_ff")),
        ("0xfff", Some("0xf_ff")),
        ("0xff", None),
        ("0b101010101", Some("0b1_0101_0101")),
        ("1234567.891011", Some("1_234_567.891011")),
        ("1.234567", None),
        ("12345e-20", Some("12_345e-20")),
        ("123456e123456", Some("123_456e123_456")),
        ("1e21", None),
        (".5", None),
        ("65_535", None),
    ];
    for (raw, expected) in cases {
        assert_eq!(group_numeric_literal(raw).as_deref(), expected, "{raw}");
    }
}

#[test]
fn escapes_backslashes_without_touching_other_escapes() {
    assert_eq!(
        escape_backslashes(r#""a\\b\n\"\\\\""#).as_deref(),
        Some(r#""a\u005Cb\n\"\u005C\u005C""#)
    );
    assert_eq!(escape_backslashes(r#""a\nb""#), None);
}

#[test]
fn rewrites_only_literals_in_printed_code() {
    let printed = concat!(
        "// 12345 \\\\ in a comment\n",
        "const a = z.number().max(65535).min(-0x80000000);\n",
        "type K = { \"we\\\\ird\": \"x\\\\y\" };\n",
        "const r = String.raw`\\d{12345}`;\n",
    )
    .to_owned();
    assert_eq!(
        normalize_literals(printed),
        concat!(
            "// 12345 \\\\ in a comment\n",
            "const a = z.number().max(65_535).min(-0x80_00_00_00);\n",
            "type K = { \"we\\u005Cird\": \"x\\u005Cy\" };\n",
            "const r = String.raw`\\d{12345}`;\n",
        )
    );
}
