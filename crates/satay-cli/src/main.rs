#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::io::{self, BufRead, BufReader, ErrorKind};
use std::path::{Component, Path, PathBuf};
use std::process::{self, Command as ProcessCommand, ExitStatus};

use argh::FromArgs;
use satay_codegen::{GENERATED_HEADER, GeneratedFile, RootModule, SplitOptions, SplitOptionsError};
use satay_codegen_typescript::{
    GENERATED_HEADER as TS_GENERATED_HEADER, GenerateOptions as TsGenerateOptions,
    GeneratedFile as TsGeneratedFile, ImportExtension, SplitOptions as TsSplitOptions,
    SplitOptionsError as TsSplitOptionsError,
};
use tracing::{error, info, instrument, warn};
use tracing_subscriber::EnvFilter;

mod manifest;
#[cfg(test)]
mod manifest_tests;
#[cfg(test)]
mod tests;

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

/// Generate client code from an `OpenAPI` document.
#[derive(Debug, FromArgs)]
#[argh(subcommand, name = "generate")]
struct GenerateCommand {
    #[argh(subcommand)]
    target: GenerateTarget,
}

/// Target language subcommands for `satay generate`.
#[derive(Debug, FromArgs)]
#[argh(subcommand)]
enum GenerateTarget {
    Rust(GenerateRustCommand),
    TypeScript(GenerateTypeScriptCommand),
}

/// Generate Rust client code from an `OpenAPI` document.
#[derive(Debug, FromArgs)]
#[argh(subcommand, name = "rust")]
#[allow(clippy::struct_excessive_bools)] // independent command-line switches
struct GenerateRustCommand {
    /// openAPI YAML or JSON input path.
    #[argh(option, short = 'i')]
    input: PathBuf,

    /// output directory for generated Rust modules, or parent directory for
    /// generated packages with `--split` (optional when both `--models-output`
    /// and `--client-output` are set).
    #[argh(option, short = 'o')]
    output: Option<PathBuf>,

    /// run rustfmt on generated files (honors the `RUSTFMT` environment
    /// variable).
    #[argh(switch)]
    rustfmt: bool,

    /// write the root module as `lib.rs` instead of `mod.rs`.
    #[argh(switch)]
    lib: bool,

    /// generate separate models and client packages instead of a single module
    /// tree.
    #[argh(switch)]
    split: bool,

    /// base package name for `--split` (derives `<name>-models` and
    /// `<name>-client`; optional when both `--models-name` and `--client-name`
    /// are set).
    #[argh(option)]
    name: Option<String>,

    /// models Cargo package name for `--split` (overrides `<name>-models`).
    #[argh(option)]
    models_name: Option<String>,

    /// client Cargo package name for `--split` (overrides `<name>-client`).
    #[argh(option)]
    client_name: Option<String>,

    /// output directory for the `--split` models package (overrides
    /// `<output>/<models-package>`).
    #[argh(option)]
    models_output: Option<PathBuf>,

    /// output directory for the `--split` client package (overrides
    /// `<output>/<client-package>`).
    #[argh(option)]
    client_output: Option<PathBuf>,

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

    /// overwrite existing `Cargo.toml` files of `--split` packages (refuses
    /// manifests that define `[workspace]`).
    #[argh(switch)]
    force: bool,

    /// delete previously generated files that this run no longer produces.
    #[argh(switch)]
    prune: bool,
}

/// Generate TypeScript client code from an `OpenAPI` document.
#[derive(Debug, FromArgs)]
#[argh(subcommand, name = "typescript")]
struct GenerateTypeScriptCommand {
    /// openAPI YAML or JSON input path.
    #[argh(option, short = 'i')]
    input: PathBuf,

    /// output directory for generated TypeScript files, or parent directory for
    /// `--split` (optional when both `--models-output` and `--client-output`
    /// are set).
    #[argh(option, short = 'o')]
    output: Option<PathBuf>,

    /// generate separate models and client directories instead of a single
    /// directory tree.
    #[argh(switch)]
    split: bool,

