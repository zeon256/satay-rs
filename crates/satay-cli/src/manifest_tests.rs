use satay_codegen::{ClientRequirements, ModelRequirements, SplitOptions};
use toml_edit::{DocumentMut, Value};

use crate::manifest::{
    RUNTIME_VERSION, RUST_VERSION, VersionAction, client, client_with_models_version,
    compare_version_req, has_workspace_section, models, read_package_version, reconcile_client,
    reconcile_models,
};

fn parse(manifest: &str) -> DocumentMut {
    manifest.parse().expect("manifest is valid TOML")
}

fn feature_list(doc: &DocumentMut, feature: &str) -> Vec<String> {
    doc["features"][feature]
        .as_array()
        .expect("feature array")
        .iter()
        .map(|entry| entry.as_str().expect("string feature").to_owned())
        .collect()
}

#[test]
fn models_manifest_reflects_requirements_and_runtime_source() {
    let options = SplitOptions::from_base_name("pets").expect("valid package name");

    let minimal = parse(&models(&options, ModelRequirements::default(), None));
    assert_eq!(
        minimal["package"]["rust-version"].as_str(),
        Some(RUST_VERSION)
    );
    assert_eq!(
        feature_list(&minimal, "serde"),
        ["dep:serde", "satay-model/serde"]
    );
    let model = minimal["dependencies"]["satay-model"]
        .as_inline_table()
        .expect("inline model dep");
    assert_eq!(
        model.get("version").and_then(Value::as_str),
        Some(RUNTIME_VERSION)
    );
    assert_eq!(
        model.get("default-features").and_then(Value::as_bool),
        Some(false)
    );
    assert!(model.get("features").is_none());
    let serde = minimal["dependencies"]["serde"]
        .as_inline_table()
        .expect("inline serde dep");
    assert_eq!(
        serde.get("default-features").and_then(Value::as_bool),
        Some(false)
    );
    let serde_features = serde["features"]
        .as_array()
        .expect("serde features")
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>();
    assert_eq!(serde_features, ["alloc", "derive"]);
    assert!(minimal["dependencies"].get("satay-runtime").is_none());
    assert!(minimal["dependencies"].get("nutype").is_none());
    assert!(minimal["dependencies"].get("regex").is_none());

    let mut lossy_only = ModelRequirements::default();
    lossy_only.treat_error_as_none = true;
    let doc = parse(&models(&options, lossy_only, Some("../satay-model")));
    assert_eq!(
        feature_list(&doc, "serde"),
        ["dep:serde", "satay-model/json", "satay-model/serde"]
    );
    assert_eq!(
        doc["dependencies"]["satay-model"]["path"].as_str(),
        Some("../satay-model")
    );
    assert!(
        doc["dependencies"]["satay-model"]
            .as_inline_table()
            .expect("inline model dep")
            .get("features")
            .is_none()
    );

    let mut json_and_lossy = ModelRequirements::default();
    json_and_lossy.json_value = true;
    json_and_lossy.treat_error_as_none = true;
    json_and_lossy.url = true;
    let doc = parse(&models(&options, json_and_lossy, None));
    assert_eq!(
        feature_list(&doc, "serde"),
        ["dep:serde", "satay-model/serde"]
    );
    let model_features = doc["dependencies"]["satay-model"]["features"]
        .as_array()
        .expect("model features")
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>();
    assert_eq!(model_features, ["json", "url"]);
}

#[test]
fn models_manifest_configures_no_std_nutype_and_regex() {
    let options = SplitOptions::from_base_name("pets").expect("valid package name");

    let mut nutype_only = ModelRequirements::default();
    nutype_only.nutype = true;
    let doc = parse(&models(&options, nutype_only, None));
    let nutype = doc["dependencies"]["nutype"]
        .as_inline_table()
        .expect("inline nutype dep");
    assert_eq!(nutype.get("version").and_then(Value::as_str), Some("0.8"));
    assert_eq!(
        nutype.get("default-features").and_then(Value::as_bool),
        Some(false)
    );
    assert!(doc["dependencies"].get("regex").is_none());

    let mut with_regex = ModelRequirements::default();
    with_regex.nutype = true;
    with_regex.regex = true;
    let doc = parse(&models(&options, with_regex, None));
    let nutype = doc["dependencies"]["nutype"]
        .as_inline_table()
        .expect("inline nutype dep");
    assert_eq!(nutype.get("version").and_then(Value::as_str), Some("0.8"));
    assert_eq!(
        nutype.get("default-features").and_then(Value::as_bool),
        Some(false)
    );
    let nutype_features = nutype["features"]
        .as_array()
        .expect("nutype features")
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>();
    assert_eq!(nutype_features, ["regex", "serde"]);
    assert!(doc["dependencies"].get("regex").is_none());
    let model_features = doc["dependencies"]["satay-model"]["features"]
        .as_array()
        .expect("model features")
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>();
    assert_eq!(model_features, ["regex"]);
}

