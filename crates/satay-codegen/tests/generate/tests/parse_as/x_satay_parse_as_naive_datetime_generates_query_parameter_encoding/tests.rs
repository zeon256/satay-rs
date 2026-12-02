use super::generated::*;

#[test]
fn encodes_optional_naive_datetime_query_parameter() {
    let at = runtime::PrimitiveDateTime::new(
        runtime::Date::from_calendar_date(2024, runtime::time::Month::July, 16).unwrap(),
        runtime::Time::from_hms(23, 59, 0).unwrap(),
    );
    let parts = operations::psi::psi_parts(PsiInput::new().date(at)).expect("request parts");
    assert_eq!(parts.uri, "/psi?date=2024-07-16T23%3A59%3A00");
}
