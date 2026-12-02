use satay_codegen::{ClientRequirements, ModelRequirements, SplitOptions};
use toml_edit::{DocumentMut, Value};

use crate::manifest::{RUNTIME_VERSION, RUST_VERSION, client, models};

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
    let options = SplitOptions::new("pets").expect("valid package name");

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
    let options = SplitOptions::new("pets").expect("valid package name");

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
    let options = SplitOptions::new("pets").expect("valid package name");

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