#[test]
fn client_manifest_enables_runtime_features_only_when_needed() {
    let options = SplitOptions::from_base_name("pets").expect("valid package name");

    let plain = parse(&client(&options, ClientRequirements::default(), None));
    assert_eq!(
        feature_list(&plain, "serde"),
        ["pets-models/serde", "satay-runtime/serde"]
    );
    assert_eq!(
        feature_list(&plain, "json"),
        ["serde", "dep:serde", "satay-runtime/json"]
    );
    assert!(
        plain["dependencies"]["satay-runtime"]
            .as_inline_table()
            .expect("inline runtime dep")
            .get("features")
            .is_none()
    );

    let mut with_json_and_url = ClientRequirements::default();
    with_json_and_url.json_value = true;
    with_json_and_url.url = true;
    let tricky_path = "../satay-\"runtime\"\npath";
    let doc = parse(&client(&options, with_json_and_url, Some(tricky_path)));
    assert_eq!(
        doc["dependencies"]["satay-runtime"]["path"].as_str(),
        Some(tricky_path)
    );
    let runtime_features = doc["dependencies"]["satay-runtime"]["features"]
        .as_array()
        .expect("runtime features")
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>();
    assert_eq!(runtime_features, ["json", "url"]);
}

#[test]
fn reconcile_fresh_manifests_is_noop() {
    let options = SplitOptions::from_base_name("pets").expect("valid package name");

    let mut full_model = ModelRequirements::default();
    full_model.nutype = true;
    full_model.regex = true;
    full_model.json_value = true;
    full_model.url = true;
    let mut lossy_model = ModelRequirements::default();
    lossy_model.treat_error_as_none = true;

    for (reqs, path) in [
        (ModelRequirements::default(), None),
        (lossy_model, Some("../satay-model")),
        (full_model, None),
    ] {
        let fresh = models(&options, reqs, path);
        let report = reconcile_models(&fresh, &options, reqs, path).expect("valid TOML");
        assert!(
            !report.is_changed(),
            "unexpected changes: {:?}",
            report.changes
        );
        assert_eq!(report.removals, Vec::<String>::new());
        assert_eq!(report.warnings, Vec::<String>::new());
        assert_eq!(report.contents, fresh);
    }

    let mut full_client = ClientRequirements::default();
    full_client.json_value = true;
    full_client.url = true;
    for (reqs, path) in [
        (ClientRequirements::default(), None),
        (full_client, Some("../satay-runtime")),
    ] {
        let fresh = client(&options, reqs, path);
        let report = reconcile_client(
            &fresh,
            &options,
            reqs,
            path,
            Some("0.1.0"),
            "../pets-models",
        )
        .expect("valid TOML");
        assert!(
            !report.is_changed(),
            "unexpected changes: {:?}",
            report.changes
        );
        assert_eq!(report.removals, Vec::<String>::new());
        assert_eq!(report.warnings, Vec::<String>::new());
        assert_eq!(report.contents, fresh);
    }
}

#[test]
fn reconcile_models_updates_requirements_while_preserving_custom_sections() {
    let options = SplitOptions::from_base_name("nea").expect("valid package name");
    let existing = format!(
        r#"# Custom top comment

[package]
name = "nea-models"
version = "0.8.0"
edition = "2024"
rust-version = "{RUST_VERSION}"
description = "Weather API models"
license = "MIT OR Apache-2.0"
repository = "https://example.test/nea-rs"

[features]
# keep user default and extra feature forwarding
default = ["serde", "extra"]
extra = []
serde = [
    "dep:serde",
    "satay-model/serde",
    "my-extra/serde",
]

[dependencies]
# keep comments and user features
satay-model = {{ version = "{RUNTIME_VERSION}", default-features = false, features = ["std"] }}
serde = {{ version = "1.0.210", default-features = false, features = ["alloc", "derive", "rc"], optional = true }}
my-extra = {{ version = "0.3", optional = true }}

[dev-dependencies]
insta = "1"

[lints.rust]
missing-docs = "warn"
"#
    );

    let mut reqs = ModelRequirements::default();
    reqs.nutype = true;
    reqs.regex = true;
    reqs.treat_error_as_none = true;
    reqs.url = true;

    let report = reconcile_models(&existing, &options, reqs, None).expect("valid TOML");
    assert!(report.is_changed());
    assert_eq!(report.removals, Vec::<String>::new());
    assert_eq!(report.warnings, Vec::<String>::new());

    // Comments and unrelated sections stay intact.
    assert!(report.contents.contains("# Custom top comment"));
    assert!(report.contents.contains("# keep user default"));
    assert!(report.contents.contains("[dev-dependencies]"));
    assert!(report.contents.contains("[lints.rust]"));

    let doc = parse(&report.contents);
    assert_eq!(doc["package"]["version"].as_str(), Some("0.8.0"));
    assert_eq!(
        doc["package"]["description"].as_str(),
        Some("Weather API models")
    );
    assert_eq!(feature_list(&doc, "default"), ["serde", "extra"]);
    assert_eq!(
        feature_list(&doc, "serde"),
        [
            "dep:serde",
            "satay-model/serde",
            "my-extra/serde",
            "satay-model/json"
        ]
    );
    assert_eq!(
        doc["dependencies"]["serde"]["version"].as_str(),
        Some("1.0.210")
    );
    assert_eq!(
        doc["dependencies"]["my-extra"]["version"].as_str(),
        Some("0.3")
    );

    let model_features = doc["dependencies"]["satay-model"]["features"]
        .as_array()
        .expect("model features")
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>();
    assert_eq!(model_features, ["std", "regex", "url"]);

    let nutype_features = doc["dependencies"]["nutype"]["features"]
        .as_array()
        .expect("nutype features")
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>();
    assert_eq!(nutype_features, ["regex", "serde"]);

    // Subsequent reconcile is a no-op.
    let second = reconcile_models(&report.contents, &options, reqs, None).expect("valid TOML");
    assert!(!second.is_changed(), "{:?}", second.changes);
    assert_eq!(second.contents, report.contents);
}

