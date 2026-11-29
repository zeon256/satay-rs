//! `satay generate --split`: the committed fixture matches fresh output, and
//! regeneration keeps scaffolded manifests and prunes only generated files.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const NAME: &str = "satay-split-fixture";
/// `satay-runtime` relative to each committed fixture package.
const RUNTIME_PATH: &str = "../../../../crates/satay-runtime";

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn generate(output: &Path, extra_args: &[&str]) {
    let output_status = Command::new(env!("CARGO_BIN_EXE_satay"))
        .args(["generate", "--split", "--name", NAME, "--rustfmt"])
        .args(["--runtime-path", RUNTIME_PATH])
        .arg("-i")
        .arg(workspace_root().join("tests/fixtures/split.yaml"))
        .arg("-o")
        .arg(output)
        .args(extra_args)
        .output()
        .expect("run satay generate");
    assert!(
        output_status.status.success(),
        "satay generate failed: {}\n{}",
        output_status.status,
        String::from_utf8_lossy(&output_status.stderr)
    );
}

/// Manifest and `src/**` of both packages under `root`, keyed by relative path.
fn generated_tree(root: &Path) -> BTreeMap<PathBuf, String> {
    fn collect(root: &Path, dir: &Path, files: &mut BTreeMap<PathBuf, String>) {
        for entry in fs::read_dir(dir).expect("read generated dir") {
            let path = entry.expect("read generated entry").path();
            if path.is_dir() {
                collect(root, &path, files);
            } else {
                let contents = fs::read_to_string(&path).expect("read generated file");
                files.insert(
                    path.strip_prefix(root).expect("under root").to_owned(),
                    contents,
                );
            }
        }
    }

    let mut files = BTreeMap::new();
    for suffix in ["models", "client"] {
        let package = root.join(format!("{NAME}-{suffix}"));
        let manifest = package.join("Cargo.toml");
        let contents = fs::read_to_string(&manifest).expect("read manifest");
        files.insert(
            manifest.strip_prefix(root).expect("under root").to_owned(),
            contents,
        );
        collect(root, &package.join("src"), &mut files);
    }
    files
}

#[test]
fn committed_fixture_matches_generator() {
    let temp = tempfile::tempdir().expect("create temp dir");
    generate(temp.path(), &[]);

    let committed = generated_tree(&workspace_root().join("tests/fixtures/split"));
    let fresh = generated_tree(temp.path());
    let regenerate = format!(
        "regenerate with `cargo run -p satay-cli -- generate -i tests/fixtures/split.yaml \
         -o tests/fixtures/split --split --name {NAME} --runtime-path {RUNTIME_PATH} \
         --rustfmt --force --prune`"
    );
    assert_eq!(
        committed.keys().collect::<Vec<_>>(),
        fresh.keys().collect::<Vec<_>>(),
        "fixture file set is stale; {regenerate}"
    );
    for (path, contents) in &fresh {
        assert!(
            committed[path] == *contents,
            "`{}` is stale; {regenerate}",
            path.display()
        );
    }
}

#[test]
fn regeneration_keeps_manifests_and_prunes_only_generated_files() {
    let temp = tempfile::tempdir().expect("create temp dir");
    generate(temp.path(), &[]);

    let client = temp.path().join(format!("{NAME}-client"));
    let manifest = client.join("Cargo.toml");
    fs::write(&manifest, "# edited\n").expect("edit manifest");
    let stale = client.join("src/removed_operation/mod.rs");
    fs::create_dir_all(stale.parent().expect("stale parent")).expect("create stale dir");
    fs::write(
        &stale,
        format!(
            "{}\npub fn removed() {{}}\n",
            satay_codegen::GENERATED_HEADER
        ),
    )
    .expect("write stale file");
    let handwritten = client.join("src/handwritten.rs");
    fs::write(&handwritten, "pub fn kept() {}\n").expect("write handwritten file");

    generate(temp.path(), &["--prune"]);
    assert_eq!(
        fs::read_to_string(&manifest).expect("read manifest"),
        "# edited\n"
    );
    assert!(!stale.exists(), "stale generated file is pruned");
    assert!(
        !client.join("src/removed_operation").exists(),
        "emptied directory is removed"
    );
    assert!(handwritten.exists(), "files without the header are kept");

    generate(temp.path(), &["--force"]);
    assert_ne!(
        fs::read_to_string(&manifest).expect("read manifest"),
        "# edited\n"
    );
}

