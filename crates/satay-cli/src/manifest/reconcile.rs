//! Surgical reconciliation of Satay-managed sections in existing `--split`
//! `Cargo.toml` manifests.

use std::path::{Component, Path};

use satay_codegen::{ClientRequirements, ModelRequirements, SplitOptions};
use semver::{Op, Version, VersionReq};
use toml_edit::{Array, DocumentMut, InlineTable, Item, Table, Value, value};

use super::{
    EDITION, HTTP_VERSION, NUTYPE_VERSION, PACKAGE_VERSION, RUNTIME_VERSION, RUST_VERSION,
    SERDE_VERSION, array, inline_table_item, runtime_dependency, string_array,
};

const MODEL_MANAGED_FEATURES: &[&str] = &["json", "regex", "url"];
const CLIENT_MANAGED_FEATURES: &[&str] = &["json", "url"];

/// Result of reconciling an existing `Cargo.toml` against current generation
/// requirements.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct ReconcileReport {
    /// Serialized manifest after applying Satay-managed updates.
    pub(crate) contents: String,
    /// Descriptions of each change applied (or needed, in dry-run check mode).
    pub(crate) changes: Vec<String>,
    /// Warnings for Satay-managed entries that were automatically removed.
    pub(crate) removals: Vec<String>,
    /// Warnings for conditions Satay could not automatically update or verify.
    pub(crate) warnings: Vec<String>,
}

impl ReconcileReport {
    pub(crate) fn is_changed(&self) -> bool {
        !self.changes.is_empty()
    }
}

/// Strips `+build` metadata so a `[package].version` can be used in a Cargo
/// `=x.y.z` dependency requirement.
pub(crate) fn lockstep_version(version: &str) -> Option<&str> {
    let stripped = version.split('+').next()?;
    if stripped.is_empty() {
        None
    } else {
        Some(stripped)
    }
}

/// Reports whether `existing` defines a `[workspace]` table (including dotted
/// subtables such as `[workspace.package]`).
///
/// Falls back to a conservative line scan when `existing` cannot be parsed as
/// valid TOML so `--force` never destroys a workspace root manifest due to a
/// syntax error or merge conflict marker.
pub(crate) fn has_workspace_section(existing: &str) -> bool {
    match existing.parse::<DocumentMut>() {
        Ok(doc) => doc.get("workspace").is_some_and(Item::is_table_like),
        Err(_) => has_workspace_header_fallback(existing),
    }
}

fn has_workspace_header_fallback(existing: &str) -> bool {
    existing.lines().any(|line| {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            return false;
        }
        if let Some(rest) = trimmed.strip_prefix("[workspace") {
            return rest.is_empty()
                || rest.starts_with(']')
                || rest.starts_with('.')
                || rest.starts_with(char::is_whitespace);
        }
        if let Some(rest) = trimmed.strip_prefix("workspace") {
            let rest = rest.trim_start();
            return rest.starts_with('=') || rest.starts_with('.');
        }
        false
    })
}

/// Reads `[package].version` from a manifest if it is a concrete string.
///
/// Returns `None` if the manifest cannot be parsed, lacks `[package].version`,
/// or inherits the version via `version.workspace = true`.
pub(crate) fn read_package_version(existing: &str) -> Option<String> {
    let doc: DocumentMut = existing.parse().ok()?;
    doc.get("package")?
        .as_table_like()?
        .get("version")?
        .as_str()
        .map(str::to_owned)
}

/// Surgically reconciles an existing models `Cargo.toml`.
pub(crate) fn reconcile_models(
    existing: &str,
    options: &SplitOptions,
    requirements: ModelRequirements,
    model_path: Option<&str>,
) -> Result<ReconcileReport, toml_edit::TomlError> {
    let mut doc: DocumentMut = existing.parse()?;
    let mut report = ReconcileReport::default();

    reconcile_package(&mut doc, options.models_package(), &mut report);

    let mut serde_required = vec!["dep:serde"];
    let mut serde_removable = vec![];
    if requirements.treat_error_as_none && !requirements.json_value {
        serde_required.push("satay-model/json");
    } else {
        serde_removable.push("satay-model/json");
    }
    serde_required.push("satay-model/serde");

    if let Some(features) = ensure_table(&mut doc, "features", &mut report) {
        ensure_default_feature(features, &["serde"], &mut report);
        reconcile_feature_entries(
            features,
            "serde",
            &serde_required,
            &serde_removable,
            &mut report,
        );
    }

    if let Some(deps) = ensure_table(&mut doc, "dependencies", &mut report) {
        reconcile_models_nutype(deps, requirements, &mut report);
        let model_features = runtime_features(
            requirements.json_value,
            requirements.regex,
            requirements.url,
        );
        reconcile_runtime_dep(
            deps,
            "satay-model",
            model_path,
            "--model-path",
            &model_features,
            MODEL_MANAGED_FEATURES,
            &mut report,
        );
        reconcile_models_serde(deps, &mut report);
    }

    report.contents = doc.to_string();
    Ok(report)
}

