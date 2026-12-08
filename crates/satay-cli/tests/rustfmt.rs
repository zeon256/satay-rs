//! `satay generate --rustfmt`: honors `RUSTFMT`, falls back to `rustfmt` on
//! `PATH` when unset or empty, and batches all generated files into one call.

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const SPEC: &str = "\
openapi: 3.1.0
info:
  title: Rustfmt Test API
  version: 1.0.0
paths:
  /pets:
    get:
      operationId: listPets
      responses:
        '200':
          description: Pets
          content:
            application/json:
              schema:
                $ref: '#/components/schemas/Pet'
components:
  schemas:
    Pet:
      type: object
      required: [id]
      properties:
        id:
          type: string
";

fn write_spec(dir: &Path) -> PathBuf {
    let path = dir.join("spec.yaml");
    fs::write(&path, SPEC).expect("write spec");
    path
}

#[cfg(unix)]
fn write_stub_rustfmt(dir: &Path, name: &str, exit_code: i32) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;

    let path = dir.join(name);
    let script = format!(
        "#!/bin/sh\nprintf '%s\\n' '---' \"$@\" >> \"$SATAY_TEST_LOG\"\nexit {exit_code}\n"
    );
    fs::write(&path, script).expect("write stub script");
    let mut permissions = fs::metadata(&path)
        .expect("read stub metadata")
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&path, permissions).expect("chmod stub script");
    path
}

#[cfg(windows)]
fn write_stub_rustfmt(dir: &Path, name: &str, exit_code: i32) -> PathBuf {
    let path = dir.join(format!("{name}.cmd"));
    let script = format!(
        "@echo off\r\n\
         >>\"%SATAY_TEST_LOG%\" echo(---\r\n\
         :loop\r\n\
         if \"%~1\"==\"\" goto done\r\n\
         >>\"%SATAY_TEST_LOG%\" echo(%~1\r\n\
         shift\r\n\
         goto loop\r\n\
         :done\r\n\
         exit /b {exit_code}\r\n"
    );
    fs::write(&path, script).expect("write stub script");
    path
}

fn parse_invocations(log_path: &Path) -> Vec<Vec<String>> {
    let contents = fs::read_to_string(log_path).expect("read invocation log");
    let mut invocations = vec![];
    for line in contents.lines() {
        if line == "---" {
            invocations.push(vec![]);
        } else {
            invocations
                .last_mut()
                .expect("log starts with invocation marker")
                .push(line.to_owned());
        }
    }
    invocations
}

fn collect_rs_files(dir: &Path) -> BTreeSet<PathBuf> {
    fn walk(dir: &Path, files: &mut BTreeSet<PathBuf>) {
        for entry in fs::read_dir(dir).expect("read dir") {
            let path = entry.expect("read entry").path();
            if path.is_dir() {
                walk(&path, files);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                files.insert(path);
            }
        }
    }

    let mut files = BTreeSet::new();
    walk(dir, &mut files);
    files
}

