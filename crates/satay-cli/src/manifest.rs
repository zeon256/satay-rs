//! Cargo manifests scaffolded for `--split` packages.

use satay_codegen::{ClientRequirements, ModelRequirements, SplitOptions};
use toml_edit::{Array, DocumentMut, InlineTable, Item, Table, Value, value};

/// Minimum Rust version written to scaffolded manifests; tracks the
/// workspace MSRV.
pub(crate) const RUST_VERSION: &str = env!("CARGO_PKG_RUST_VERSION");
/// Initial version of scaffolded packages.
const PACKAGE_VERSION: &str = "0.1.0";
/// `satay-model` and `satay-runtime` version the generated code targets.
pub(crate) const RUNTIME_VERSION: &str = env!("CARGO_PKG_VERSION");

const HEADER: &str =
    "# Scaffolded by satay. Regeneration keeps this file unless run with `--force`.\n\n";

/// Renders the `<name>-models` manifest.
///
/// `model_path` replaces the crates.io `satay-model` dependency with a
/// path dependency, written verbatim.
pub(crate) fn models(
    options: &SplitOptions,
    requirements: ModelRequirements,
    model_path: Option<&str>,
) -> String {
    let mut doc = base_manifest(&options.models_package());

    let mut serde_features = vec!["dep:serde"];
    if requirements.treat_error_as_none && !requirements.json_value {
        serde_features.push("satay-model/json");
    }
    serde_features.push("satay-model/serde");

    let mut features = Table::new();
    features["default"] = string_array(&["serde"]);
    features["serde"] = string_array(&serde_features);
    doc["features"] = Item::Table(features);

    let mut dependencies = Table::new();
    // `nutype` rejects `derive(Serialize)` at expansion time without its
    // `serde` feature, even behind a disabled `cfg_attr`.
    if requirements.regex {
        let mut nutype = InlineTable::new();
        nutype.insert("version", Value::from("0.8"));
        nutype.insert("default-features", Value::from(false));
        nutype.insert("features", Value::Array(array(&["regex", "serde"])));
        dependencies["nutype"] = inline_table_item(nutype);
    } else if requirements.nutype {
        let mut nutype = InlineTable::new();
        nutype.insert("version", Value::from("0.8"));
        nutype.insert("default-features", Value::from(false));
        nutype.insert("features", Value::Array(array(&["serde"])));
        dependencies["nutype"] = inline_table_item(nutype);
    }
    dependencies["satay-model"] = runtime_dependency(
        model_path,
        requirements.json_value,
        requirements.regex,
        requirements.url,
    );
    let mut serde = InlineTable::new();
    serde.insert("version", Value::from("1"));
    serde.insert("default-features", Value::from(false));
    serde.insert("features", Value::Array(array(&["alloc", "derive"])));
    serde.insert("optional", Value::from(true));
    dependencies["serde"] = inline_table_item(serde);
    doc["dependencies"] = Item::Table(dependencies);

    doc.to_string()
}

/// Renders the `<name>-client` manifest, which depends on the sibling
/// models package in lockstep.
pub(crate) fn client(
    options: &SplitOptions,
    requirements: ClientRequirements,
    runtime_path: Option<&str>,
) -> String {
    let models_pkg = options.models_package();
    let models_serde = format!("{models_pkg}/serde");
    let mut doc = base_manifest(&options.client_package());

    let mut features = Table::new();
    features["default"] = string_array(&["serde", "json"]);
    features["serde"] = string_array(&[models_serde.as_str(), "satay-runtime/serde"]);
    features["json"] = string_array(&["serde", "dep:serde", "satay-runtime/json"]);
    doc["features"] = Item::Table(features);

    let mut dependencies = Table::new();
    dependencies["http"] = value("1");
    let mut models_dep = InlineTable::new();
    models_dep.insert("path", Value::from(format!("../{models_pkg}")));
    models_dep.insert("version", Value::from(format!("={PACKAGE_VERSION}")));
    models_dep.insert("default-features", Value::from(false));
    dependencies[&models_pkg] = inline_table_item(models_dep);
    dependencies["satay-runtime"] = runtime_dependency(
        runtime_path,
        requirements.json_value,
        false,
        requirements.url,
    );
    let mut serde = InlineTable::new();
    serde.insert("version", Value::from("1"));
    serde.insert("optional", Value::from(true));
    dependencies["serde"] = inline_table_item(serde);
    doc["dependencies"] = Item::Table(dependencies);

    doc.to_string()
}

fn base_manifest(name: &str) -> DocumentMut {
    let mut doc = DocumentMut::new();
    let mut package = Table::new();
    package.decor_mut().set_prefix(HEADER);
    package["name"] = value(name);
    package["version"] = value(PACKAGE_VERSION);
    package["edition"] = value("2024");
    package["rust-version"] = value(RUST_VERSION);
    doc["package"] = Item::Table(package);
    doc
}

fn runtime_dependency(path: Option<&str>, json: bool, regex: bool, url: bool) -> Item {
    let mut dep = InlineTable::new();
    match path {
        Some(path) => {
            dep.insert("path", Value::from(path));
        }
        None => {
            dep.insert("version", Value::from(RUNTIME_VERSION));
        }
    }
    dep.insert("default-features", Value::from(false));
    let mut features = vec![];
    if json {
        features.push("json");
    }
    if regex {
        features.push("regex");
    }
    if url {
        features.push("url");
    }
    if !features.is_empty() {
        dep.insert("features", Value::Array(array(&features)));
    }
    inline_table_item(dep)
}

fn inline_table_item(mut table: InlineTable) -> Item {
    table.fmt();
    Item::Value(Value::InlineTable(table))
}

fn string_array(values: &[&str]) -> Item {
    Item::Value(Value::Array(array(values)))
}

fn array(values: &[&str]) -> Array {
    let mut items = Array::new();
    for entry in values {
        items.push(*entry);
    }
    items
}