/// Surgically reconciles an existing client `Cargo.toml`.
///
/// When `models_version` is `Some(v)`, the sibling models dependency's
/// `version` is synced to `={v}` unless that dependency uses `workspace = true`.
pub(crate) fn reconcile_client(
    existing: &str,
    options: &SplitOptions,
    requirements: ClientRequirements,
    runtime_path: Option<&str>,
    models_version: Option<&str>,
    models_path: &str,
) -> Result<ReconcileReport, toml_edit::TomlError> {
    let mut doc: DocumentMut = existing.parse()?;
    let mut report = ReconcileReport::default();

    let models_pkg = options.models_package();
    let models_serde = format!("{models_pkg}/serde");

    reconcile_package(&mut doc, options.client_package(), &mut report);

    if let Some(features) = ensure_table(&mut doc, "features", &mut report) {
        ensure_default_feature(features, &["serde", "json"], &mut report);
        reconcile_feature_entries(
            features,
            "serde",
            &[models_serde.as_str(), "satay-runtime/serde"],
            &[],
            &mut report,
        );
        reconcile_feature_entries(
            features,
            "json",
            &["serde", "dep:serde", "satay-runtime/json"],
            &[],
            &mut report,
        );
    }

    if let Some(deps) = ensure_table(&mut doc, "dependencies", &mut report) {
        reconcile_client_http(deps, &mut report);
        reconcile_client_models_dep(deps, models_pkg, models_version, models_path, &mut report);
        let rt_features = runtime_features(requirements.json_value, false, requirements.url);
        reconcile_runtime_dep(
            deps,
            "satay-runtime",
            runtime_path,
            "--runtime-path",
            &rt_features,
            CLIENT_MANAGED_FEATURES,
            &mut report,
        );
        reconcile_client_serde(deps, &mut report);
    }

    report.contents = doc.to_string();
    Ok(report)
}

fn ensure_table<'a>(
    doc: &'a mut DocumentMut,
    name: &str,
    report: &mut ReconcileReport,
) -> Option<&'a mut Table> {
    if doc.get(name).is_none() {
        doc[name] = Item::Table(Table::new());
    }
    if let Some(table) = doc[name].as_table_mut() {
        Some(table)
    } else {
        report.warnings.push(format!(
            "`[{name}]` is not a table; skipping reconciliation"
        ));
        None
    }
}

fn reconcile_package(doc: &mut DocumentMut, expected_name: &str, report: &mut ReconcileReport) {
    let created = doc.get("package").is_none();
    let Some(package) = ensure_table(doc, "package", report) else {
        return;
    };

    if created {
        package["name"] = value(expected_name);
        package["version"] = value(PACKAGE_VERSION);
        package["edition"] = value(EDITION);
        package["rust-version"] = value(RUST_VERSION);
        report.changes.push("add `[package]` section".to_owned());
        return;
    }

    match package.get("name") {
        None => {
            package["name"] = value(expected_name);
            report
                .changes
                .push(format!("set `[package].name` to `{expected_name}`"));
        }
        Some(item) => match item.as_str() {
            Some(actual) if actual == expected_name => {}
            Some(actual) => {
                report.warnings.push(format!(
                    "`[package].name` is `{actual}`, expected `{expected_name}`"
                ));
            }
            None => {
                report
                    .warnings
                    .push("`[package].name` is not a string".to_owned());
            }
        },
    }

    reconcile_edition(package, report);
    reconcile_rust_version(package, report);
}