#[test]
fn reconcile_removes_unused_satay_entries_with_warnings() {
    let options = SplitOptions::from_base_name("pets").expect("valid package name");
    let existing_models = format!(
        r#"[package]
name = "pets-models"
version = "0.5.0"
edition = "2024"
rust-version = "{RUST_VERSION}"

[features]
default = ["serde"]
serde = ["dep:serde", "satay-model/json", "satay-model/serde"]

[dependencies]
satay-model = {{ version = "{RUNTIME_VERSION}", default-features = false, features = ["json", "regex", "url"] }}
serde = {{ version = "1", default-features = false, features = ["alloc", "derive"], optional = true }}

[dependencies.nutype]
version = "0.8"
default-features = false
features = ["regex", "serde"]
"#
    );

    let report = reconcile_models(
        &existing_models,
        &options,
        ModelRequirements::default(),
        None,
    )
    .expect("valid TOML");
    assert!(report.is_changed());
    assert!(
        report.removals.len() >= 5,
        "expected removal warnings for serde/json, nutype, and model features: {:?}",
        report.removals
    );

    let doc = parse(&report.contents);
    assert_eq!(
        feature_list(&doc, "serde"),
        ["dep:serde", "satay-model/serde"]
    );
    assert!(doc["dependencies"].get("nutype").is_none());
    assert!(
        doc["dependencies"]["satay-model"]
            .as_inline_table()
            .expect("inline satay-model")
            .get("features")
            .is_none(),
        "empty managed features key should be removed: {}",
        report.contents
    );

    // Dropping only regex keeps nutype with serde feature.
    let mut nutype_only = ModelRequirements::default();
    nutype_only.nutype = true;
    let partial =
        reconcile_models(&existing_models, &options, nutype_only, None).expect("valid TOML");
    let partial_doc = parse(&partial.contents);
    let nutype_feats = partial_doc["dependencies"]["nutype"]["features"]
        .as_array()
        .expect("nutype features")
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>();
    assert_eq!(nutype_feats, ["serde"]);
    assert!(
        partial
            .removals
            .iter()
            .any(|msg| msg.contains("`regex`") && msg.contains("nutype"))
    );

    // Client also removes unused satay-runtime features while keeping custom ones.
    let existing_client = format!(
        r#"[package]
name = "pets-client"
version = "0.5.0"
edition = "2024"
rust-version = "{RUST_VERSION}"

[features]
default = ["serde", "json"]
serde = ["pets-models/serde", "satay-runtime/serde"]
json = ["serde", "dep:serde", "satay-runtime/json"]

[dependencies]
http = "1"
pets-models = {{ path = "../pets-models", version = "=0.5.0", default-features = false }}
satay-runtime = {{ version = "{RUNTIME_VERSION}", default-features = false, features = ["json", "url", "regex"] }}
serde = {{ version = "1", optional = true }}
"#
    );
    let client_report = reconcile_client(
        &existing_client,
        &options,
        ClientRequirements::default(),
        None,
        Some("0.5.0"),
        "../pets-models",
    )
    .expect("valid TOML");
    assert_eq!(client_report.removals.len(), 2);
    let client_doc = parse(&client_report.contents);
    let rt_feats = client_doc["dependencies"]["satay-runtime"]["features"]
        .as_array()
        .expect("runtime features")
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>();
    assert_eq!(rt_feats, ["regex"]);
}

#[test]
fn reconcile_client_syncs_lockstep_models_version_and_preserves_workspace_root() {
    let options = SplitOptions::from_base_name("nea").expect("valid package name");
    let existing = format!(
        r#"[workspace]
members = ["crates/nea-models"]

[package]
name = "nea-client"
version = "0.8.0"
edition = "2024"
rust-version = "{RUST_VERSION}"

[[example]]
name = "demo"

[features]
default = ["serde", "json"]
serde = ["nea-models/serde", "satay-runtime/serde"]
json = ["serde", "dep:serde", "satay-runtime/json"]

[dependencies]
http = "1"
nea-models = {{ path = "crates/nea-models", version = "=0.7.0", default-features = false }}
satay-runtime = {{ version = "{RUNTIME_VERSION}", default-features = false }}
serde = {{ version = "1", optional = true }}
"#
    );

    let report = reconcile_client(
        &existing,
        &options,
        ClientRequirements::default(),
        None,
        Some("0.8.0"),
        "crates/nea-models",
    )
    .expect("valid TOML");
    assert!(report.is_changed());
    let doc = parse(&report.contents);
    assert_eq!(
        doc["dependencies"]["nea-models"]["version"].as_str(),
        Some("=0.8.0")
    );
    assert_eq!(
        doc["dependencies"]["nea-models"]["path"].as_str(),
        Some("crates/nea-models")
    );
    assert!(doc.get("workspace").is_some());
    assert!(doc.get("example").is_some());

    // When models version is workspace-inherited (None), client version is left alone.
    let kept = reconcile_client(
        &existing,
        &options,
        ClientRequirements::default(),
        None,
        None,
        "crates/nea-models",
    )
    .expect("valid TOML");
    assert!(!kept.is_changed());
}