    /// output directory for the `--split` models (overrides `<output>/models`).
    #[argh(option)]
    models_output: Option<PathBuf>,

    /// output directory for the `--split` client (overrides `<output>/client`).
    #[argh(option)]
    client_output: Option<PathBuf>,

    /// module specifier used by the `--split` client to import models
    /// (defaults to the relative path from `--client-output` to
    /// `--models-output`, plus `/index.<ext>` with `--import-extension`).
    #[argh(option)]
    models_import: Option<String>,

    /// extension appended to relative import specifiers: `none` (default,
    /// for bundlers), `ts` (Node type stripping, Deno, Bun), or `js`
    /// (`NodeNext` with `tsc` emit); not added to `--models-import`.
    #[argh(
        option,
        default = "ImportExtension::None",
        from_str_fn(parse_import_extension)
    )]
    import_extension: ImportExtension,

    /// run oxfmt on generated TypeScript files (honors the `OXFMT` environment
    /// variable).
    #[argh(switch)]
    oxfmt: bool,

    /// delete previously generated files that this run no longer produces.
    #[argh(switch)]
    prune: bool,
}

#[derive(Debug, thiserror::Error)]
enum Error {
    #[error("{0}")]
    Usage(&'static str),

    #[error(transparent)]
    InvalidSplitOptions(#[from] SplitOptionsError),

    #[error(transparent)]
    InvalidTsSplitOptions(#[from] TsSplitOptionsError),

    #[error("failed to determine current working directory: {source}")]
    CurrentDir {
        #[source]
        source: io::Error,
    },

    #[error("output path `{}` is not valid UTF-8", path.display())]
    NonUtf8Path { path: PathBuf },

    #[error(
        "refusing to overwrite `{}` with `--force` because it defines `[workspace]`; use `--sync-manifests` to reconcile satay-managed sections instead",
        path.display()
    )]
    ForceWorkspaceManifest { path: PathBuf },

    #[error("failed to read `{}`: {source}", path.display())]
    ReadInput {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error(transparent)]
    Generate(#[from] satay_codegen::Error),

    #[error(transparent)]
    GenerateTypeScript(#[from] satay_codegen_typescript::Error),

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

    #[error("failed to run `{}`: {source}", program.display())]
    RunOxfmt {
        program: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("`{}` failed with status {status}", program.display())]
    OxfmtFailed {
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
        CliCommand::Generate(command) => match command.target {
            GenerateTarget::Rust(rust) => {
                if rust.split {
                    generate_rust_split(&rust)
                } else {
                    generate_rust(&rust)
                }
            }
            GenerateTarget::TypeScript(ts) => {
                if ts.split {
                    generate_typescript_split(&ts)
                } else {
                    generate_typescript(&ts)
                }
            }
        },
    }
}

#[instrument(skip_all, fields(input = %command.input.display()))]
fn generate_rust(command: &GenerateRustCommand) -> Result<(), Error> {
    if command.name.is_some()
        || command.models_name.is_some()
        || command.client_name.is_some()
        || command.models_output.is_some()
        || command.client_output.is_some()
        || command.model_path.is_some()
        || command.runtime_path.is_some()
        || command.sync_manifests
        || command.force
    {
        return Err(Error::Usage(
            "`--name`, `--models-name`, `--client-name`, `--models-output`, `--client-output`, `--model-path`, `--runtime-path`, `--sync-manifests` and `--force` require `--split`",
        ));
    }
    let Some(output) = &command.output else {
        return Err(Error::Usage("`--output` is required"));
    };
    if output.as_os_str().is_empty() {
        return Err(Error::Usage("`--output` cannot be empty"));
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
    let written = write_sources(output, &files)?;
    if command.prune {
        prune(output, &written, "rs", GENERATED_HEADER)?;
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

struct SplitDirs {
    models: PathBuf,
    client: PathBuf,
    models_rel_from_client: String,
}

fn resolve_split_options(command: &GenerateRustCommand) -> Result<SplitOptions, Error> {
    match (
        command.name.as_deref(),
        command.models_name.as_deref(),
        command.client_name.as_deref(),
    ) {
        (Some(_), Some(models), Some(client)) => {
            let options = SplitOptions::new(models, client)?;
            warn!(
                "`--name` is ignored because both `--models-name` and `--client-name` were specified"
            );
            Ok(options)
        }
        (None, Some(models), Some(client)) => Ok(SplitOptions::new(models, client)?),
        (Some(base), None, None) => Ok(SplitOptions::from_base_name(base)?),
        (Some(base), models, client) => {
            let defaults = SplitOptions::from_base_name(base)?;
            let models_pkg = models.unwrap_or_else(|| defaults.models_package());
            let client_pkg = client.unwrap_or_else(|| defaults.client_package());
            Ok(SplitOptions::new(models_pkg, client_pkg)?)
        }
        (None, _, _) => Err(Error::Usage(
            "`--split` requires `--name`, or both `--models-name` and `--client-name`",
        )),
    }
}

fn resolve_split_dirs(
    command: &GenerateRustCommand,
    options: &SplitOptions,
) -> Result<SplitDirs, Error> {
    if command
        .models_output
        .as_deref()
        .is_some_and(|path| path.as_os_str().is_empty())
    {
        return Err(Error::Usage("`--models-output` cannot be empty"));
    }
    if command
        .client_output
        .as_deref()
        .is_some_and(|path| path.as_os_str().is_empty())
    {
        return Err(Error::Usage("`--client-output` cannot be empty"));
    }
    let (models, client, redundant_output) = match (
        command.output.as_deref(),
        command.models_output.as_deref(),
        command.client_output.as_deref(),
    ) {
        (Some(_), Some(models), Some(client)) => (models.to_path_buf(), client.to_path_buf(), true),
        (None, Some(models), Some(client)) => (models.to_path_buf(), client.to_path_buf(), false),
        (Some(output), models, client) => {
            if output.as_os_str().is_empty() {
                return Err(Error::Usage("`--output` cannot be empty"));
            }
            (
                models.map_or_else(|| output.join(options.models_package()), Path::to_path_buf),
                client.map_or_else(|| output.join(options.client_package()), Path::to_path_buf),
                false,
            )
        }
        (None, _, _) => {
            return Err(Error::Usage(
                "`--split` requires `--output`, or both `--models-output` and `--client-output`",
            ));
        }
    };

    let cwd = if models.is_absolute() && client.is_absolute() {
        None
    } else {
        Some(env::current_dir().map_err(|source| Error::CurrentDir { source })?)
    };
    let norm_models = resolve_lexical(&models, cwd.as_deref());
    let norm_client = resolve_lexical(&client, cwd.as_deref());

    if norm_models == norm_client {
        return Err(Error::Usage(
            "models and client output directories must be distinct",
        ));
    }
    if norm_models.starts_with(norm_client.join("src")) {
        return Err(Error::Usage(
            "models output directory cannot be inside the client crate's `src` directory",
        ));
    }
    if norm_client.starts_with(norm_models.join("src")) {
        return Err(Error::Usage(
            "client output directory cannot be inside the models crate's `src` directory",
        ));
    }

    let models_rel_from_client = relative_cargo_path(&norm_client, &norm_models)?;
    if redundant_output {
        warn!(
            "`--output` is ignored because both `--models-output` and `--client-output` were specified"
        );
    }
    Ok(SplitDirs {
        models,
        client,
        models_rel_from_client,
    })
}

fn resolve_lexical(path: &Path, cwd: Option<&Path>) -> PathBuf {
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        cwd.expect("cwd resolved for relative paths").join(path)
    };
    normalize_lexical(&joined)
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => out.push(prefix.as_os_str()),
            Component::RootDir => out.push(component.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(out.components().next_back(), Some(Component::Normal(_))) {
                    out.pop();
                } else if !out.has_root() {
                    out.push(component.as_os_str());
                }
            }
            Component::Normal(part) => out.push(part),
        }
    }
    out
}

fn relative_cargo_path(from: &Path, to: &Path) -> Result<String, Error> {
    let from_parts = from.components().collect::<Vec<_>>();
    let to_parts = to.components().collect::<Vec<_>>();

    let common = from_parts
        .iter()
        .zip(&to_parts)
        .take_while(|(a, b)| a == b)
        .count();

    if common == 0 && (from.has_root() || to.has_root()) {
        let rendered = to
            .to_str()
            .ok_or_else(|| Error::NonUtf8Path {
                path: to.to_path_buf(),
            })?
            .replace('\\', "/");
        return Ok(rendered);
    }

    let mut segments = vec![];
    for part in &from_parts[common..] {
        if matches!(part, Component::Normal(_)) {
            segments.push("..".to_owned());
        }
    }
    for part in &to_parts[common..] {
        if let Component::Normal(segment) = part {
            let segment = segment.to_str().ok_or_else(|| Error::NonUtf8Path {
                path: to.to_path_buf(),
            })?;
            segments.push(segment.to_owned());
        }
    }

    if segments.is_empty() {
        Ok(".".to_owned())
    } else {
        Ok(segments.join("/"))
    }
}

#[instrument(skip_all, fields(input = %command.input.display()))]
fn generate_rust_split(command: &GenerateRustCommand) -> Result<(), Error> {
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
    let manifest_mode = if command.force {
        ManifestMode::Force
    } else if command.sync_manifests {
        ManifestMode::Sync
    } else {
        ManifestMode::Keep
    };
    let options = resolve_split_options(command)?;
    let dirs = resolve_split_dirs(command, &options)?;
    let spec = read_spec(&command.input)?;
    info!("generating models and client crates");
    let output = satay_codegen::generate_split(&spec, &options)?;

    let model_path = command.model_path.as_deref();
    let runtime_path = command.runtime_path.as_deref();
    let models_plan = plan_manifest(
        &dirs.models,
        manifest_mode,
        || manifest::models(&options, output.model_requirements, model_path),
        |existing| {
            manifest::reconcile_models(existing, &options, output.model_requirements, model_path)
        },
    )?;
    let models_version = manifest::read_package_version(&models_plan.contents);
    let client_plan = plan_manifest(
        &dirs.client,
        manifest_mode,
        || {
            manifest::client_with_models_version(
                &options,
                output.client_requirements,
                runtime_path,
                models_version.as_deref(),
                &dirs.models_rel_from_client,
            )
        },
        |existing| {
            manifest::reconcile_client(
                existing,
                &options,
                output.client_requirements,
                runtime_path,
                models_version.as_deref(),
                &dirs.models_rel_from_client,
            )
        },
    )?;
    apply_manifest(&models_plan)?;
    apply_manifest(&client_plan)?;
    let models_src = dirs.models.join("src");
    let client_src = dirs.client.join("src");
    let models_written = write_sources(&models_src, &output.models)?;
    let client_written = write_sources(&client_src, &output.client)?;
    if command.prune {
        prune(&models_src, &models_written, "rs", GENERATED_HEADER)?;
        prune(&client_src, &client_written, "rs", GENERATED_HEADER)?;
    }
    if command.rustfmt {
        run_rustfmt(models_written.iter().chain(&client_written))?;
    }
    info!("done");
    Ok(())
}

#[instrument(skip_all, fields(input = %command.input.display()))]
fn generate_typescript(command: &GenerateTypeScriptCommand) -> Result<(), Error> {
    if command.models_output.is_some()
        || command.client_output.is_some()
        || command.models_import.is_some()
    {
        return Err(Error::Usage(
            "`--models-output`, `--client-output` and `--models-import` require `--split`",
        ));
    }
    let Some(output) = &command.output else {
        return Err(Error::Usage("`--output` is required"));
    };
    if output.as_os_str().is_empty() {
        return Err(Error::Usage("`--output` cannot be empty"));
    }
    let spec = read_spec(&command.input)?;
    info!("generating TypeScript client code");
    let api = satay_codegen::normalize(&spec)?;
    let files = satay_codegen_typescript::generate(
        &api,
        TsGenerateOptions {
            import_extension: command.import_extension,
        },
    )?;
    let written = write_ts_sources(output, &files)?;
    if command.prune {
        prune(output, &written, "ts", TS_GENERATED_HEADER)?;
    }
    if command.oxfmt {
        run_oxfmt(&written)?;
    }
    info!("done");
    Ok(())
}

#[instrument(skip_all, fields(input = %command.input.display()))]
fn generate_typescript_split(command: &GenerateTypeScriptCommand) -> Result<(), Error> {
    if command
        .models_output
        .as_deref()
        .is_some_and(|path| path.as_os_str().is_empty())
    {
        return Err(Error::Usage("`--models-output` cannot be empty"));
    }
    if command
        .client_output
        .as_deref()
        .is_some_and(|path| path.as_os_str().is_empty())
    {
        return Err(Error::Usage("`--client-output` cannot be empty"));
    }

    let (models_dir, client_dir, redundant_output) = match (
        command.output.as_deref(),
        command.models_output.as_deref(),
        command.client_output.as_deref(),
    ) {
        (Some(_), Some(models), Some(client)) => (models.to_path_buf(), client.to_path_buf(), true),
        (None, Some(models), Some(client)) => (models.to_path_buf(), client.to_path_buf(), false),
        (Some(output), models, client) => {
            if output.as_os_str().is_empty() {
                return Err(Error::Usage("`--output` cannot be empty"));
            }
            (
                models.map_or_else(|| output.join("models"), Path::to_path_buf),
                client.map_or_else(|| output.join("client"), Path::to_path_buf),
                false,
            )
        }
        (None, _, _) => {
            return Err(Error::Usage(
                "`--split` requires `--output`, or both `--models-output` and `--client-output`",
            ));
        }
    };

    let cwd = if models_dir.is_absolute() && client_dir.is_absolute() {
        None
    } else {
        Some(env::current_dir().map_err(|source| Error::CurrentDir { source })?)
    };
    let norm_models = resolve_lexical(&models_dir, cwd.as_deref());
    let norm_client = resolve_lexical(&client_dir, cwd.as_deref());
    if norm_models == norm_client {
        return Err(Error::Usage(
            "models and client output directories must be distinct",
        ));
    }
    if norm_models.starts_with(&norm_client) || norm_client.starts_with(&norm_models) {
        return Err(Error::Usage(
            "models and client output directories cannot overlap",
        ));
    }
    if redundant_output {
        warn!(
            "`--output` is ignored because both `--models-output` and `--client-output` were specified"
        );
    }

    let models_import = if let Some(specifier) = &command.models_import {
        specifier.clone()
    } else {
        let rel = relative_cargo_path(&norm_client, &norm_models)?;
        let mut rel = if !rel.starts_with('.') && !Path::new(&rel).is_absolute() {
            format!("./{rel}")
        } else {
            rel
        };
        // Node ESM does not resolve directory imports, so name the entry file.
        if command.import_extension != ImportExtension::None {
            rel.push_str("/index");
            rel.push_str(command.import_extension.suffix());
        }
        rel
    };
    let mut split_options = TsSplitOptions::new(models_import)?;
    split_options.import_extension = command.import_extension;

    let spec = read_spec(&command.input)?;
    info!("generating split TypeScript models and client");
    let api = satay_codegen::normalize(&spec)?;
    let output = satay_codegen_typescript::generate_split(&api, &split_options)?;

    let models_written = write_ts_sources(&models_dir, &output.models)?;
    let client_written = write_ts_sources(&client_dir, &output.client)?;
    if command.prune {
        prune(&models_dir, &models_written, "ts", TS_GENERATED_HEADER)?;
        prune(&client_dir, &client_written, "ts", TS_GENERATED_HEADER)?;
    }
    if command.oxfmt {
        run_oxfmt(models_written.iter().chain(&client_written))?;
    }
    info!("done");
    Ok(())
}

fn parse_import_extension(value: &str) -> Result<ImportExtension, String> {
    match value {
        "none" => Ok(ImportExtension::None),
        "ts" => Ok(ImportExtension::Ts),
        "js" => Ok(ImportExtension::Js),
        _ => Err(format!(
            "invalid import extension `{value}`; expected `none`, `ts`, or `js`"
        )),
    }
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
        has_workspace: bool,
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
    if !path.exists() {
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
        ManifestMode::Force => {
            if manifest::has_workspace_section(&existing) {
                return Err(Error::ForceWorkspaceManifest { path });
            }
            Ok(PlannedManifest {
                dir: dir.to_owned(),
                path,
                contents: scaffold(),
                action: ManifestAction::Scaffold,
            })
        }
        ManifestMode::Keep => {
            let has_workspace = manifest::has_workspace_section(&existing);
            let action = match reconcile(&existing) {
                Ok(report) => ManifestAction::Keep {
                    changes: report.changes,
                    warnings: report.warnings,
                    invalid_toml: None,
                    has_workspace,
                },
                Err(source) => ManifestAction::Keep {
                    changes: vec![],
                    warnings: vec![],
                    invalid_toml: Some(source.to_string()),
                    has_workspace,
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
            has_workspace,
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
            } else if *has_workspace {
                warn!(
                    path = %plan.path.display(),
                    changes = %changes.join("; "),
                    "existing manifest is out of date; pass `--sync-manifests` to reconcile"
                );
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

/// Writes generated TypeScript files under `root` and returns the set of written paths.
fn write_ts_sources(root: &Path, files: &[TsGeneratedFile]) -> Result<BTreeSet<PathBuf>, Error> {
    let mut written = BTreeSet::new();
    for file in files {
        let path = root.join(&file.path);
        if let Some(parent) = path.parent() {
            create_dir_all(parent)?;
        }
        info!(path = %path.display(), "writing output file");
        fs::write(&path, &file.content).map_err(|source| Error::WriteOutput {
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

/// Deletes files with `extension` under `root` that start with `header` but
/// were not written by this run, then removes directories left empty.
/// Files without the header are never touched.
#[instrument(skip(written), fields(root = %root.display()))]
fn prune(
    root: &Path,
    written: &BTreeSet<PathBuf>,
    extension: &str,
    header: &str,
) -> Result<(), Error> {
    let mut stale = vec![];
    collect_stale(root, written, extension, header, &mut stale)?;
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
    extension: &str,
    header: &str,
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
            collect_stale(&path, written, extension, header, stale)?;
        } else if file_type.is_file()
            && path.extension().is_some_and(|ext| ext == extension)
            && !written.contains(&path)
            && is_generated(&path, header)?
        {
            stale.push(path);
        }
    }
    Ok(())
}

fn is_generated(path: &Path, header: &str) -> Result<bool, Error> {
    let file = fs::File::open(path).map_err(|source| prune_error(path, source))?;
    let mut first_line = String::new();
    BufReader::new(file)
        .read_line(&mut first_line)
        .map_err(|source| prune_error(path, source))?;
    Ok(first_line.trim_end() == header)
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

fn oxfmt_program() -> PathBuf {
    env::var_os("OXFMT")
        .filter(|value| !value.is_empty())
        .map_or_else(|| PathBuf::from("oxfmt"), PathBuf::from)
}

#[instrument(skip_all)]
fn run_oxfmt<I, P>(paths: I) -> Result<(), Error>
where
    I: IntoIterator<Item = P>,
    P: AsRef<Path>,
{
    let mut paths = paths.into_iter().peekable();
    if paths.peek().is_none() {
        return Ok(());
    }

    let cwd = env::current_dir().map_err(|source| Error::CurrentDir { source })?;
    let program = oxfmt_program();
    let mut oxfmt = ProcessCommand::new(&program);
    let mut files = 0usize;
    for path in paths {
        oxfmt.arg(resolve_lexical(path.as_ref(), Some(&cwd)));
        files += 1;
    }
    info!(program = %program.display(), files, "running oxfmt");
    let status = oxfmt.status().map_err(|source| Error::RunOxfmt {
        program: program.clone(),
        source,
    })?;

    if status.success() {
        Ok(())
    } else {
        Err(Error::OxfmtFailed { program, status })
    }
}
