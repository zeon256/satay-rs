#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::io::{self, BufRead, BufReader, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::{self, Command as ProcessCommand, ExitStatus};

use argh::FromArgs;
use satay_codegen::{GENERATED_HEADER, GeneratedFile, InvalidCrateName, RootModule, SplitOptions};
use tracing::{error, info, instrument, warn};
use tracing_subscriber::EnvFilter;

mod manifest;
#[cfg(test)]
mod manifest_tests;

/// Satay command line interface.
#[derive(Debug, FromArgs)]
struct Args {
    #[argh(subcommand)]
    command: CliCommand,
}

/// Satay subcommands.
#[derive(Debug, FromArgs)]
#[argh(subcommand)]
enum CliCommand {
    Generate(GenerateCommand),
}

/// Generate Rust client code from an `OpenAPI` document.
#[derive(Debug, FromArgs)]
#[argh(subcommand, name = "generate")]
#[allow(clippy::struct_excessive_bools)] // independent command-line switches
struct GenerateCommand {
    /// openAPI YAML or JSON input path.
    #[argh(option, short = 'i')]
    input: PathBuf,

    /// output directory for generated Rust modules, or for the generated
    /// packages with `--split`.
    #[argh(option, short = 'o')]
    output: PathBuf,

    /// run rustfmt on generated files (honors the `RUSTFMT` environment
    /// variable).
    #[argh(switch)]
    rustfmt: bool,

    /// write the root module as `lib.rs` instead of `mod.rs`.
    #[argh(switch)]
    lib: bool,

    /// generate `<name>-models` and `<name>-client` packages instead of a
    /// single module tree.
    #[argh(switch)]
    split: bool,

    /// base package name for `--split`.
    #[argh(option)]
    name: Option<String>,

    /// path written verbatim as the `satay-model` dependency of `--split`
    /// models manifests instead of the crates.io version.
    #[argh(option)]
    model_path: Option<String>,

    /// path written verbatim as the `satay-runtime` dependency of `--split`
    /// client manifests instead of the crates.io version.
    #[argh(option)]
    runtime_path: Option<String>,

    /// reconcile satay-managed entries in existing `Cargo.toml` files of
    /// `--split` packages without overwriting custom metadata or edits.
    #[argh(switch)]
    sync_manifests: bool,

    /// overwrite existing `Cargo.toml` files of `--split` packages.
    #[argh(switch)]
    force: bool,

    /// delete previously generated files that this run no longer produces.
    #[argh(switch)]
    prune: bool,
}