#[test]
fn reconcile_respects_workspace_inheritance() {
    let options = SplitOptions::from_base_name("pets").expect("valid package name");
    let models_toml = r#"[package]
name = "pets-models"
version.workspace = true
edition.workspace = true
rust-version.workspace = true

[features]
default = ["serde"]
serde = ["dep:serde", "satay-model/serde"]

[dependencies]
nutype = { workspace = true, features = ["serde"] }
satay-model = { workspace = true }
serde = { workspace = true }
"#;
    assert_eq!(read_package_version(models_toml), None);

    let mut reqs = ModelRequirements::default();
    reqs.nutype = true;
    reqs.url = true;
    let report =
        reconcile_models(models_toml, &options, reqs, Some("../satay-model")).expect("valid TOML");
    assert!(report.is_changed());
    assert!(
        report
            .warnings
            .iter()
            .any(|msg| msg.contains("workspace = true") && msg.contains("--model-path")),
        "expected warning when --model-path is ignored for workspace dep: {:?}",
        report.warnings
    );

    let doc = parse(&report.contents);
    assert_eq!(doc["package"]["edition"]["workspace"].as_bool(), Some(true));
    assert_eq!(
        doc["package"]["rust-version"]["workspace"].as_bool(),
        Some(true)
    );
    let model_dep = doc["dependencies"]["satay-model"]
        .as_inline_table()
        .expect("inline satay-model");
    assert_eq!(
        model_dep.get("workspace").and_then(Value::as_bool),
        Some(true)
    );
    assert!(model_dep.get("version").is_none());
    assert!(model_dep.get("path").is_none());
    assert!(model_dep.get("default-features").is_none());
    assert_eq!(
        model_dep["features"]
            .as_array()
            .expect("features")
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>(),
        ["url"]
    );

    let serde_dep = doc["dependencies"]["serde"]
        .as_inline_table()
        .expect("inline serde");
    assert_eq!(
        serde_dep.get("workspace").and_then(Value::as_bool),
        Some(true)
    );
    assert_eq!(
        serde_dep.get("optional").and_then(Value::as_bool),
        Some(true)
    );
    assert!(serde_dep.get("version").is_none());
    assert!(serde_dep.get("default-features").is_none());
}

#[test]
fn reconcile_bumps_older_versions_and_preserves_pins_and_paths() {
    let options = SplitOptions::from_base_name("pets").expect("valid package name");
    let existing = r#"[package]
name = "pets-models"
version = "0.2.0"
edition = "2021"
rust-version = "1.85"

[features]
default = ["serde"]
serde = ["dep:serde", "satay-model/serde"]

[dependencies]
nutype = { version = "0.7", default-features = false, features = ["serde"] }
satay-model = { path = "../local/satay-model", version = "0.16.0", default-features = false }
serde = "0.9" # keep comment
"#;

    let mut reqs = ModelRequirements::default();
    reqs.nutype = true;
    let report = reconcile_models(existing, &options, reqs, None).expect("valid TOML");
    assert!(report.is_changed());
    let doc = parse(&report.contents);
    assert_eq!(doc["package"]["edition"].as_str(), Some("2024"));
    assert_eq!(doc["package"]["rust-version"].as_str(), Some(RUST_VERSION));
    assert_eq!(
        doc["dependencies"]["nutype"]["version"].as_str(),
        Some("0.8")
    );
    assert_eq!(
        doc["dependencies"]["satay-model"]["path"].as_str(),
        Some("../local/satay-model")
    );
    assert_eq!(
        doc["dependencies"]["satay-model"]["version"].as_str(),
        Some(RUNTIME_VERSION)
    );
    assert_eq!(doc["dependencies"]["serde"]["version"].as_str(), Some("1"));
    assert_eq!(
        doc["dependencies"]["serde"]["optional"].as_bool(),
        Some(true)
    );
    assert!(report.contents.contains("# keep comment"));

    // Explicit --model-path replaces version with path.
    let switched = reconcile_models(&report.contents, &options, reqs, Some("../new/satay-model"))
        .expect("valid TOML");
    let switched_doc = parse(&switched.contents);
    assert_eq!(
        switched_doc["dependencies"]["satay-model"]["path"].as_str(),
        Some("../new/satay-model")
    );
    assert!(
        switched_doc["dependencies"]["satay-model"]
            .as_inline_table()
            .expect("inline satay-model")
            .get("version")
            .is_none()
    );

    // Path-only dep without --model-path keeps path untouched.
    let kept_path = reconcile_models(&switched.contents, &options, reqs, None).expect("valid TOML");
    assert!(!kept_path.is_changed(), "{:?}", kept_path.changes);

    // Higher/incompatible dependency version warns rather than downgrading.
    let future_client = format!(
        r#"[package]
name = "pets-client"
version = "0.2.0"
edition = "2024"
rust-version = "1.999.0"

[features]
default = ["serde", "json"]
serde = ["pets-models/serde", "satay-runtime/serde"]
json = ["serde", "dep:serde", "satay-runtime/json"]

[dependencies]
http = "2"
pets-models = {{ path = "../pets-models", version = "=0.2.0", default-features = false }}
satay-runtime = {{ version = "{RUNTIME_VERSION}", default-features = false }}
serde = {{ version = "1.0.210", optional = true }}
"#
    );
    let future_report = reconcile_client(
        &future_client,
        &options,
        ClientRequirements::default(),
        None,
        Some("0.2.0"),
        "../pets-models",
    )
    .expect("valid TOML");
    assert!(!future_report.is_changed(), "{:?}", future_report.changes);
    assert!(
        future_report
            .warnings
            .iter()
            .any(|msg| msg.contains("dependencies.http"))
    );
    let future_doc = parse(&future_report.contents);
    assert_eq!(
        future_doc["package"]["rust-version"].as_str(),
        Some("1.999.0")
    );
    assert_eq!(future_doc["dependencies"]["http"].as_str(), Some("2"));
    assert_eq!(
        future_doc["dependencies"]["serde"]["version"].as_str(),
        Some("1.0.210")
    );
}