fn reconcile_edition(package: &mut Table, report: &mut ReconcileReport) {
    let target: u32 = EDITION.parse().expect("EDITION is a valid year");
    match package.get("edition") {
        None => {
            package["edition"] = value(EDITION);
            report
                .changes
                .push(format!("set `[package].edition` to `{EDITION}`"));
        }
        Some(item) if is_workspace_inherited(item) => {}
        Some(item) => match item.as_str().and_then(|s| s.parse::<u32>().ok()) {
            Some(actual) if actual < target => {
                set_table_value(package, "edition", Value::from(EDITION));
                report.changes.push(format!(
                    "bump `[package].edition` from `{actual}` to `{EDITION}`"
                ));
            }
            Some(_) => {}
            None => {
                report
                    .warnings
                    .push("`[package].edition` is not a recognized edition string".to_owned());
            }
        },
    }
}

fn reconcile_rust_version(package: &mut Table, report: &mut ReconcileReport) {
    let target = parse_rust_version(RUST_VERSION).expect("RUST_VERSION is valid semver");
    match package.get("rust-version") {
        None => {
            package["rust-version"] = value(RUST_VERSION);
            report
                .changes
                .push(format!("set `[package].rust-version` to `{RUST_VERSION}`"));
        }
        Some(item) if is_workspace_inherited(item) => {}
        Some(item) => match item.as_str() {
            Some(raw) => match parse_rust_version(raw) {
                Some(actual) if actual < target => {
                    let msg =
                        format!("bump `[package].rust-version` from `{raw}` to `{RUST_VERSION}`");
                    set_table_value(package, "rust-version", Value::from(RUST_VERSION));
                    report.changes.push(msg);
                }
                Some(_) => {}
                None => {
                    report.warnings.push(format!(
                        "`[package].rust-version` (`{raw}`) could not be parsed as a version"
                    ));
                }
            },
            None => {
                report
                    .warnings
                    .push("`[package].rust-version` is not a string".to_owned());
            }
        },
    }
}

fn ensure_default_feature(
    features: &mut Table,
    default_entries: &[&str],
    report: &mut ReconcileReport,
) {
    if features.get("default").is_none() {
        features["default"] = string_array(default_entries);
        report.changes.push(format!(
            "add `[features].default` = [{}]",
            format_str_list(default_entries)
        ));
    }
}

fn reconcile_feature_entries(
    features: &mut Table,
    name: &str,
    required: &[&str],
    removable: &[&str],
    report: &mut ReconcileReport,
) {
    if features.get(name).is_none() {
        features[name] = string_array(required);
        report.changes.push(format!(
            "add `[features].{name}` = [{}]",
            format_str_list(required)
        ));
        return;
    }

    let Some(arr) = features[name].as_array_mut() else {
        report
            .warnings
            .push(format!("`[features].{name}` is not an array; skipping"));
        return;
    };

    for &entry in removable {
        if remove_string_entry(arr, entry) {
            let msg = format!("remove unused entry `{entry}` from `[features].{name}`");
            report.changes.push(msg.clone());
            report.removals.push(msg);
        }
    }

    for &entry in required {
        if !array_contains(arr, entry) {
            push_string_entry(arr, entry);
            report
                .changes
                .push(format!("add `{entry}` to `[features].{name}`"));
        }
    }
}

fn reconcile_models_nutype(
    deps: &mut Table,
    requirements: ModelRequirements,
    report: &mut ReconcileReport,
) {
    if !requirements.nutype && !requirements.regex {
        if deps.remove("nutype").is_some() {
            let msg = "remove unused dependency `nutype`".to_owned();
            report.changes.push(msg.clone());
            report.removals.push(msg);
        }
        return;
    }

    let required_features: &[&str] = if requirements.regex {
        &["regex", "serde"]
    } else {
        &["serde"]
    };
    let removable_features: &[&str] = if requirements.regex { &[] } else { &["regex"] };

    if deps.get("nutype").is_none() {
        let mut nutype = InlineTable::new();
        nutype.insert("version", Value::from(NUTYPE_VERSION));
        nutype.insert("default-features", Value::from(false));
        nutype.insert("features", Value::Array(array(required_features)));
        deps["nutype"] = inline_table_item(nutype);
        report.changes.push("add dependency `nutype`".to_owned());
        return;
    }

    let Some(mut dep) = promote_dep_to_table(deps, "nutype", report) else {
        return;
    };
    let workspace = dep.is_workspace_inherited();
    if !workspace {
        reconcile_dep_version(&mut dep, "nutype", NUTYPE_VERSION, report);
        reconcile_default_features_false(&mut dep, "nutype", report);
    }
    reconcile_dep_features(
        &mut dep,
        "nutype",
        required_features,
        removable_features,
        false,
        report,
    );
    dep.finish_if_inline();
}