fn assert_single_batched_invocation(log_path: &Path, expected_files: &BTreeSet<PathBuf>) {
    assert!(
        expected_files.len() > 1,
        "test fixture should generate multiple files to verify batching"
    );
    let invocations = parse_invocations(log_path);
    assert_eq!(
        invocations.len(),
        1,
        "expected rustfmt to run once, got {invocations:?}"
    );
    let args = &invocations[0];
    let prefix = args
        .get(..3)
        .map(|slice| slice.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(
        prefix.as_deref(),
        Some(&["--edition", "2024", "--"][..]),
        "expected `--edition 2024 --` prefix, got {args:?}"
    );
    let formatted_paths = args[3..].iter().map(PathBuf::from).collect::<BTreeSet<_>>();
    assert_eq!(args.len() - 3, formatted_paths.len(), "no duplicate paths");
    assert_eq!(&formatted_paths, expected_files);
}

#[test]
fn rustfmt_env_var_invokes_configured_binary_once_for_single_crate() {
    let temp = tempfile::tempdir().expect("create temp dir");
    let spec = write_spec(temp.path());
    let out = temp.path().join("generated");
    let log = temp.path().join("invocations.log");
    let stub = write_stub_rustfmt(temp.path(), "custom-rustfmt", 0);

    let output = Command::new(env!("CARGO_BIN_EXE_satay"))
        .args(["generate", "rust", "--rustfmt"])
        .arg("-i")
        .arg(&spec)
        .arg("-o")
        .arg(&out)
        .env("RUSTFMT", &stub)
        .env("SATAY_TEST_LOG", &log)
        .output()
        .expect("run satay generate");
    assert!(
        output.status.success(),
        "satay generate failed: {}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );

    let generated_files = collect_rs_files(&out);
    assert_single_batched_invocation(&log, &generated_files);
}

#[test]
fn rustfmt_env_var_batches_all_files_across_split_crates() {
    let temp = tempfile::tempdir().expect("create temp dir");
    let spec = write_spec(temp.path());
    let out = temp.path().join("crates");
    let log = temp.path().join("invocations.log");
    let stub = write_stub_rustfmt(temp.path(), "custom-rustfmt", 0);

    let output = Command::new(env!("CARGO_BIN_EXE_satay"))
        .args(["generate", "rust", "--split", "--name", "pets", "--rustfmt"])
        .arg("-i")
        .arg(&spec)
        .arg("-o")
        .arg(&out)
        .env("RUSTFMT", &stub)
        .env("SATAY_TEST_LOG", &log)
        .output()
        .expect("run satay generate --split");
    assert!(
        output.status.success(),
        "satay generate --split failed: {}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );

    let models_files = collect_rs_files(&out.join("pets-models").join("src"));
    let client_files = collect_rs_files(&out.join("pets-client").join("src"));
    assert!(
        !models_files.is_empty(),
        "models crate should generate Rust files"
    );
    assert!(
        !client_files.is_empty(),
        "client crate should generate Rust files"
    );
    let mut generated_files = models_files;
    generated_files.extend(client_files);
    assert_single_batched_invocation(&log, &generated_files);
}

#[test]
fn unset_or_empty_rustfmt_env_var_falls_back_to_path() {
    let temp = tempfile::tempdir().expect("create temp dir");
    let spec = write_spec(temp.path());
    let bin_dir = temp.path().join("bin");
    fs::create_dir_all(&bin_dir).expect("create bin dir");
    write_stub_rustfmt(&bin_dir, "rustfmt", 0);

    let mut path_entries = vec![bin_dir];
    if let Some(existing) = env::var_os("PATH") {
        path_entries.extend(env::split_paths(&existing));
    }
    let test_path = env::join_paths(path_entries).expect("join PATH");

    for (label, rustfmt_value) in [("unset", None), ("empty", Some(""))] {
        let out = temp.path().join(format!("out-{label}"));
        let log = temp.path().join(format!("log-{label}.txt"));
        let mut command = Command::new(env!("CARGO_BIN_EXE_satay"));
        command
            .args(["generate", "rust", "--rustfmt"])
            .arg("-i")
            .arg(&spec)
            .arg("-o")
            .arg(&out)
            .env("PATH", &test_path)
            .env("SATAY_TEST_LOG", &log);
        match rustfmt_value {
            Some(value) => {
                command.env("RUSTFMT", value);
            }
            None => {
                command.env_remove("RUSTFMT");
            }
        }

        let output = command.output().expect("run satay generate");
        assert!(
            output.status.success(),
            "satay generate ({label}) failed: {}\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );

        let generated_files = collect_rs_files(&out);
        assert_single_batched_invocation(&log, &generated_files);
    }
}

#[test]
fn rustfmt_errors_report_configured_program() {
    let temp = tempfile::tempdir().expect("create temp dir");
    let spec = write_spec(temp.path());

    // Non-existent RUSTFMT binary fails to spawn and names the configured path.
    let missing = temp.path().join("does-not-exist-rustfmt");
    let output = Command::new(env!("CARGO_BIN_EXE_satay"))
        .args(["generate", "rust", "--rustfmt"])
        .arg("-i")
        .arg(&spec)
        .arg("-o")
        .arg(temp.path().join("out-missing"))
        .env_remove("RUST_LOG")
        .env("RUSTFMT", &missing)
        .output()
        .expect("run satay generate with missing RUSTFMT");
    assert!(!output.status.success());
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        combined.contains("failed to run") && combined.contains(&missing.display().to_string()),
        "expected spawn error mentioning missing RUSTFMT path, got:\n{combined}"
    );

    // Failing RUSTFMT binary propagates failure and names the configured path.
    let failing = write_stub_rustfmt(temp.path(), "failing-rustfmt", 1);
    let log = temp.path().join("failing.log");
    let output = Command::new(env!("CARGO_BIN_EXE_satay"))
        .args(["generate", "rust", "--rustfmt"])
        .arg("-i")
        .arg(&spec)
        .arg("-o")
        .arg(temp.path().join("out-failing"))
        .env_remove("RUST_LOG")
        .env("RUSTFMT", &failing)
        .env("SATAY_TEST_LOG", &log)
        .output()
        .expect("run satay generate with failing RUSTFMT");
    assert!(!output.status.success());
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        combined.contains("failed with status")
            && combined.contains(&failing.display().to_string()),
        "expected exit-status error mentioning failing RUSTFMT path, got:\n{combined}"
    );
    assert_eq!(
        parse_invocations(&log).len(),
        1,
        "failing stub should have been invoked once"
    );
}

#[test]
fn generate_without_rustfmt_flag_ignores_rustfmt_env_var() {
    let temp = tempfile::tempdir().expect("create temp dir");
    let spec = write_spec(temp.path());
    let out = temp.path().join("generated");
    let missing = temp.path().join("does-not-exist-rustfmt");

    let output = Command::new(env!("CARGO_BIN_EXE_satay"))
        .args(["generate", "rust"])
        .arg("-i")
        .arg(&spec)
        .arg("-o")
        .arg(&out)
        .env("RUSTFMT", &missing)
        .output()
        .expect("run satay generate without --rustfmt");
    assert!(
        output.status.success(),
        "satay generate without --rustfmt should ignore RUSTFMT: {}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
}