#[test]
fn reconcile_preserves_standard_dependency_tables() {
    let options = SplitOptions::from_base_name("pets").expect("valid package name");
    let existing = format!(
        r#"[package]
name = "pets-models"
version = "0.1.0"
edition = "2024"
rust-version = "{RUST_VERSION}"

[features]
default = ["serde"]
serde = ["dep:serde", "satay-model/serde"]

[dependencies.satay-model]
version = "{RUNTIME_VERSION}"
default-features = false

[dependencies.serde]
version = "1"
default-features = false
features = ["alloc", "derive"]
optional = true
"#
    );

    let mut reqs = ModelRequirements::default();
    reqs.url = true;
    let report = reconcile_models(&existing, &options, reqs, None).expect("valid TOML");
    assert!(report.is_changed());
    assert!(report.contents.contains("[dependencies.satay-model]"));
    let doc = parse(&report.contents);
    assert!(doc["dependencies"]["satay-model"].is_table());
    assert_eq!(
        doc["dependencies"]["satay-model"]["features"]
            .as_array()
            .expect("features")
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>(),
        ["url"]
    );
}

#[test]
fn reconcile_handles_snake_case_default_features_without_duplicates() {
    let options = SplitOptions::from_base_name("pets").expect("valid package name");

    // `default_features = false` is already satisfied and left untouched.
    let snake_false = format!(
        r#"[package]
name = "pets-models"
version = "0.1.0"
edition = "2024"
rust-version = "{RUST_VERSION}"

[features]
default = ["serde"]
serde = ["dep:serde", "satay-model/serde"]

[dependencies]
satay-model = {{ version = "{RUNTIME_VERSION}", default_features = false }}
serde = {{ version = "1", default_features = false, features = ["alloc", "derive"], optional = true }}
"#
    );
    let report = reconcile_models(&snake_false, &options, ModelRequirements::default(), None)
        .expect("valid TOML");
    assert!(!report.is_changed(), "{:?}", report.changes);
    assert_eq!(report.contents, snake_false);

    // `default_features = true` is removed and replaced with `default-features = false`.
    let snake_true = snake_false.replace("default_features = false", "default_features = true");
    let fixed = reconcile_models(&snake_true, &options, ModelRequirements::default(), None)
        .expect("valid TOML");
    assert!(fixed.is_changed());
    let doc = parse(&fixed.contents);
    for dep_name in ["satay-model", "serde"] {
        let table = doc["dependencies"][dep_name]
            .as_inline_table()
            .expect("inline dep");
        assert_eq!(
            table.get("default-features").and_then(Value::as_bool),
            Some(false)
        );
        assert!(table.get("default_features").is_none());
    }

    // Duplicate both keys: `default_features` is stripped.
    let both = format!(
        r#"[package]
name = "pets-models"
version = "0.1.0"
edition = "2024"
rust-version = "{RUST_VERSION}"

[features]
default = ["serde"]
serde = ["dep:serde", "satay-model/serde"]

[dependencies]
satay-model = {{ version = "{RUNTIME_VERSION}", default-features = false, default_features = false }}
serde = {{ version = "1", default-features = false, features = ["alloc", "derive"], optional = true }}
"#
    );
    let deduped =
        reconcile_models(&both, &options, ModelRequirements::default(), None).expect("valid TOML");
    assert!(deduped.is_changed());
    let deduped_doc = parse(&deduped.contents);
    let model = deduped_doc["dependencies"]["satay-model"]
        .as_inline_table()
        .expect("inline satay-model");
    assert_eq!(
        model.get("default-features").and_then(Value::as_bool),
        Some(false)
    );
    assert!(model.get("default_features").is_none());
}

#[test]
fn reconcile_preserves_git_runtime_dep_and_strips_git_keys_on_path_override() {
    let options = SplitOptions::from_base_name("pets").expect("valid package name");
    let git_models = format!(
        r#"[package]
name = "pets-models"
version = "0.1.0"
edition = "2024"
rust-version = "{RUST_VERSION}"

[features]
default = ["serde"]
serde = ["dep:serde", "satay-model/serde"]

[dependencies]
satay-model = {{ git = "https://example.test/satay-rs.git", branch = "main", default-features = false }}
serde = {{ version = "1", default-features = false, features = ["alloc", "derive"], optional = true }}
"#
    );

    // Without `--model-path`, git source is preserved without injecting `version`.
    let kept = reconcile_models(&git_models, &options, ModelRequirements::default(), None)
        .expect("valid TOML");
    assert!(!kept.is_changed(), "{:?}", kept.changes);
    assert_eq!(kept.contents, git_models);

    // With `--model-path`, `path` replaces `git`, `branch`, `tag`, `rev`, `version`.
    let overridden = reconcile_models(
        &git_models,
        &options,
        ModelRequirements::default(),
        Some("../satay-model"),
    )
    .expect("valid TOML");
    assert!(overridden.is_changed());
    let doc = parse(&overridden.contents);
    let model = doc["dependencies"]["satay-model"]
        .as_inline_table()
        .expect("inline satay-model");
    assert_eq!(
        model.get("path").and_then(Value::as_str),
        Some("../satay-model")
    );
    for forbidden in ["version", "git", "branch", "tag", "rev"] {
        assert!(model.get(forbidden).is_none(), "unexpected `{forbidden}`");
    }
}