fn reconcile_runtime_dep(
    deps: &mut Table,
    dep_name: &str,
    path_override: Option<&str>,
    path_flag: &str,
    required_features: &[&str],
    managed_features: &[&str],
    report: &mut ReconcileReport,
) {
    if deps.get(dep_name).is_none() {
        deps[dep_name] = runtime_dependency(
            path_override,
            required_features.contains(&"json"),
            required_features.contains(&"regex"),
            required_features.contains(&"url"),
        );
        report.changes.push(format!("add dependency `{dep_name}`"));
        return;
    }

    let Some(mut dep) = promote_dep_to_table(deps, dep_name, report) else {
        return;
    };
    let workspace = dep.is_workspace_inherited();
    if workspace {
        if path_override.is_some() {
            report.warnings.push(format!(
                "`dependencies.{dep_name}` uses `workspace = true`; ignoring `{path_flag}`"
            ));
        }
    } else {
        reconcile_runtime_source(&mut dep, dep_name, path_override, report);
        reconcile_default_features_false(&mut dep, dep_name, report);
    }

    let removable = managed_features
        .iter()
        .copied()
        .filter(|feat| !required_features.contains(feat))
        .collect::<Vec<&str>>();
    reconcile_dep_features(
        &mut dep,
        dep_name,
        required_features,
        &removable,
        true,
        report,
    );
    dep.finish_if_inline();
}

fn reconcile_runtime_source(
    dep: &mut DepTableMut<'_>,
    dep_name: &str,
    path_override: Option<&str>,
    report: &mut ReconcileReport,
) {
    if let Some(path) = path_override {
        let needs_path = dep.get_str("path") != Some(path);
        if needs_path {
            dep.insert_value("path", Value::from(path));
            report
                .changes
                .push(format!("set `dependencies.{dep_name}.path` to `{path}`"));
        }
        for key in ["version", "git", "branch", "tag", "rev"] {
            if dep.remove(key).is_some() {
                report.changes.push(format!(
                    "remove `dependencies.{dep_name}.{key}` (replaced by `path`)"
                ));
            }
        }
    } else if dep.contains_key("version") {
        reconcile_dep_version(dep, dep_name, RUNTIME_VERSION, report);
    } else if !dep.contains_key("path") && !dep.contains_key("git") {
        dep.insert_value("version", Value::from(RUNTIME_VERSION));
        report.changes.push(format!(
            "set `dependencies.{dep_name}.version` to `{RUNTIME_VERSION}`"
        ));
    }
}

fn reconcile_models_serde(deps: &mut Table, report: &mut ReconcileReport) {
    if deps.get("serde").is_none() {
        let mut serde = InlineTable::new();
        serde.insert("version", Value::from(SERDE_VERSION));
        serde.insert("default-features", Value::from(false));
        serde.insert("features", Value::Array(array(&["alloc", "derive"])));
        serde.insert("optional", Value::from(true));
        deps["serde"] = inline_table_item(serde);
        report.changes.push("add dependency `serde`".to_owned());
        return;
    }

    let Some(mut dep) = promote_dep_to_table(deps, "serde", report) else {
        return;
    };
    let workspace = dep.is_workspace_inherited();
    if !workspace {
        reconcile_dep_version(&mut dep, "serde", SERDE_VERSION, report);
        reconcile_default_features_false(&mut dep, "serde", report);
    }
    reconcile_dep_features(&mut dep, "serde", &["alloc", "derive"], &[], false, report);
    reconcile_optional_true(&mut dep, "serde", report);
    dep.finish_if_inline();
}

