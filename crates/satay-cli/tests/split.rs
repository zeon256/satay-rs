//! `satay generate --split`: the committed fixture matches fresh output, and
//! regeneration keeps scaffolded manifests and prunes only generated files.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const NAME: &str = "satay-split-fixture";
/// `satay-model` relative to the committed models fixture package.
const MODEL_PATH: &str = "../../../../crates/satay-model";
/// `satay-runtime` relative to the committed client fixture package.
const RUNTIME_PATH: &str = "../../../../crates/satay-runtime";

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn generate(output: &Path, extra_args: &[&str]) {
    let output_status = Command::new(env!("CARGO_BIN_EXE_satay"))
        .args(["generate", "--split", "--name", NAME, "--rustfmt"])
        .args(["--model-path", MODEL_PATH])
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
         -o tests/fixtures/split --split --name {NAME} --model-path {MODEL_PATH} \
         --runtime-path {RUNTIME_PATH} --rustfmt --force --prune`"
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
        &["--model-path", "../satay-model"],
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

fn generate_split_spec(name: &str, spec: &str, out: &Path, extra_args: &[&str]) {
    let spec_path = out.join(format!("{name}.yaml"));
    fs::create_dir_all(out).expect("create output dir");
    fs::write(&spec_path, spec).expect("write spec");
    let status = Command::new(env!("CARGO_BIN_EXE_satay"))
        .args(["generate", "--split", "--name", name])
        .arg("-i")
        .arg(&spec_path)
        .arg("-o")
        .arg(out)
        .args(extra_args)
        .output()
        .expect("run satay generate");
    assert!(
        status.status.success(),
        "satay generate failed: {}\n{}",
        status.status,
        String::from_utf8_lossy(&status.stderr)
    );
}

#[test]
fn uri_format_enables_url_feature_only_where_used() {
    // Model-only URI enables `satay-model/url`, not `satay-runtime/url`.
    let model_only = tempfile::tempdir().expect("create temp dir");
    generate_split_spec(
        "model-links",
        "\
openapi: 3.1.0
info:
  title: Model Links API
  version: 1.0.0
paths:
  /links:
    get:
      operationId: getLinks
      responses:
        '200':
          description: Links
          content:
            application/json:
              schema:
                $ref: '#/components/schemas/Link'
components:
  schemas:
    Link:
      type: object
      required: [href]
      properties:
        href:
          type: string
          format: uri
",
        model_only.path(),
        &[],
    );
    let models_manifest =
        fs::read_to_string(model_only.path().join("model-links-models/Cargo.toml"))
            .expect("read models manifest");
    let client_manifest =
        fs::read_to_string(model_only.path().join("model-links-client/Cargo.toml"))
            .expect("read client manifest");
    assert!(
        models_manifest.contains("features = [\"url\"]"),
        "models manifest should enable satay-model url: {models_manifest}"
    );
    assert!(
        !client_manifest.contains("features = [\"url\"]"),
        "client manifest should not enable satay-runtime url: {client_manifest}"
    );

    // Operation-only URI enables `satay-runtime/url`, not `satay-model/url`.
    let op_only = tempfile::tempdir().expect("create temp dir");
    generate_split_spec(
        "op-links",
        "\
openapi: 3.1.0
info:
  title: Op Links API
  version: 1.0.0
paths:
  /links:
    get:
      operationId: getLinks
      parameters:
        - name: target
          in: query
          required: true
          schema:
            type: string
            format: uri
      responses:
        '204':
          description: No content
",
        op_only.path(),
        &[],
    );
    let models_manifest = fs::read_to_string(op_only.path().join("op-links-models/Cargo.toml"))
        .expect("read models manifest");
    let client_manifest = fs::read_to_string(op_only.path().join("op-links-client/Cargo.toml"))
        .expect("read client manifest");
    assert!(
        !models_manifest.contains("features = [\"url\"]"),
        "models manifest should not enable satay-model url: {models_manifest}"
    );
    assert!(
        client_manifest.contains("features = [\"url\"]"),
        "client manifest should enable satay-runtime url: {client_manifest}"
    );
}

#[test]
fn split_uri_crate_pair_compiles_across_features() {
    let compiled = tempfile::tempdir().expect("create temp dir");
    let model_crate_path = workspace_root().join("crates/satay-model");
    let runtime_crate_path = workspace_root().join("crates/satay-runtime");
    generate_split_spec(
        "uri-pair",
        "\
openapi: 3.1.0
info:
  title: URI Pair API
  version: 1.0.0
paths:
  /links:
    get:
      operationId: getLinks
      parameters:
        - name: target
          in: query
          required: true
          schema:
            type: string
            format: uri
      responses:
        '200':
          description: Links
          content:
            application/json:
              schema:
                $ref: '#/components/schemas/Links'
components:
  schemas:
    Links:
      type: object
      required: [href, related]
      properties:
        href:
          type: string
          format: uri
        related:
          type: array
          items:
            type: string
            format: uri
        lenient:
          type: string
          format: uri
          x-satay:
            treat-error-as-none: true
        sentinel:
          type: string
          format: uri
          x-satay:
            none-if: ['']
",
        compiled.path(),
        &[
            "--model-path",
            model_crate_path.to_str().expect("utf8 model path"),
            "--runtime-path",
            runtime_crate_path.to_str().expect("utf8 runtime path"),
        ],
    );
    fs::write(
        compiled.path().join("Cargo.toml"),
        "[workspace]\nresolver = \"3\"\nmembers = [\"uri-pair-models\", \"uri-pair-client\"]\n",
    )
    .expect("write temp workspace manifest");
    fs::copy(
        workspace_root().join("Cargo.lock"),
        compiled.path().join("Cargo.lock"),
    )
    .expect("copy workspace Cargo.lock");

    let target_dir = workspace_root().join("target/generated-tests");
    let checks: &[&[&str]] = &[
        &["-p", "uri-pair-models", "--no-default-features"],
        &["-p", "uri-pair-models"],
        &["-p", "uri-pair-client", "--no-default-features"],
        &["-p", "uri-pair-client"],
    ];
    for args in checks {
        let output = Command::new(env!("CARGO"))
            .arg("check")
            .arg("--offline")
            .arg("--quiet")
            .env("CARGO_TARGET_DIR", &target_dir)
            .args(*args)
            .current_dir(compiled.path())
            .output()
            .expect("run cargo check on split URI pair");
        assert!(
            output.status.success(),
            "cargo check {args:?} failed:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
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

const NOSTD_SHAPES_SPEC: &str = "\
openapi: 3.1.0
info:
  title: No-Std Shapes API
  version: 1.0.0
paths:
  /shapes:
    get:
      operationId: getShapes
      responses:
        '200':
          description: Shapes
          content:
            application/json:
              schema:
                $ref: '#/components/schemas/Envelope'
components:
  schemas:
    foo_ab:
      type: string
      pattern: '^[a-z]+$'
    foo_a_b:
      type: string
      pattern: '^[0-9]+$'
    Age:
      type: integer
      minimum: 0
      maximum: 130
    Ratio:
      type: number
      format: double
      exclusiveMinimum: 0.0
      exclusiveMaximum: 1.0
    Tags:
      type: array
      minItems: 1
      items:
        type: string
        minLength: 2
    Status:
      anyOf:
        - type: string
          enum: [active, paused]
        - type: string
    TempRange:
      type: string
      x-satay:
        parse-as: integer-range
    Coords:
      type: object
      required: [lat, lng]
      properties:
        lat:
          type: number
          format: double
        lng:
          type: number
          format: double
    Choice:
      oneOf:
        - $ref: '#/components/schemas/Coords'
        - type: string
    Envelope:
      type: object
      required: [ab, a_b, age, ratio, tags, status, range, coords, choice, updated_at, day, local, hhmm, link]
      properties:
        ab:
          $ref: '#/components/schemas/foo_ab'
        a_b:
          $ref: '#/components/schemas/foo_a_b'
        age:
          $ref: '#/components/schemas/Age'
        ratio:
          $ref: '#/components/schemas/Ratio'
        tags:
          $ref: '#/components/schemas/Tags'
        status:
          $ref: '#/components/schemas/Status'
        range:
          $ref: '#/components/schemas/TempRange'
        coords:
          type: string
          x-satay:
            parse-as: coordinates
            target:
              $ref: '#/components/schemas/Coords'
            fields: [lat, lng]
            delimiter: ','
        choice:
          $ref: '#/components/schemas/Choice'
        updated_at:
          type: string
          format: date-time
        day:
          type: string
          format: date
        local:
          type: string
          x-satay:
            parse-as: naive-datetime
        hhmm:
          type: string
          x-satay:
            parse-as: time
        link:
          type: string
          format: uri
        flag:
          type: string
          x-satay:
            parse-as: bool
            true-values: ['Y']
            false-values: ['N']
            none-if: ['-']
        meta:
          type: object
          additionalProperties:
            type: string
        lenient:
          type: string
          format: date
          x-satay:
            treat-error-as-none: true
";

#[test]
fn split_no_std_models_compile_across_schema_shapes() {
    let compiled = tempfile::tempdir().expect("create temp dir");
    let model_crate_path = workspace_root().join("crates/satay-model");
    let runtime_crate_path = workspace_root().join("crates/satay-runtime");
    generate_split_spec(
        "nostd-shapes",
        NOSTD_SHAPES_SPEC,
        compiled.path(),
        &[
            "--model-path",
            model_crate_path.to_str().expect("utf8 model path"),
            "--runtime-path",
            runtime_crate_path.to_str().expect("utf8 runtime path"),
        ],
    );
    fs::write(
        compiled.path().join("Cargo.toml"),
        "[workspace]\nresolver = \"3\"\nmembers = [\"nostd-shapes-models\", \"nostd-shapes-client\"]\n",
    )
    .expect("write temp workspace manifest");
    fs::copy(
        workspace_root().join("Cargo.lock"),
        compiled.path().join("Cargo.lock"),
    )
    .expect("copy workspace Cargo.lock");

    let target_dir = workspace_root().join("target/generated-tests");
    let checks: &[&[&str]] = &[
        &["-p", "nostd-shapes-models", "--no-default-features"],
        &["-p", "nostd-shapes-models"],
        &["-p", "nostd-shapes-client", "--no-default-features"],
        &["-p", "nostd-shapes-client"],
    ];
    for args in checks {
        let output = Command::new(env!("CARGO"))
            .arg("check")
            .arg("--offline")
            .arg("--quiet")
            .env("CARGO_TARGET_DIR", &target_dir)
            .env("RUSTFLAGS", "-D warnings")
            .args(*args)
            .current_dir(compiled.path())
            .output()
            .expect("run cargo check on no_std shapes split crate");
        assert!(
            output.status.success(),
            "cargo check {args:?} failed:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