#[test]
fn reconcile_multiline_feature_array_does_not_duplicate_comments() {
    let options = SplitOptions::from_base_name("pets").expect("valid package name");
    let existing = format!(
        r#"[package]
name = "pets-models"
version = "0.1.0"
edition = "2024"
rust-version = "{RUST_VERSION}"

[features]
default = ["serde"]
serde = [
    "dep:serde",
    # extra crate forwarding
    "my-extra/serde",
]

[dependencies]
satay-model = {{ version = "{RUNTIME_VERSION}", default-features = false }}
serde = {{ version = "1", default-features = false, features = ["alloc", "derive"], optional = true }}
"#
    );

    let mut reqs = ModelRequirements::default();
    reqs.treat_error_as_none = true;
    let report = reconcile_models(&existing, &options, reqs, None).expect("valid TOML");
    assert!(report.is_changed());
    assert_eq!(
        report.contents.matches("# extra crate forwarding").count(),
        1,
        "comment should not be duplicated:\n{}",
        report.contents
    );
    let doc = parse(&report.contents);
    assert_eq!(
        feature_list(&doc, "serde"),
        [
            "dep:serde",
            "my-extra/serde",
            "satay-model/json",
            "satay-model/serde"
        ]
    );
}

#[test]
fn reconcile_preserves_inline_comments_on_scalar_updates() {
    let options = SplitOptions::from_base_name("pets").expect("valid package name");
    let existing = r#"[package]
name = "pets-client"
version = "0.2.0"
edition = "2021" # edition note
rust-version = "1.85" # msrv note

[features]
default = ["serde", "json"]
serde = ["pets-models/serde", "satay-runtime/serde"]
json = ["serde", "dep:serde", "satay-runtime/json"]

[dependencies]
http = "0.2" # http note
pets-models = { path = "../pets-models", version = "=0.2.0", default-features = false }
serde = { version = "1", optional = true }

[dependencies.satay-runtime]
version = "0.16.0" # runtime pin note
default-features = false
"#;

    let report = reconcile_client(
        existing,
        &options,
        ClientRequirements::default(),
        None,
        Some("0.2.0"),
        "../pets-models",
    )
    .expect("valid TOML");
    assert!(report.is_changed());
    for comment in [
        "# edition note",
        "# msrv note",
        "# http note",
        "# runtime pin note",
    ] {
        assert!(
            report.contents.contains(comment),
            "lost `{comment}` in:\n{}",
            report.contents
        );
    }
    let doc = parse(&report.contents);
    assert_eq!(doc["package"]["edition"].as_str(), Some("2024"));
    assert_eq!(doc["package"]["rust-version"].as_str(), Some(RUST_VERSION));
    assert_eq!(doc["dependencies"]["http"].as_str(), Some("1"));
    assert_eq!(
        doc["dependencies"]["satay-runtime"]["version"].as_str(),
        Some(RUNTIME_VERSION)
    );
}

#[test]
fn reconcile_handles_dotted_workspace_keys_and_workspace_models_version() {
    let options = SplitOptions::from_base_name("pets").expect("valid package name");
    let dotted_models = r#"[package]
name = "pets-models"
version.workspace = true
edition.workspace = true
rust-version.workspace = true

[features]
default = ["serde"]
serde = ["dep:serde", "satay-model/serde"]

[dependencies]
satay-model.workspace = true
serde.workspace = true
"#;
    let mut reqs = ModelRequirements::default();
    reqs.url = true;
    let report = reconcile_models(dotted_models, &options, reqs, None).expect("valid TOML");
    assert!(report.is_changed());
    let doc = parse(&report.contents);
    assert_eq!(
        doc["dependencies"]["satay-model"]["workspace"].as_bool(),
        Some(true)
    );
    assert_eq!(
        doc["dependencies"]["satay-model"]["features"]
            .as_array()
            .expect("features")
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>(),
        ["url"]
    );
    assert_eq!(
        doc["dependencies"]["serde"]["workspace"].as_bool(),
        Some(true)
    );
    assert_eq!(
        doc["dependencies"]["serde"]["optional"].as_bool(),
        Some(true)
    );

    // Client scaffolded or reconciled when models has `version.workspace = true`
    // omits `version` instead of fabricating `=0.1.0`.
    let fresh_client = parse(&client_with_models_version(
        &options,
        ClientRequirements::default(),
        None,
        None,
        "../pets-models",
    ));
    let fresh_models_dep = fresh_client["dependencies"]["pets-models"]
        .as_inline_table()
        .expect("inline pets-models");
    assert_eq!(
        fresh_models_dep.get("path").and_then(Value::as_str),
        Some("../pets-models")
    );
    assert!(fresh_models_dep.get("version").is_none());

    let missing_models_client = r#"[package]
name = "pets-client"
version.workspace = true
edition.workspace = true
rust-version.workspace = true

[features]
default = ["serde", "json"]
serde = ["pets-models/serde", "satay-runtime/serde"]
json = ["serde", "dep:serde", "satay-runtime/json"]

[dependencies]
http.workspace = true
satay-runtime.workspace = true
serde = { workspace = true, optional = true }
"#;
    let client_report = reconcile_client(
        missing_models_client,
        &options,
        ClientRequirements::default(),
        None,
        None,
        "../pets-models",
    )
    .expect("valid TOML");
    let client_doc = parse(&client_report.contents);
    let models_dep = client_doc["dependencies"]["pets-models"]
        .as_inline_table()
        .expect("inline pets-models");
    assert_eq!(
        models_dep.get("path").and_then(Value::as_str),
        Some("../pets-models")
    );
    assert!(models_dep.get("version").is_none());

    // Build metadata on models `[package].version` is stripped for `=x.y.z`.
    let with_build = parse(&client_with_models_version(
        &options,
        ClientRequirements::default(),
        None,
        Some("0.8.0+20261206"),
        "../pets-models",
    ));
    assert_eq!(
        with_build["dependencies"]["pets-models"]["version"].as_str(),
        Some("=0.8.0")
    );
}