fn reconcile_client_http(deps: &mut Table, report: &mut ReconcileReport) {
    let Some(item) = deps.get("http") else {
        deps["http"] = value(HTTP_VERSION);
        report.changes.push("add dependency `http`".to_owned());
        return;
    };

    if let Some(existing) = item.as_str() {
        match compare_version_req(existing, HTTP_VERSION) {
            VersionAction::Keep => {}
            VersionAction::Bump => {
                let msg = format!("bump `dependencies.http` from `{existing}` to `{HTTP_VERSION}`");
                set_table_value(deps, "http", Value::from(HTTP_VERSION));
                report.changes.push(msg);
            }
            VersionAction::WarnIncompatible => {
                report.warnings.push(format!(
                    "`dependencies.http` version `{existing}` does not match target `{HTTP_VERSION}`; leaving untouched"
                ));
            }
        }
        return;
    }

    let Some(mut dep) = promote_dep_to_table(deps, "http", report) else {
        return;
    };
    if !dep.is_workspace_inherited() {
        reconcile_dep_version(&mut dep, "http", HTTP_VERSION, report);
    }
    dep.finish_if_inline();
}

fn reconcile_client_models_dep(
    deps: &mut Table,
    models_pkg: &str,
    models_version: Option<&str>,
    default_path: &str,
    report: &mut ReconcileReport,
) {
    let lockstep = models_version.and_then(lockstep_version);
    if deps.get(models_pkg).is_none() {
        let mut models_dep = InlineTable::new();
        models_dep.insert("path", Value::from(default_path));
        if let Some(ver) = lockstep {
            models_dep.insert("version", Value::from(format!("={ver}")));
        }
        models_dep.insert("default-features", Value::from(false));
        deps[models_pkg] = inline_table_item(models_dep);
        report
            .changes
            .push(format!("add dependency `{models_pkg}`"));
        return;
    }

    let Some(mut dep) = promote_dep_to_table(deps, models_pkg, report) else {
        return;
    };
    if !dep.is_workspace_inherited() {
        if let Some(existing_path) = dep.get_str("path") {
            if normalize_cargo_path(existing_path) != normalize_cargo_path(default_path) {
                report.warnings.push(format!(
                    "`dependencies.{models_pkg}.path` is `{existing_path}`, expected `{default_path}`; leaving untouched"
                ));
            }
        } else if !dep.contains_key("git") {
            dep.insert_value("path", Value::from(default_path));
            report.changes.push(format!(
                "set `dependencies.{models_pkg}.path` to `{default_path}`"
            ));
        }
        if let Some(ver) = lockstep {
            let expected = format!("={ver}");
            if dep.get_str("version") != Some(expected.as_str()) {
                let previous = dep.get_str("version").map(str::to_owned);
                dep.insert_value("version", Value::from(expected.as_str()));
                match previous {
                    Some(old) => report.changes.push(format!(
                        "sync `dependencies.{models_pkg}.version` from `{old}` to `{expected}`"
                    )),
                    None => report.changes.push(format!(
                        "set `dependencies.{models_pkg}.version` to `{expected}`"
                    )),
                }
            }
        }
        reconcile_default_features_false(&mut dep, models_pkg, report);
    }
    dep.finish_if_inline();
}

fn reconcile_client_serde(deps: &mut Table, report: &mut ReconcileReport) {
    if deps.get("serde").is_none() {
        let mut serde = InlineTable::new();
        serde.insert("version", Value::from(SERDE_VERSION));
        serde.insert("optional", Value::from(true));
        deps["serde"] = inline_table_item(serde);
        report.changes.push("add dependency `serde`".to_owned());
        return;
    }

    let Some(mut dep) = promote_dep_to_table(deps, "serde", report) else {
        return;
    };
    if !dep.is_workspace_inherited() {
        reconcile_dep_version(&mut dep, "serde", SERDE_VERSION, report);
    }
    reconcile_optional_true(&mut dep, "serde", report);
    dep.finish_if_inline();
}