#[derive(Debug, thiserror::Error)]
enum Error {
    #[error("{0}")]
    Usage(&'static str),

    #[error(transparent)]
    InvalidName(#[from] InvalidCrateName),

    #[error("failed to read `{}`: {source}", path.display())]
    ReadInput {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error(transparent)]
    Generate(#[from] satay_codegen::Error),

    #[error("failed to create directory `{}`: {source}", path.display())]
    CreateDir {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("failed to read manifest `{}`: {source}", path.display())]
    ReadManifest {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("failed to parse manifest `{}`: {source}", path.display())]
    ParseManifest {
        path: PathBuf,
        #[source]
        source: toml_edit::TomlError,
    },

    #[error("failed to write `{}`: {source}", path.display())]
    WriteOutput {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("failed to prune `{}`: {source}", path.display())]
    Prune {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("failed to run `{}`: {source}", program.display())]
    RunRustfmt {
        program: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("`{}` failed with status {status}", program.display())]
    RustfmtFailed {
        program: PathBuf,
        status: ExitStatus,
    },
}

fn main() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(io::stderr)
        .init();

    let args = argh::from_env();
    if let Err(err) = run(args) {
        error!("{err}");
        process::exit(1);
    }
}

fn run(args: Args) -> Result<(), Error> {
    match args.command {
        CliCommand::Generate(command) => {
            if command.split {
                generate_split(&command)
            } else {
                generate(&command)
            }
        }
    }
}

#[instrument(skip_all, fields(input = %command.input.display(), output = %command.output.display()))]
fn generate(command: &GenerateCommand) -> Result<(), Error> {
    if command.name.is_some()
        || command.model_path.is_some()
        || command.runtime_path.is_some()
        || command.sync_manifests
        || command.force
    {
        return Err(Error::Usage(
            "`--name`, `--model-path`, `--runtime-path`, `--sync-manifests` and `--force` require `--split`",
        ));
    }
    let spec = read_spec(&command.input)?;
    info!("generating client code");
    let options = satay_codegen::GenerateOptions {
        root_module: if command.lib {
            RootModule::LibRs
        } else {
            RootModule::ModRs
        },
    };
    let files = satay_codegen::generate_with(&spec, options)?;
    let written = write_sources(&command.output, &files)?;
    if command.prune {
        prune(&command.output, &written)?;
    }
    if command.rustfmt {
        run_rustfmt(&written)?;
    }
    info!("done");
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ManifestMode {
    Keep,
    Sync,
    Force,
}

#[instrument(skip_all, fields(input = %command.input.display(), output = %command.output.display()))]
fn generate_split(command: &GenerateCommand) -> Result<(), Error> {
    if command.lib {
        return Err(Error::Usage(
            "`--lib` cannot be combined with `--split`: split packages always use `lib.rs`",
        ));
    }
    if command.sync_manifests && command.force {
        return Err(Error::Usage(
            "`--sync-manifests` cannot be combined with `--force`",
        ));
    }
    let Some(name) = &command.name else {
        return Err(Error::Usage("`--split` requires `--name`"));
    };
    let manifest_mode = if command.force {
        ManifestMode::Force
    } else if command.sync_manifests {
        ManifestMode::Sync
    } else {
        ManifestMode::Keep
    };
    let options = SplitOptions::new(name.as_str())?;
    let spec = read_spec(&command.input)?;
    info!("generating models and client crates");
    let output = satay_codegen::generate_split(&spec, &options)?;

    let model_path = command.model_path.as_deref();
    let runtime_path = command.runtime_path.as_deref();
    let models_dir = command.output.join(options.models_package());
    let client_dir = command.output.join(options.client_package());
    let models_plan = plan_manifest(
        &models_dir,
        manifest_mode,
        || manifest::models(&options, output.model_requirements, model_path),
        |existing| {
            manifest::reconcile_models(existing, &options, output.model_requirements, model_path)
        },
    )?;
    let models_version = manifest::read_package_version(&models_plan.contents);
    let client_plan = plan_manifest(
        &client_dir,
        manifest_mode,
        || {
            manifest::client_with_models_version(
                &options,
                output.client_requirements,
                runtime_path,
                models_version.as_deref(),
            )
        },
        |existing| {
            manifest::reconcile_client(
                existing,
                &options,
                output.client_requirements,
                runtime_path,
                models_version.as_deref(),
            )
        },
    )?;
    apply_manifest(&models_plan)?;
    apply_manifest(&client_plan)?;
    let models_src = models_dir.join("src");
    let client_src = client_dir.join("src");
    let models_written = write_sources(&models_src, &output.models)?;
    let client_written = write_sources(&client_src, &output.client)?;
    if command.prune {
        prune(&models_src, &models_written)?;
        prune(&client_src, &client_written)?;
    }
    if command.rustfmt {
        run_rustfmt(models_written.iter().chain(&client_written))?;
    }
    info!("done");
    Ok(())
}

fn read_spec(input: &Path) -> Result<String, Error> {
    info!("reading input file");
    fs::read_to_string(input).map_err(|source| Error::ReadInput {
        path: input.to_owned(),
        source,
    })
}

struct PlannedManifest {
    dir: PathBuf,
    path: PathBuf,
    contents: String,
    action: ManifestAction,
}

enum ManifestAction {
    Scaffold,
    Keep {
        changes: Vec<String>,
        warnings: Vec<String>,
        invalid_toml: Option<String>,
    },
    Sync {
        write: bool,
        changes: Vec<String>,
        removals: Vec<String>,
        warnings: Vec<String>,
    },
}

/// Plans scaffolding, reconciling, or checking a package `Cargo.toml` in memory
/// without modifying disk so both split manifests are validated before writes.
fn plan_manifest<S, R>(
    dir: &Path,
    mode: ManifestMode,
    scaffold: S,
    reconcile: R,
) -> Result<PlannedManifest, Error>
where
    S: FnOnce() -> String,
    R: FnOnce(&str) -> Result<manifest::ReconcileReport, toml_edit::TomlError>,
{
    let path = dir.join("Cargo.toml");
    if mode == ManifestMode::Force || !path.exists() {
        return Ok(PlannedManifest {
            dir: dir.to_owned(),
            path,
            contents: scaffold(),
            action: ManifestAction::Scaffold,
        });
    }

    let existing = fs::read_to_string(&path).map_err(|source| Error::ReadManifest {
        path: path.clone(),
        source,
    })?;

    match mode {
        ManifestMode::Keep => {
            let action = match reconcile(&existing) {
                Ok(report) => ManifestAction::Keep {
                    changes: report.changes,
                    warnings: report.warnings,
                    invalid_toml: None,
                },
                Err(source) => ManifestAction::Keep {
                    changes: vec![],
                    warnings: vec![],
                    invalid_toml: Some(source.to_string()),
                },
            };
            Ok(PlannedManifest {
                dir: dir.to_owned(),
                path,
                contents: existing,
                action,
            })
        }
        ManifestMode::Sync => {
            let report = reconcile(&existing).map_err(|source| Error::ParseManifest {
                path: path.clone(),
                source,
            })?;
            let write = report.is_changed() && report.contents != existing;
            let contents = if write { report.contents } else { existing };
            Ok(PlannedManifest {
                dir: dir.to_owned(),
                path,
                contents,
                action: ManifestAction::Sync {
                    write,
                    changes: report.changes,
                    removals: report.removals,
                    warnings: report.warnings,
                },
            })
        }
        ManifestMode::Force => unreachable!("handled above"),
    }
}

fn apply_manifest(plan: &PlannedManifest) -> Result<(), Error> {
    match &plan.action {
        ManifestAction::Scaffold => {
            create_dir_all(&plan.dir)?;
            info!(path = %plan.path.display(), "writing manifest");
            fs::write(&plan.path, &plan.contents).map_err(|source| Error::WriteOutput {
                path: plan.path.clone(),
                source,
            })?;
        }
        ManifestAction::Keep {
            changes,
            warnings,
            invalid_toml,
        } => {
            if let Some(error) = invalid_toml {
                warn!(
                    path = %plan.path.display(),
                    error = %error,
                    "existing manifest is not valid TOML; skipping reconciliation check"
                );
                return Ok(());
            }
            for warning in warnings {
                warn!(path = %plan.path.display(), "{warning}");
            }
            if changes.is_empty() {
                info!(path = %plan.path.display(), "existing manifest is up to date");
            } else {
                warn!(
                    path = %plan.path.display(),
                    changes = %changes.join("; "),
                    "existing manifest is out of date; pass `--sync-manifests` to reconcile or `--force` to overwrite"
                );
            }
        }
        ManifestAction::Sync {
            write,
            changes,
            removals,
            warnings,
        } => {
            for removal in removals {
                warn!(path = %plan.path.display(), "{removal}");
            }
            for warning in warnings {
                warn!(path = %plan.path.display(), "{warning}");
            }
            if *write {
                info!(
                    path = %plan.path.display(),
                    changes = %changes.join("; "),
                    "reconciling manifest"
                );
                fs::write(&plan.path, &plan.contents).map_err(|source| Error::WriteOutput {
                    path: plan.path.clone(),
                    source,
                })?;
            } else {
                info!(path = %plan.path.display(), "manifest is already up to date");
            }
        }
    }
    Ok(())
}

/// Writes generated files under `root` and returns the set of written paths.
fn write_sources(root: &Path, files: &[GeneratedFile]) -> Result<BTreeSet<PathBuf>, Error> {
    let mut written = BTreeSet::new();
    for file in files {
        let path = root.join(&file.relative_path);
        if let Some(parent) = path.parent() {
            create_dir_all(parent)?;
        }
        info!(path = %path.display(), "writing output file");
        fs::write(&path, &file.contents).map_err(|source| Error::WriteOutput {
            path: path.clone(),
            source,
        })?;
        written.insert(path);
    }

    Ok(written)
}

fn create_dir_all(path: &Path) -> Result<(), Error> {
    fs::create_dir_all(path).map_err(|source| Error::CreateDir {
        path: path.to_owned(),
        source,
    })
}

/// Deletes `.rs` files under `root` that start with the generated header but
/// were not written by this run, then removes directories left empty.
/// Files without the header are never touched.
#[instrument(skip(written), fields(root = %root.display()))]
fn prune(root: &Path, written: &BTreeSet<PathBuf>) -> Result<(), Error> {
    let mut stale = vec![];
    collect_stale(root, written, &mut stale)?;
    for path in stale {
        info!(path = %path.display(), "removing stale generated file");
        fs::remove_file(&path).map_err(|source| prune_error(&path, source))?;

        let mut dir = path.parent();
        while let Some(current) = dir
            && current != root
        {
            let mut entries =
                fs::read_dir(current).map_err(|source| prune_error(current, source))?;
            if entries.next().is_some() {
                break;
            }
            fs::remove_dir(current).map_err(|source| prune_error(current, source))?;
            dir = current.parent();
        }
    }
    Ok(())
}

fn collect_stale(
    dir: &Path,
    written: &BTreeSet<PathBuf>,
    stale: &mut Vec<PathBuf>,
) -> Result<(), Error> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(source) if source.kind() == ErrorKind::NotFound => return Ok(()),
        Err(source) => return Err(prune_error(dir, source)),
    };
    for entry in entries {
        let entry = entry.map_err(|source| prune_error(dir, source))?;
        let path = entry.path();
        let file_type = entry
            .file_type()
            .map_err(|source| prune_error(&path, source))?;
        if file_type.is_dir() {
            collect_stale(&path, written, stale)?;
        } else if file_type.is_file()
            && path.extension().is_some_and(|extension| extension == "rs")
            && !written.contains(&path)
            && is_generated(&path)?
        {
            stale.push(path);
        }
    }
    Ok(())
}

fn is_generated(path: &Path) -> Result<bool, Error> {
    let file = fs::File::open(path).map_err(|source| prune_error(path, source))?;
    let mut first_line = String::new();
    BufReader::new(file)
        .read_line(&mut first_line)
        .map_err(|source| prune_error(path, source))?;
    Ok(first_line.trim_end() == GENERATED_HEADER)
}

fn prune_error(path: &Path, source: io::Error) -> Error {
    Error::Prune {
        path: path.to_owned(),
        source,
    }
}

fn rustfmt_program() -> PathBuf {
    env::var_os("RUSTFMT")
        .filter(|value| !value.is_empty())
        .map_or_else(|| PathBuf::from("rustfmt"), PathBuf::from)
}

#[instrument(skip_all)]
fn run_rustfmt<I, P>(paths: I) -> Result<(), Error>
where
    I: IntoIterator<Item = P>,
    P: AsRef<Path>,
{
    let mut paths = paths.into_iter().peekable();
    if paths.peek().is_none() {
        return Ok(());
    }

    let program = rustfmt_program();
    let mut rustfmt = ProcessCommand::new(&program);
    rustfmt.arg("--edition").arg("2024").arg("--");
    let mut files = 0usize;
    for path in paths {
        rustfmt.arg(path.as_ref());
        files += 1;
    }
    info!(program = %program.display(), files, "running rustfmt");
    let status = rustfmt.status().map_err(|source| Error::RunRustfmt {
        program: program.clone(),
        source,
    })?;

    if status.success() {
        Ok(())
    } else {
        Err(Error::RustfmtFailed { program, status })
    }
}