#[test]
fn reconcile_treat_error_as_none_to_json_value_and_package_edge_cases() {
    let options = SplitOptions::from_base_name("pets").expect("valid package name");

    // Transition from `treat_error_as_none` only -> `treat_error_as_none + json_value`:
    // removes `satay-model/json` from `[features].serde` and enables unconditional `json` dep feature.
    let mut lossy = ModelRequirements::default();
    lossy.treat_error_as_none = true;
    let initial = models(&options, lossy, None);

    let mut lossy_and_json = lossy;
    lossy_and_json.json_value = true;
    let report = reconcile_models(&initial, &options, lossy_and_json, None).expect("valid TOML");
    assert!(report.is_changed());
    assert!(
        report
            .removals
            .iter()
            .any(|msg| msg.contains("satay-model/json"))
    );
    let doc = parse(&report.contents);
    assert_eq!(
        feature_list(&doc, "serde"),
        ["dep:serde", "satay-model/serde"]
    );
    assert_eq!(
        doc["dependencies"]["satay-model"]["features"]
            .as_array()
            .expect("features")
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>(),
        ["json"]
    );

    // Missing `[package]` is created cleanly.
    let empty_report =
        reconcile_models("", &options, ModelRequirements::default(), None).expect("valid TOML");
    assert!(empty_report.is_changed());
    let empty_doc = parse(&empty_report.contents);
    assert_eq!(empty_doc["package"]["name"].as_str(), Some("pets-models"));

    // Mismatched `[package].name` warns without overwriting.
    let wrong_name = format!(
        r#"[package]
name = "custom-models"
version = "0.1.0"
edition = "2024"
rust-version = "{RUST_VERSION}"

[features]
default = ["serde"]
serde = ["dep:serde", "satay-model/serde"]

[dependencies]
satay-model = {{ version = "{RUNTIME_VERSION}", default-features = false }}
serde = {{ version = "1", default-features = false, features = ["alloc", "derive"], optional = true }}
"#
    );
    let mismatch = reconcile_models(&wrong_name, &options, ModelRequirements::default(), None)
        .expect("valid TOML");
    assert!(!mismatch.is_changed());
    assert!(
        mismatch
            .warnings
            .iter()
            .any(|msg| msg.contains("custom-models") && msg.contains("pets-models"))
    );
}

#[test]
fn compare_version_req_handles_pins_ranges_and_incompatibilities() {
    assert_eq!(compare_version_req("1", "1"), VersionAction::Keep);
    assert_eq!(compare_version_req("1.0.210", "1"), VersionAction::Keep);
    assert_eq!(compare_version_req("^1.0.210", "1"), VersionAction::Keep);
    assert_eq!(compare_version_req("~1.2.3", "1"), VersionAction::Keep);
    assert_eq!(compare_version_req("=1.0.210", "1"), VersionAction::Keep);
    assert_eq!(
        compare_version_req(">=1.0.210, <2.0", "1"),
        VersionAction::Keep
    );
    assert_eq!(compare_version_req(">1.0.0", "1"), VersionAction::Keep);
    assert_eq!(compare_version_req("1.*", "1"), VersionAction::Keep);

    assert_eq!(compare_version_req("0.9", "1"), VersionAction::Bump);
    assert_eq!(compare_version_req("0.17.7", "0.17.8"), VersionAction::Bump);
    assert_eq!(
        compare_version_req("=0.17.7", "0.17.8"),
        VersionAction::Bump
    );
    assert_eq!(
        compare_version_req("0.17.8-alpha.1", "0.17.8"),
        VersionAction::Bump
    );
    assert_eq!(compare_version_req("0.17", "0.17.8"), VersionAction::Bump);
    assert_eq!(compare_version_req("0.7.0", "0.8"), VersionAction::Bump);

    assert_eq!(
        compare_version_req("2", "1"),
        VersionAction::WarnIncompatible
    );
    assert_eq!(
        compare_version_req(">2.0.0", "1"),
        VersionAction::WarnIncompatible
    );
    assert_eq!(
        compare_version_req("0.18.0", "0.17.8"),
        VersionAction::WarnIncompatible
    );
    assert_eq!(
        compare_version_req(">=0.17.0, <0.17.5", "0.17.8"),
        VersionAction::WarnIncompatible
    );
    assert_eq!(
        compare_version_req("not-a-version", "1"),
        VersionAction::WarnIncompatible
    );
}