fn reconcile_dep_version(
    dep: &mut DepTableMut<'_>,
    dep_name: &str,
    target: &str,
    report: &mut ReconcileReport,
) {
    match dep.get_value("version") {
        None => {
            if !dep.contains_key("path") && !dep.contains_key("git") {
                dep.insert_value("version", Value::from(target));
                report.changes.push(format!(
                    "set `dependencies.{dep_name}.version` to `{target}`"
                ));
            }
        }
        Some(val) => match val.as_str() {
            Some(existing) => match compare_version_req(existing, target) {
                VersionAction::Keep => {}
                VersionAction::Bump => {
                    let old = existing.to_owned();
                    dep.insert_value("version", Value::from(target));
                    report.changes.push(format!(
                        "bump `dependencies.{dep_name}.version` from `{old}` to `{target}`"
                    ));
                }
                VersionAction::WarnIncompatible => {
                    report.warnings.push(format!(
                        "`dependencies.{dep_name}.version` (`{existing}`) does not match target `{target}`; leaving untouched"
                    ));
                }
            },
            None => {
                report.warnings.push(format!(
                    "`dependencies.{dep_name}.version` is not a string; leaving untouched"
                ));
            }
        },
    }
}

fn reconcile_default_features_false(
    dep: &mut DepTableMut<'_>,
    dep_name: &str,
    report: &mut ReconcileReport,
) {
    let kebab = dep.get_bool("default-features");
    let snake = dep.get_bool("default_features");
    if kebab == Some(false) && !dep.contains_key("default_features") {
        return;
    }
    if snake == Some(false) && !dep.contains_key("default-features") {
        return;
    }
    if dep.remove("default_features").is_some() && kebab == Some(false) {
        report.changes.push(format!(
            "remove duplicate `dependencies.{dep_name}.default_features`"
        ));
        return;
    }
    dep.insert_value("default-features", Value::from(false));
    report.changes.push(format!(
        "set `dependencies.{dep_name}.default-features` = false"
    ));
}

fn reconcile_optional_true(
    dep: &mut DepTableMut<'_>,
    dep_name: &str,
    report: &mut ReconcileReport,
) {
    if dep.get_bool("optional") != Some(true) {
        dep.insert_value("optional", Value::from(true));
        report
            .changes
            .push(format!("set `dependencies.{dep_name}.optional` = true"));
    }
}

fn reconcile_dep_features(
    dep: &mut DepTableMut<'_>,
    dep_name: &str,
    required: &[&str],
    removable: &[&str],
    remove_when_empty: bool,
    report: &mut ReconcileReport,
) {
    if !dep.contains_key("features") {
        if !required.is_empty() {
            dep.insert_value("features", Value::Array(array(required)));
            report.changes.push(format!(
                "set `dependencies.{dep_name}.features` = [{}]",
                format_str_list(required)
            ));
        }
        return;
    }

    let Some(arr) = dep.features_array_mut() else {
        report.warnings.push(format!(
            "`dependencies.{dep_name}.features` is not an array; skipping"
        ));
        return;
    };

    let mut changed = false;
    for &entry in removable {
        if remove_string_entry(arr, entry) {
            let msg = format!("remove unused feature `{entry}` from `dependencies.{dep_name}`");
            report.changes.push(msg.clone());
            report.removals.push(msg);
            changed = true;
        }
    }

    for &entry in required {
        if !array_contains(arr, entry) {
            push_string_entry(arr, entry);
            report.changes.push(format!(
                "add feature `{entry}` to `dependencies.{dep_name}`"
            ));
            changed = true;
        }
    }

    let is_empty = arr.is_empty();
    if changed {
        dep.mark_modified();
        if remove_when_empty && is_empty {
            dep.remove("features");
        }
    }
}

enum DepTableMut<'a> {
    Inline {
        table: &'a mut InlineTable,
        modified: bool,
    },
    Table(&'a mut Table),
}