#[test]
fn cli_rejects_invalid_split_flag_combinations() {
    let temp = tempfile::tempdir().expect("create temp dir");
    let spec = workspace_root().join("tests/fixtures/split.yaml");
    let cases: &[&[&str]] = &[
        &["--name", "pets"],
        &["--runtime-path", "../satay-runtime"],
        &["--force"],
        &["--split"],
        &["--split", "--name", "pets", "--lib"],
        &["--split", "--name", "Pets"],
    ];

    for extra_args in cases {
        let status = Command::new(env!("CARGO_BIN_EXE_satay"))
            .arg("generate")
            .arg("-i")
            .arg(&spec)
            .arg("-o")
            .arg(temp.path())
            .args(*extra_args)
            .output()
            .expect("run satay generate");
        assert!(
            !status.status.success(),
            "expected `{extra_args:?}` to fail"
        );
    }
}

#[test]
fn operation_only_json_value_enables_runtime_json_on_client() {
    let temp = tempfile::tempdir().expect("create temp dir");
    let spec_path = temp.path().join("events.yaml");
    fs::write(
        &spec_path,
        "\
openapi: 3.1.0
info:
  title: Events API
  version: 1.0.0
paths:
  /events:
    get:
      operationId: listEvents
      responses:
        '200':
          description: Free-form payload
          content:
            application/json:
              schema: {}
",
    )
    .expect("write spec");

    let out = temp.path().join("out");
    let output_status = Command::new(env!("CARGO_BIN_EXE_satay"))
        .args(["generate", "--split", "--name", "events"])
        .arg("-i")
        .arg(&spec_path)
        .arg("-o")
        .arg(&out)
        .output()
        .expect("run satay generate");
    assert!(
        output_status.status.success(),
        "satay generate failed: {}\n{}",
        output_status.status,
        String::from_utf8_lossy(&output_status.stderr)
    );

    let models_manifest =
        fs::read_to_string(out.join("events-models/Cargo.toml")).expect("read models manifest");
    let client_manifest =
        fs::read_to_string(out.join("events-client/Cargo.toml")).expect("read client manifest");
    assert!(
        !models_manifest.contains("features = [\"json\"]"),
        "models manifest should not enable runtime json: {models_manifest}"
    );
    assert!(
        client_manifest.contains("features = [\"json\"]"),
        "client manifest should enable runtime json for operation JsonValue: {client_manifest}"
    );
}

#[test]
fn single_crate_prune_removes_only_stale_generated_files() {
    let temp = tempfile::tempdir().expect("create temp dir");
    let out = temp.path().join("generated");
    let spec = workspace_root().join("tests/fixtures/split.yaml");

    let stale = out.join("removed_operation/mod.rs");
    fs::create_dir_all(stale.parent().expect("stale parent")).expect("create stale dir");
    fs::write(
        &stale,
        format!(
            "{}\npub fn removed() {{}}\n",
            satay_codegen::GENERATED_HEADER
        ),
    )
    .expect("write stale file");
    let handwritten = out.join("handwritten.rs");
    fs::write(&handwritten, "pub fn kept() {}\n").expect("write handwritten file");

    let output_status = Command::new(env!("CARGO_BIN_EXE_satay"))
        .args(["generate", "--prune"])
        .arg("-i")
        .arg(&spec)
        .arg("-o")
        .arg(&out)
        .output()
        .expect("run satay generate");
    assert!(
        output_status.status.success(),
        "satay generate failed: {}\n{}",
        output_status.status,
        String::from_utf8_lossy(&output_status.stderr)
    );
    assert!(!stale.exists(), "stale generated file is pruned");
    assert!(
        !out.join("removed_operation").exists(),
        "emptied directory is removed"
    );
    assert!(handwritten.exists(), "files without the header are kept");
}
