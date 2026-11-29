use crate::SplitOptions;

#[test]
fn split_options_accepts_lowercase_package_names() {
    let options = SplitOptions::new("pet-store_2").expect("valid package name");
    assert_eq!(options.name(), "pet-store_2");
    assert_eq!(options.models_package(), "pet-store_2-models");
    assert_eq!(options.client_package(), "pet-store_2-client");
    assert_eq!(options.models_crate(), "pet_store_2_models");
}

#[test]
fn split_options_rejects_invalid_package_names() {
    for invalid in [
        "",
        "1pets",
        "-pets",
        "_pets",
        "Pets",
        "petStore",
        "pet store",
        "pet.store",
        "pet/store",
    ] {
        assert!(
            SplitOptions::new(invalid).is_err(),
            "expected `{invalid}` to be rejected"
        );
    }
}