#[test]
fn has_workspace_section_detects_workspace_tables_only() {
    assert!(has_workspace_section(
        "[workspace]\nmembers = [\"crates/nea-models\"]\n"
    ));
    assert!(has_workspace_section(
        "[workspace.package]\nversion = \"0.1.0\"\n"
    ));
    assert!(has_workspace_section(
        "workspace.members = [\"crates/nea-models\"]\n"
    ));
    assert!(has_workspace_section(
        "workspace = { members = [\"crates/nea-models\"] }\n"
    ));
    // Unparseable workspace manifests (typos, merge conflicts) are still protected.
    assert!(has_workspace_section(
        "[workspace]\nmembers = [\"crates/nea-models\"]\n<<<<<<< HEAD\n"
    ));
    assert!(has_workspace_section("[workspace\nbroken = true\n"));

    assert!(!has_workspace_section(
        "[package]\nname = \"nea-models\"\nversion.workspace = true\n"
    ));
    assert!(!has_workspace_section(
        "[package]\nname = \"nea-models\"\nversion = \"0.1.0\"\n"
    ));
    assert!(!has_workspace_section("[workspaces]\nfoo = 1\n"));
    assert!(!has_workspace_section(
        "# [workspace]\n[package\nbroken = true\n"
    ));
}

#[test]
fn read_package_version_supports_inline_package_table() {
    assert_eq!(
        read_package_version("package = { name = \"nea-models\", version = \"0.8.0\" }\n")
            .as_deref(),
        Some("0.8.0")
    );
}

#[test]
fn custom_package_names_and_workspace_root_models_path() {
    let options = SplitOptions::new("nea-models", "nea-rs").expect("valid custom names");
    let scaffolded = parse(&client_with_models_version(
        &options,
        ClientRequirements::default(),
        None,
        Some("0.8.0"),
        "crates/nea-models",
    ));
    assert_eq!(scaffolded["package"]["name"].as_str(), Some("nea-rs"));
    assert_eq!(
        scaffolded["dependencies"]["nea-models"]["path"].as_str(),
        Some("crates/nea-models")
    );
    assert_eq!(
        scaffolded["dependencies"]["nea-models"]["version"].as_str(),
        Some("=0.8.0")
    );
    assert_eq!(
        feature_list(&scaffolded, "serde"),
        ["nea-models/serde", "satay-runtime/serde"]
    );

    // Reconciling a root manifest missing `nea-models` inserts it with `crates/nea-models`.
    let root_manifest = format!(
        r#"[workspace]
members = ["crates/nea-models"]

[package]
name = "nea-rs"
version = "0.8.0"
edition = "2024"
rust-version = "{RUST_VERSION}"

[dependencies]
http = "1"
satay-runtime = {{ version = "{RUNTIME_VERSION}", default-features = false }}
serde = {{ version = "1", optional = true }}
"#
    );
    let report = reconcile_client(
        &root_manifest,
        &options,
        ClientRequirements::default(),
        None,
        Some("0.8.0"),
        "crates/nea-models",
    )
    .expect("valid TOML");
    assert!(report.is_changed());
    assert_eq!(report.warnings, Vec::<String>::new());
    let reconciled = parse(&report.contents);
    assert!(reconciled.get("workspace").is_some());
    assert_eq!(
        reconciled["dependencies"]["nea-models"]["path"].as_str(),
        Some("crates/nea-models")
    );
    assert_eq!(
        reconciled["dependencies"]["nea-models"]["version"].as_str(),
        Some("=0.8.0")
    );

    // Equivalent relative path spellings do not trigger a warning.
    let equivalent = report.contents.replace(
        "path = \"crates/nea-models\"",
        "path = \"./crates/nea-models/\"",
    );
    let equiv_report = reconcile_client(
        &equivalent,
        &options,
        ClientRequirements::default(),
        None,
        Some("0.8.0"),
        "crates/nea-models",
    )
    .expect("valid TOML");
    assert!(!equiv_report.is_changed());
    assert_eq!(equiv_report.warnings, Vec::<String>::new());

    // A genuinely mismatched existing `path` warns while leaving the value untouched.
    let stale_path = report
        .contents
        .replace("path = \"crates/nea-models\"", "path = \"../nea-models\"");
    let stale_report = reconcile_client(
        &stale_path,
        &options,
        ClientRequirements::default(),
        None,
        Some("0.8.0"),
        "crates/nea-models",
    )
    .expect("valid TOML");
    assert!(!stale_report.is_changed());
    assert!(
        stale_report
            .warnings
            .iter()
            .any(|msg| msg.contains("dependencies.nea-models.path")
                && msg.contains("../nea-models")
                && msg.contains("crates/nea-models")),
        "expected mismatched path warning, got {:?}",
        stale_report.warnings
    );
    assert!(stale_report.contents.contains("path = \"../nea-models\""));
}