impl DepTableMut<'_> {
    fn is_workspace_inherited(&self) -> bool {
        self.get_bool("workspace") == Some(true)
    }

    fn contains_key(&self, key: &str) -> bool {
        match self {
            Self::Inline { table, .. } => table.contains_key(key),
            Self::Table(table) => table.contains_key(key),
        }
    }

    fn get_value(&self, key: &str) -> Option<&Value> {
        match self {
            Self::Inline { table, .. } => table.get(key),
            Self::Table(table) => table.get(key).and_then(Item::as_value),
        }
    }

    fn get_str(&self, key: &str) -> Option<&str> {
        self.get_value(key).and_then(Value::as_str)
    }

    fn get_bool(&self, key: &str) -> Option<bool> {
        self.get_value(key).and_then(Value::as_bool)
    }

    fn insert_value(&mut self, key: &str, val: Value) {
        match self {
            Self::Inline { table, modified } => {
                table.insert(key, val);
                *modified = true;
            }
            Self::Table(table) => {
                set_table_value(table, key, val);
            }
        }
    }

    fn remove(&mut self, key: &str) -> Option<()> {
        match self {
            Self::Inline { table, modified } => {
                let removed = table.remove(key).is_some();
                if removed {
                    *modified = true;
                    Some(())
                } else {
                    None
                }
            }
            Self::Table(table) => table.remove(key).map(|_| ()),
        }
    }

    fn mark_modified(&mut self) {
        if let Self::Inline { modified, .. } = self {
            *modified = true;
        }
    }

    fn features_array_mut(&mut self) -> Option<&mut Array> {
        match self {
            Self::Inline { table, .. } => table.get_mut("features")?.as_array_mut(),
            Self::Table(table) => table.get_mut("features")?.as_array_mut(),
        }
    }

    fn finish_if_inline(self) {
        if let Self::Inline { table, modified } = self
            && modified
        {
            table.fmt();
        }
    }
}

/// Ensures `deps[name]` is a table or inline table, promoting string shorthand
/// `"x.y"` to `{ version = "x.y" }` while preserving trailing line comments.
fn promote_dep_to_table<'a>(
    deps: &'a mut Table,
    name: &str,
    report: &mut ReconcileReport,
) -> Option<DepTableMut<'a>> {
    let promoted = if let Some(val) = deps.get(name).and_then(Item::as_value)
        && let Some(ver) = val.as_str()
    {
        let decor = val.decor().clone();
        let mut inline = InlineTable::new();
        inline.insert("version", Value::from(ver));
        inline.fmt();
        let mut new_val = Value::InlineTable(inline);
        *new_val.decor_mut() = decor;
        Some(new_val)
    } else {
        None
    };

    let was_promoted = promoted.is_some();
    if let Some(new_val) = promoted {
        deps[name] = Item::Value(new_val);
    }

    match deps.get_mut(name) {
        Some(Item::Value(Value::InlineTable(table))) => Some(DepTableMut::Inline {
            table,
            modified: was_promoted,
        }),
        Some(Item::Table(table)) => Some(DepTableMut::Table(table)),
        _ => {
            report.warnings.push(format!(
                "`dependencies.{name}` is not a version string or table; skipping"
            ));
            None
        }
    }
}

fn is_workspace_inherited(item: &Item) -> bool {
    match item {
        Item::Value(Value::InlineTable(table)) => {
            table.get("workspace").and_then(Value::as_bool) == Some(true)
        }
        Item::Table(table) => table.get("workspace").and_then(Item::as_bool) == Some(true),
        _ => false,
    }
}

fn runtime_features(json: bool, regex: bool, url: bool) -> Vec<&'static str> {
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
    features
}

fn array_contains(arr: &Array, target: &str) -> bool {
    arr.iter().any(|val| val.as_str() == Some(target))
}

fn remove_string_entry(arr: &mut Array, target: &str) -> bool {
    let mut removed = false;
    let mut idx = 0;
    while idx < arr.len() {
        if arr.get(idx).and_then(Value::as_str) == Some(target) {
            arr.remove(idx);
            removed = true;
        } else {
            idx += 1;
        }
    }
    if removed && let Some(first) = arr.get_mut(0) {
        // Avoid leading space when the first item was removed from a single-line array.
        let prefix = first.decor().prefix().and_then(|raw| raw.as_str());
        if prefix == Some(" ") {
            first.decor_mut().set_prefix("");
        }
    }
    removed
}

fn set_table_value(table: &mut Table, key: &str, mut val: Value) {
    if let Some(old) = table.get(key).and_then(Item::as_value) {
        *val.decor_mut() = old.decor().clone();
    }
    table[key] = Item::Value(val);
}

fn push_string_entry(arr: &mut Array, entry: &str) {
    let multiline_prefix = arr
        .iter()
        .filter_map(|val| val.decor().prefix().and_then(|p| p.as_str()))
        .filter_map(multiline_indent)
        .last();
    arr.push(entry);
    let len = arr.len();
    if let Some(last) = arr.get_mut(len - 1) {
        if let Some(prefix) = multiline_prefix {
            last.decor_mut().set_prefix(prefix);
        } else if len == 1 {
            last.decor_mut().set_prefix("");
        }
    }
}

