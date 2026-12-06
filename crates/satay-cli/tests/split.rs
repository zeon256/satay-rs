//! `satay generate --split`: the committed fixture matches fresh output, and
//! regeneration keeps scaffolded manifests and prunes only generated files.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const NAME: &str = "satay-split-fixture";
/// `satay-model` relative to the committed models fixture package.
const MODEL_PATH: &str = "../../../../crates/satay-model";
/// `satay-runtime` relative to the committed client fixture package.
const RUNTIME_PATH: &str = "../../../../crates/satay-runtime";

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn generate(output: &Path, extra_args: &[&str]) -> String {
    let output_status = Command::new(env!("CARGO_BIN_EXE_satay"))
        .args(["generate", "--split", "--name", NAME, "--rustfmt"])
        .args(["--model-path", MODEL_PATH])
        .args(["--runtime-path", RUNTIME_PATH])
        .arg("-i")
        .arg(workspace_root().join("tests/fixtures/split.yaml"))
        .arg("-o")
        .arg(output)
        .args(extra_args)
        .env_remove("RUST_LOG")
        .output()
        .expect("run satay generate");
    assert!(
        output_status.status.success(),
        "satay generate failed: {}\n{}",
        output_status.status,
        String::from_utf8_lossy(&output_status.stderr)
    );
    String::from_utf8_lossy(&output_status.stderr).into_owned()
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

    let stderr = generate(temp.path(), &["--prune"]);
    assert_eq!(
        fs::read_to_string(&manifest).expect("read manifest"),
        "# edited\n"
    );
    assert!(
        stderr.contains("--sync-manifests"),
        "expected out-of-date manifest warning on stderr, got:\n{stderr}"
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
        &["--sync-manifests"],
        &["--force"],
        &["--split"],
        &["--split", "--name", "pets", "--lib"],
        &["--split", "--name", "pets", "--sync-manifests", "--force"],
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
fn uri_format_enables_url_feature_on_models_and_client_as_needed() {
    // Model-only URI enables `satay-model/url` and `satay-runtime/url` so
    // `<name>-client::runtime::Url` matches `<name>-models::runtime::Url`.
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
        client_manifest.contains("features = [\"url\"]"),
        "client manifest should enable satay-runtime url for model Url re-export: {client_manifest}"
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

const RUNTIME_REEXPORTS_SPEC: &str = "\
openapi: 3.1.0
info:
  title: Runtime Reexports API
  version: 1.0.0
tags:
  - name: runtime
    description: Tag colliding with the re-exported runtime module.
  - name: core
    description: Tag colliding with Rust's `core` crate name.
paths:
  /runtime:
    get:
      operationId: runtime
      tags: [runtime]
      parameters:
        - name: day
          in: query
          required: true
          schema:
            type: string
            x-satay:
              parse-as: date
        - name: at
          in: query
          schema:
            type: string
            x-satay:
              parse-as: offset-datetime
      responses:
        '200':
          description: Record
          content:
            application/json:
              schema:
                $ref: '#/components/schemas/Runtime'
        '400':
          description: Error
          content:
            application/json:
              schema:
                $ref: '#/components/schemas/Error'
  /operations:
    get:
      operationId: operations
      tags: [core]
      responses:
        '204':
          description: No content
  /api:
    get:
      operationId: api
      tags: [core]
      responses:
        '204':
          description: No content
  /types:
    get:
      operationId: types
      tags: [core]
      responses:
        '204':
          description: No content
components:
  schemas:
    Date:
      type: object
      required: [value, label]
      properties:
        value:
          type: string
          x-satay:
            parse-as: date
        label:
          type: string
    Time:
      type: object
      required: [at, label]
      properties:
        at:
          type: string
          x-satay:
            parse-as: offset-datetime
        label:
          type: string
    Url:
      type: object
      required: [href, label]
      properties:
        href:
          type: string
          format: uri
        label:
          type: string
    Error:
      type: object
      required: [message]
      properties:
        message:
          type: string
    Formatter:
      type: object
      required: [summary]
      properties:
        summary:
          type: string
    Kind:
      anyOf:
        - type: string
          enum: [fast, slow]
        - type: string
    StatusCode:
      type: object
      required: [code, label]
      properties:
        code:
          type: integer
          format: int32
        label:
          type: string
        sentinel_day:
          type: string
          x-satay:
            parse-as: date
            none-if: ['-']
    Bounds:
      type: string
      x-satay:
        parse-as: integer-range
    Runtime:
      type: object
      required: [date, time, url, status, formatter, kind, bounds, extra]
      properties:
        date:
          $ref: '#/components/schemas/Date'
        time:
          $ref: '#/components/schemas/Time'
        url:
          $ref: '#/components/schemas/Url'
        status:
          $ref: '#/components/schemas/StatusCode'
        formatter:
          $ref: '#/components/schemas/Formatter'
        kind:
          $ref: '#/components/schemas/Kind'
        bounds:
          $ref: '#/components/schemas/Bounds'
        extra: {}
";

const MODELS_CONSUMER_LIB: &str = r#"
#[cfg(test)]
mod tests {
    use reexport_check_models::runtime::{
        self, Date as RuntimeDate, JsonValue, OffsetDateTime, ParseRangeError, StringStorage,
        Url as RuntimeUrl,
    };
    use reexport_check_models::{
        Bounds, Date, Error, Formatter, Kind, Runtime, StatusCode, Time, Url,
    };

    fn accepts_storage<S: StringStorage>(_value: &Error<S>) {}

    #[test]
    fn constructs_models_with_reexported_runtime_types_only() {
        let day = RuntimeDate::from_calendar_date(2026, runtime::time::Month::December, 2)
            .expect("valid calendar date");
        let at = OffsetDateTime::from_unix_timestamp(1_700_000_000).expect("valid timestamp");
        let href = RuntimeUrl::parse("https://example.test/runtime").expect("valid url");
        let bounds = Bounds::try_from("1-5".to_owned()).expect("valid range");
        let bad_bounds: Result<Bounds, ParseRangeError> = Bounds::try_from("1-2-3".to_owned());
        assert!(bad_bounds.is_err());

        let record = Runtime {
            date: Date {
                value: day,
                label: "today".to_owned(),
            },
            time: Time {
                at,
                label: "now".to_owned(),
            },
            url: Url {
                href,
                label: "home".to_owned(),
            },
            status: StatusCode {
                code: 200,
                label: "ok".to_owned(),
                sentinel_day: None,
            },
            formatter: Formatter {
                summary: "passed".to_owned(),
            },
            kind: Kind::Fast,
            bounds,
            extra: JsonValue::Bool(true),
        };
        assert_eq!(record.date.value.year(), 2026);
        assert_eq!(record.url.href.host_str(), Some("example.test"));

        let err = Error {
            message: "bad request".to_owned(),
        };
        accepts_storage(&err);
    }
}
"#;

const CLIENT_CONSUMER_LIB: &str = r#"
#[cfg(test)]
mod tests {
    use reexport_check_client::runtime::{
        self, Action, Date as RuntimeDate, Error as RuntimeError, OffsetDateTime, ResponseParts,
        StatusCode as HttpStatusCode, Url as RuntimeUrl,
    };
    use reexport_check_client::{
        Api, Date, Error, Runtime, RuntimeResponse, StatusCode, Time, Url,
    };

    fn build_request<A: Action<RequestBody = Vec<u8>>>(
        action: A,
    ) -> Result<runtime::http::Request<Vec<u8>>, RuntimeError> {
        action.request()
    }

    #[test]
    fn builds_requests_and_inspects_unexpected_status_with_reexported_runtime_only() {
        let day = RuntimeDate::from_calendar_date(2026, runtime::time::Month::December, 2)
            .expect("valid calendar date");
        let at = OffsetDateTime::from_unix_timestamp(1_700_000_000).expect("valid timestamp");
        let _href = RuntimeUrl::parse("https://example.test/ok").expect("valid url");

        // Both the tag `runtime` and operation `runtime` disambiguated cleanly without stripping to `_2`.
        let api = Api::new();
        let action = api.runtime_3().runtime_2(day).at(at);
        let request = build_request(action).expect("build request");
        assert_eq!(request.method(), runtime::http::Method::GET);
        assert!(request.uri().to_string().contains("day=2026-12-02"));

        // Local group named `core` and reserved operations (`operations`, `api`, `types`) also work.
        let _ = api.core().operations_2().request().expect("operations_2 request");
        let _ = api.core().api_2().request().expect("api_2 request");
        let _ = api.core().types_2().request().expect("types_2 request");

        let response = ResponseParts {
            status: HttpStatusCode::IM_A_TEAPOT,
            headers: runtime::http::HeaderMap::new(),
            body: b"teapot".as_slice(),
        };
        let decoded: RuntimeResponse =
            reexport_check_client::operations::runtime_2::decode_runtime_2_response(response)
                .expect("decode unexpected status");
        match decoded {
            RuntimeResponse::UnexpectedStatus(status, body) => {
                assert_eq!(status, HttpStatusCode::IM_A_TEAPOT);
                assert_eq!(body, b"teapot");
            }
            other => panic!("expected UnexpectedStatus, got {other:?}"),
        }

        // Schema types named Date, Time, Url, Error, StatusCode, Runtime remain accessible.
        let _ = (
            std::any::type_name::<Date>(),
            std::any::type_name::<Time>(),
            std::any::type_name::<Url>(),
            std::any::type_name::<Error>(),
            std::any::type_name::<StatusCode>(),
            std::any::type_name::<Runtime>(),
        );
    }
}
"#;

const NO_DEFAULT_CONSUMER_LIB: &str = r#"
#[cfg(test)]
mod tests {
    use reexport_check_client::runtime as client_rt;
    use reexport_check_models::runtime as models_rt;

    #[test]
    fn runtime_reexports_work_without_default_features() {
        let model_url = models_rt::Url::parse("https://example.test/models").expect("url");
        let client_url = client_rt::Url::parse("https://example.test/client").expect("url");
        assert_eq!(model_url.host_str(), client_url.host_str());

        let _model_json = models_rt::JsonValue::Null;
        let _client_json = client_rt::JsonValue::Null;
        let _status = client_rt::StatusCode::NO_CONTENT;
        let _day = models_rt::Date::from_calendar_date(2026, models_rt::time::Month::December, 2)
            .expect("valid date");
    }
}
"#;

fn write_consumer_crate(root: &Path, name: &str, deps: &str, lib_rs: &str) {
    let dir = root.join(name);
    fs::create_dir_all(dir.join("src")).expect("create consumer dir");
    fs::write(
        dir.join("Cargo.toml"),
        format!(
            "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\n{deps}"
        ),
    )
    .expect("write consumer Cargo.toml");
    fs::write(dir.join("src/lib.rs"), lib_rs).expect("write consumer lib.rs");
}

fn run_workspace_cargo(
    dir: &Path,
    target_dir: &Path,
    args: &[&str],
    extra_env: (&str, &str),
    label: &str,
) {
    let output = Command::new(env!("CARGO"))
        .args(args)
        .env("CARGO_TARGET_DIR", target_dir)
        .env(extra_env.0, extra_env.1)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|err| panic!("run cargo for {label}: {err}"));
    assert!(
        output.status.success(),
        "{label} failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn downstream_consumers_use_runtime_reexports_without_extra_deps_or_collisions() {
    let temp = tempfile::tempdir().expect("create temp dir");
    let model_crate_path = workspace_root().join("crates/satay-model");
    let runtime_crate_path = workspace_root().join("crates/satay-runtime");
    generate_split_spec(
        "reexport-check",
        RUNTIME_REEXPORTS_SPEC,
        temp.path(),
        &[
            "--model-path",
            model_crate_path.to_str().expect("utf8 model path"),
            "--runtime-path",
            runtime_crate_path.to_str().expect("utf8 runtime path"),
        ],
    );

    write_consumer_crate(
        temp.path(),
        "models-consumer",
        "reexport-check-models = { path = \"../reexport-check-models\" }\n",
        MODELS_CONSUMER_LIB,
    );
    write_consumer_crate(
        temp.path(),
        "client-consumer",
        "reexport-check-client = { path = \"../reexport-check-client\" }\n",
        CLIENT_CONSUMER_LIB,
    );
    write_consumer_crate(
        temp.path(),
        "no-default-consumer",
        "reexport-check-models = { path = \"../reexport-check-models\", default-features = false }\n\
         reexport-check-client = { path = \"../reexport-check-client\", default-features = false }\n",
        NO_DEFAULT_CONSUMER_LIB,
    );

    fs::write(
        temp.path().join("Cargo.toml"),
        "\
[workspace]
resolver = \"3\"
members = [
    \"reexport-check-models\",
    \"reexport-check-client\",
    \"models-consumer\",
    \"client-consumer\",
    \"no-default-consumer\",
]
",
    )
    .expect("write temp workspace Cargo.toml");
    fs::copy(
        workspace_root().join("Cargo.lock"),
        temp.path().join("Cargo.lock"),
    )
    .expect("copy workspace Cargo.lock");

    let target_dir = workspace_root().join("target/generated-tests");
    run_workspace_cargo(
        temp.path(),
        &target_dir,
        &[
            "test",
            "--offline",
            "--quiet",
            "-p",
            "models-consumer",
            "-p",
            "client-consumer",
        ],
        ("RUSTFLAGS", "-D warnings"),
        "downstream consumer tests",
    );

    // Run separately so Cargo does not unify default features from the other consumer crates.
    run_workspace_cargo(
        temp.path(),
        &target_dir,
        &["test", "--offline", "--quiet", "-p", "no-default-consumer"],
        ("RUSTFLAGS", "-D warnings"),
        "no-default-features consumer tests",
    );

    run_workspace_cargo(
        temp.path(),
        &target_dir,
        &[
            "doc",
            "--offline",
            "--quiet",
            "--no-deps",
            "-p",
            "reexport-check-models",
            "-p",
            "reexport-check-client",
        ],
        ("RUSTDOCFLAGS", "-D warnings"),
        "cargo doc on generated split crates",
    );
}

const MINIMAL_SYNC_SPEC: &str = "\
openapi: 3.1.0
info:
  title: Sync API
  version: 1.0.0
paths:
  /items:
    get:
      operationId: getItem
      responses:
        '200':
          description: Item
          content:
            application/json:
              schema:
                $ref: '#/components/schemas/Item'
components:
  schemas:
    Item:
      type: object
      required: [id]
      properties:
        id:
          type: string
";

const EXPANDED_SYNC_SPEC: &str = "\
openapi: 3.1.0
info:
  title: Sync API
  version: 1.0.0
paths:
  /items:
    get:
      operationId: getItem
      responses:
        '200':
          description: Item
          content:
            application/json:
              schema:
                $ref: '#/components/schemas/Item'
components:
  schemas:
    Code:
      type: string
      pattern: '^[a-z]+$'
    Item:
      type: object
      required: [id, code, href]
      properties:
        id:
          type: string
        code:
          $ref: '#/components/schemas/Code'
        href:
          type: string
          format: uri
        lenient_date:
          type: string
          format: date
          x-satay:
            treat-error-as-none: true
";

fn run_split_command(name: &str, spec_path: &Path, out: &Path, extra_args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_satay"))
        .args(["generate", "--split", "--name", name])
        .arg("-i")
        .arg(spec_path)
        .arg("-o")
        .arg(out)
        .args(extra_args)
        .env_remove("RUST_LOG")
        .output()
        .expect("run satay generate")
}

fn check_sync_pair(root: &Path) {
    fs::write(
        root.join("Cargo.toml"),
        "[workspace]\nresolver = \"3\"\nmembers = [\"sync-check-models\", \"sync-check-client\"]\n",
    )
    .expect("write temp workspace Cargo.toml");
    fs::copy(workspace_root().join("Cargo.lock"), root.join("Cargo.lock"))
        .expect("copy workspace Cargo.lock");
    let target_dir = workspace_root().join("target/generated-tests");
    for args in [
        &[
            "check",
            "--offline",
            "--quiet",
            "-p",
            "sync-check-models",
            "--no-default-features",
        ][..],
        &["check", "--offline", "--quiet", "-p", "sync-check-models"][..],
        &[
            "check",
            "--offline",
            "--quiet",
            "-p",
            "sync-check-client",
            "--no-default-features",
        ][..],
        &["check", "--offline", "--quiet", "-p", "sync-check-client"][..],
    ] {
        run_workspace_cargo(
            root,
            &target_dir,
            args,
            ("RUSTFLAGS", "-D warnings"),
            "reconciled split crate check",
        );
    }
}

fn assert_contains_all(haystack: &str, needles: &[&str]) {
    for needle in needles {
        assert!(
            haystack.contains(needle),
            "missing `{needle}` in:\n{haystack}"
        );
    }
}

#[test]
fn split_sync_manifests_reconciles_spec_changes_and_compiles() {
    let temp = tempfile::tempdir().expect("create temp dir");
    let spec_path = temp.path().join("sync.yaml");
    let model_crate_path = workspace_root().join("crates/satay-model");
    let runtime_crate_path = workspace_root().join("crates/satay-runtime");
    fs::write(&spec_path, MINIMAL_SYNC_SPEC).expect("write minimal spec");

    let initial = run_split_command(
        "sync-check",
        &spec_path,
        temp.path(),
        &[
            "--model-path",
            model_crate_path.to_str().expect("utf8 model path"),
            "--runtime-path",
            runtime_crate_path.to_str().expect("utf8 runtime path"),
        ],
    );
    assert!(initial.status.success());

    let models_manifest_path = temp.path().join("sync-check-models/Cargo.toml");
    let client_manifest_path = temp.path().join("sync-check-client/Cargo.toml");
    let edited_models = fs::read_to_string(&models_manifest_path)
        .expect("read models manifest")
        .replace(
            "version = \"0.1.0\"",
            "version = \"0.8.0\"\ndescription = \"Custom models crate\"\nlicense = \"MIT\"",
        )
        + "\n[dev-dependencies]\n# keep custom dev-deps\n";
    let edited_client = fs::read_to_string(&client_manifest_path)
        .expect("read client manifest")
        .replace(
            "version = \"0.1.0\"",
            "version = \"0.8.0\"\ndescription = \"Custom client crate\"\nlicense = \"MIT\"",
        )
        .replace("version = \"=0.1.0\"", "version = \"=0.7.0\"")
        + "\n[dev-dependencies]\n# keep client dev-deps\n";
    fs::write(&models_manifest_path, &edited_models).expect("write edited models manifest");
    fs::write(&client_manifest_path, &edited_client).expect("write edited client manifest");
    fs::write(&spec_path, EXPANDED_SYNC_SPEC).expect("write expanded spec");

    // Default regeneration without `--sync-manifests` keeps files untouched and warns.
    let dry_run = run_split_command("sync-check", &spec_path, temp.path(), &[]);
    assert!(dry_run.status.success());
    assert!(String::from_utf8_lossy(&dry_run.stderr).contains("--sync-manifests"));
    assert_eq!(
        fs::read_to_string(&models_manifest_path).expect("read models"),
        edited_models
    );
    assert_eq!(
        fs::read_to_string(&client_manifest_path).expect("read client"),
        edited_client
    );

    // Reconcile with `--sync-manifests` (preserving existing local paths and metadata).
    let synced = run_split_command("sync-check", &spec_path, temp.path(), &["--sync-manifests"]);
    assert!(synced.status.success());
    assert_contains_all(
        &fs::read_to_string(&models_manifest_path).expect("read synced models"),
        &[
            "version = \"0.8.0\"",
            "description = \"Custom models crate\"",
            "# keep custom dev-deps",
            "nutype",
            "satay-model/json",
        ],
    );
    assert_contains_all(
        &fs::read_to_string(&client_manifest_path).expect("read synced client"),
        &[
            "version = \"0.8.0\"",
            "version = \"=0.8.0\"",
            "description = \"Custom client crate\"",
            "# keep client dev-deps",
        ],
    );
    check_sync_pair(temp.path());

    // Revert spec to minimal: unused Satay entries are removed with warnings.
    fs::write(&spec_path, MINIMAL_SYNC_SPEC).expect("write minimal spec again");
    let shrunk = run_split_command("sync-check", &spec_path, temp.path(), &["--sync-manifests"]);
    assert!(shrunk.status.success());
    assert!(String::from_utf8_lossy(&shrunk.stderr).contains("remove unused"));
    let models_shrunk = fs::read_to_string(&models_manifest_path).expect("read shrunk models");
    let client_shrunk = fs::read_to_string(&client_manifest_path).expect("read shrunk client");
    assert!(!models_shrunk.contains("nutype") && !models_shrunk.contains("satay-model/json"));
    assert!(!client_shrunk.contains("\"url\""));
    assert!(models_shrunk.contains("description = \"Custom models crate\""));
    assert!(client_shrunk.contains("version = \"=0.8.0\""));
    check_sync_pair(temp.path());

    // Clean re-run emits no warnings and makes no edits.
    let clean = run_split_command("sync-check", &spec_path, temp.path(), &["--sync-manifests"]);
    assert!(clean.status.success());
    assert_eq!(String::from_utf8_lossy(&clean.stderr).trim(), "");
    assert_eq!(
        fs::read_to_string(&models_manifest_path).expect("read models"),
        models_shrunk
    );
    assert_eq!(
        fs::read_to_string(&client_manifest_path).expect("read client"),
        client_shrunk
    );
}

#[test]
fn split_invalid_toml_warns_without_sync_and_fails_with_sync() {
    let temp = tempfile::tempdir().expect("create temp dir");
    let spec_path = temp.path().join("sync.yaml");
    fs::write(&spec_path, MINIMAL_SYNC_SPEC).expect("write spec");

    let initial = run_split_command("bad-toml", &spec_path, temp.path(), &[]);
    assert!(initial.status.success());

    let manifest = temp.path().join("bad-toml-models/Cargo.toml");
    fs::write(&manifest, "[package\nbroken = true\n").expect("write invalid toml");

    let without_sync = run_split_command("bad-toml", &spec_path, temp.path(), &[]);
    assert!(without_sync.status.success());
    let warn_stderr = String::from_utf8_lossy(&without_sync.stderr);
    assert!(
        warn_stderr.contains("not valid TOML"),
        "expected invalid TOML warning on stderr:\n{warn_stderr}"
    );

    let with_sync = run_split_command("bad-toml", &spec_path, temp.path(), &["--sync-manifests"]);
    assert!(!with_sync.status.success());
    let err_stderr = String::from_utf8_lossy(&with_sync.stderr);
    assert!(
        err_stderr.contains("failed to parse manifest"),
        "expected parse error on stderr:\n{err_stderr}"
    );
}

#[test]
fn split_sync_manifests_does_not_partially_write_models_when_client_is_invalid() {
    let temp = tempfile::tempdir().expect("create temp dir");
    let spec_path = temp.path().join("sync.yaml");
    fs::write(&spec_path, MINIMAL_SYNC_SPEC).expect("write spec");

    let initial = run_split_command("atomic-sync", &spec_path, temp.path(), &[]);
    assert!(initial.status.success());

    let models_manifest = temp.path().join("atomic-sync-models/Cargo.toml");
    let client_manifest = temp.path().join("atomic-sync-client/Cargo.toml");
    let original_models = fs::read_to_string(&models_manifest).expect("read models manifest");
    fs::write(&client_manifest, "[dependencies\nbroken = true\n").expect("corrupt client toml");

    // Evolve spec so models would need an update, then fail on invalid client manifest.
    fs::write(&spec_path, EXPANDED_SYNC_SPEC).expect("write expanded spec");
    let failed = run_split_command(
        "atomic-sync",
        &spec_path,
        temp.path(),
        &["--sync-manifests"],
    );
    assert!(!failed.status.success());
    assert_eq!(
        fs::read_to_string(&models_manifest).expect("read models manifest"),
        original_models,
        "models manifest should not be modified when client manifest fails to parse"
    );
}
