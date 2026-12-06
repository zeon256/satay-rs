use crate::{PackageRole, SplitOptions, SplitOptionsError};

#[test]
fn split_options_from_base_name_derives_models_and_client() {
    let options = SplitOptions::from_base_name("pet-store_2").expect("valid base name");
    assert_eq!(options.models_package(), "pet-store_2-models");
    assert_eq!(options.client_package(), "pet-store_2-client");
    assert_eq!(options.models_crate(), "pet_store_2_models");
    assert_eq!(options.client_crate(), "pet_store_2_client");

    // Base names matching keywords or deps are valid once suffixed.
    let core = SplitOptions::from_base_name("core").expect("suffixed base name is valid");
    assert_eq!(core.models_package(), "core-models");
    assert_eq!(core.client_package(), "core-client");

    let http = SplitOptions::from_base_name("http").expect("suffixed base name is valid");
    assert_eq!(http.models_package(), "http-models");
    assert_eq!(http.client_package(), "http-client");
}

#[test]
fn split_options_new_accepts_custom_package_names() {
    let options = SplitOptions::new("nea-models", "nea-rs").expect("valid custom names");
    assert_eq!(options.models_package(), "nea-models");
    assert_eq!(options.client_package(), "nea-rs");
    assert_eq!(options.models_crate(), "nea_models");
    assert_eq!(options.client_crate(), "nea_rs");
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
        assert_eq!(
            SplitOptions::from_base_name(invalid),
            Err(SplitOptionsError::InvalidPackageName {
                role: PackageRole::Base,
                name: invalid.to_owned(),
            }),
            "expected base `{invalid}` to be rejected"
        );
        assert_eq!(
            SplitOptions::new(invalid, "nea-rs"),
            Err(SplitOptionsError::InvalidPackageName {
                role: PackageRole::Models,
                name: invalid.to_owned(),
            }),
            "expected models `{invalid}` to be rejected"
        );
        assert_eq!(
            SplitOptions::new("nea-models", invalid),
            Err(SplitOptionsError::InvalidPackageName {
                role: PackageRole::Client,
                name: invalid.to_owned(),
            }),
            "expected client `{invalid}` to be rejected"
        );
    }
}

#[test]
fn split_options_rejects_duplicate_and_dash_underscore_equivalent_names() {
    assert_eq!(
        SplitOptions::new("nea-rs", "nea-rs"),
        Err(SplitOptionsError::DuplicatePackageName {
            models: "nea-rs".to_owned(),
            client: "nea-rs".to_owned(),
        })
    );
    assert_eq!(
        SplitOptions::new("nea-rs", "nea_rs"),
        Err(SplitOptionsError::DuplicatePackageName {
            models: "nea-rs".to_owned(),
            client: "nea_rs".to_owned(),
        })
    );
}

#[test]
fn split_options_rejects_reserved_keywords_and_builtin_crates() {
    for reserved in [
        "crate",
        "self",
        "super",
        "match",
        "type",
        "async",
        "gen",
        "try",
        "core",
        "std",
        "alloc",
        "proc_macro",
        "proc-macro",
        "test",
    ] {
        assert_eq!(
            SplitOptions::new(reserved, "nea-rs"),
            Err(SplitOptionsError::ReservedCrateName {
                role: PackageRole::Models,
                name: reserved.to_owned(),
            }),
            "expected reserved models `{reserved}` to be rejected"
        );
        assert_eq!(
            SplitOptions::new("nea-models", reserved),
            Err(SplitOptionsError::ReservedCrateName {
                role: PackageRole::Client,
                name: reserved.to_owned(),
            }),
            "expected reserved client `{reserved}` to be rejected"
        );
    }
}

#[test]
fn split_options_rejects_managed_dependency_collisions() {
    for dep in [
        "satay-model",
        "satay_model",
        "satay-runtime",
        "satay_runtime",
        "serde",
        "http",
        "nutype",
    ] {
        assert_eq!(
            SplitOptions::new(dep, "nea-rs"),
            Err(SplitOptionsError::ConflictingDependencyName {
                role: PackageRole::Models,
                name: dep.to_owned(),
            }),
            "expected models dep collision `{dep}` to be rejected"
        );
        assert_eq!(
            SplitOptions::new("nea-models", dep),
            Err(SplitOptionsError::ConflictingDependencyName {
                role: PackageRole::Client,
                name: dep.to_owned(),
            }),
            "expected client dep collision `{dep}` to be rejected"
        );
    }
}