/// Extracts only the trailing newline and indentation from a multiline TOML
/// prefix so preceding `# comment` lines are not duplicated on appended items.
fn multiline_indent(prefix: &str) -> Option<String> {
    let nl = prefix.rfind('\n')?;
    let indent = &prefix[nl + 1..];
    if !indent.chars().all(|c| c == ' ' || c == '\t') {
        return None;
    }
    let line_ending = if nl > 0 && prefix.as_bytes()[nl - 1] == b'\r' {
        "\r\n"
    } else {
        "\n"
    };
    Some(format!("{line_ending}{indent}"))
}

fn format_str_list(entries: &[&str]) -> String {
    entries
        .iter()
        .map(|entry| format!("\"{entry}\""))
        .collect::<Vec<_>>()
        .join(", ")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VersionAction {
    Keep,
    Bump,
    WarnIncompatible,
}

pub(crate) fn compare_version_req(existing: &str, target: &str) -> VersionAction {
    let target_req = VersionReq::parse(target).expect("target version req is valid semver");
    let target_min = comparator_min_version(&target_req.comparators[0]);

    let Ok(existing_req) = VersionReq::parse(existing) else {
        return VersionAction::WarnIncompatible;
    };

    if existing_req.comparators.len() == 1 {
        let comp = &existing_req.comparators[0];
        if matches!(comp.op, Op::Caret | Op::Exact | Op::Tilde | Op::GreaterEq) {
            let existing_min = comparator_min_version(comp);
            return if target_req.matches(&existing_min) {
                VersionAction::Keep
            } else if existing_min < target_min {
                VersionAction::Bump
            } else {
                VersionAction::WarnIncompatible
            };
        }
    }

    if existing_req.matches(&target_min) {
        return VersionAction::Keep;
    }

    for comp in &existing_req.comparators {
        if let Some(probe) = comparator_lower_probe(comp)
            && existing_req.matches(&probe)
            && target_req.matches(&probe)
        {
            return VersionAction::Keep;
        }
    }

    VersionAction::WarnIncompatible
}

fn comparator_lower_probe(comp: &semver::Comparator) -> Option<Version> {
    match comp.op {
        Op::Caret | Op::Exact | Op::Tilde | Op::GreaterEq => Some(comparator_min_version(comp)),
        Op::Greater => {
            let version = match (comp.minor, comp.patch) {
                (Some(minor), Some(patch)) => Version::new(comp.major, minor, patch + 1),
                (Some(minor), None) => Version::new(comp.major, minor + 1, 0),
                (None, _) => Version::new(comp.major + 1, 0, 0),
            };
            Some(version)
        }
        _ => None,
    }
}

fn comparator_min_version(comp: &semver::Comparator) -> Version {
    let mut version = Version::new(comp.major, comp.minor.unwrap_or(0), comp.patch.unwrap_or(0));
    version.pre = comp.pre.clone();
    version
}

fn normalize_cargo_path(raw: &str) -> String {
    let normalized_sep = raw.replace('\\', "/");
    let mut parts = vec![];
    let mut rooted = false;
    for component in Path::new(&normalized_sep).components() {
        match component {
            Component::Prefix(prefix) => {
                parts.push(prefix.as_os_str().to_string_lossy().into_owned());
            }
            Component::RootDir => rooted = true,
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(parts.last().map(String::as_str), Some(last) if last != "..") {
                    parts.pop();
                } else if !rooted {
                    parts.push("..".to_owned());
                }
            }
            Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
        }
    }
    let joined = parts.join("/");
    if rooted {
        format!("/{joined}")
    } else if joined.is_empty() {
        ".".to_owned()
    } else {
        joined
    }
}

fn parse_rust_version(raw: &str) -> Option<Version> {
    let mut parts = raw.split('.');
    let major: u64 = parts.next()?.parse().ok()?;
    let minor: u64 = parts.next()?.parse().ok()?;
    let patch: u64 = match parts.next() {
        Some(p) => p.parse().ok()?,
        None => 0,
    };
    if parts.next().is_some() {
        return None;
    }
    Some(Version::new(major, minor, patch))
}
