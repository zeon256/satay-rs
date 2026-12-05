#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::io::{self, BufRead, BufReader, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::{self, Command as ProcessCommand, ExitStatus};

use argh::FromArgs;
use satay_codegen::{GENERATED_HEADER, GeneratedFile, InvalidCrateName, RootModule, SplitOptions};
use tracing::{error, info, instrument};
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
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();

    let args = argh::from_env();
    if let Err(err) = run(args) {
        error!("{err}");
        process::exit(1);
    }
}

#[instrument(err)]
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

#[instrument(skip_all, fields(input = %command.input.display(), output = %command.output.display()), err)]
fn generate(command: &GenerateCommand) -> Result<(), Error> {
    if command.name.is_some()
        || command.model_path.is_some()
        || command.runtime_path.is_some()
        || command.force
    {
        return Err(Error::Usage(
            "`--name`, `--model-path`, `--runtime-path` and `--force` require `--split`",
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

#[instrument(skip_all, fields(input = %command.input.display(), output = %command.output.display()), err)]
fn generate_split(command: &GenerateCommand) -> Result<(), Error> {
    if command.lib {
        return Err(Error::Usage(
            "`--lib` cannot be combined with `--split`: split packages always use `lib.rs`",
        ));
    }
    let Some(name) = &command.name else {
        return Err(Error::Usage("`--split` requires `--name`"));
    };
    let options = SplitOptions::new(name.as_str())?;
    let spec = read_spec(&command.input)?;
    info!("generating models and client crates");
    let output = satay_codegen::generate_split(&spec, &options)?;

    let model_path = command.model_path.as_deref();
    let runtime_path = command.runtime_path.as_deref();
    let models_dir = command.output.join(options.models_package());
    let client_dir = command.output.join(options.client_package());
    write_manifest(
        &models_dir,
        &manifest::models(&options, output.model_requirements, model_path),
        command.force,
    )?;
    write_manifest(
        &client_dir,
        &manifest::client(&options, output.client_requirements, runtime_path),
        command.force,
    )?;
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

/// Writes a scaffolded manifest unless one exists and `force` is off.
#[instrument(skip(contents), fields(dir = %dir.display()), err)]
fn write_manifest(dir: &Path, contents: &str, force: bool) -> Result<(), Error> {
    let path = dir.join("Cargo.toml");
    if !force && path.exists() {
        info!(
            path = %path.display(),
            "keeping existing manifest; pass `--force` to overwrite"
        );
        return Ok(());
    }
    create_dir_all(dir)?;
    info!(path = %path.display(), "writing manifest");
    fs::write(&path, contents).map_err(|source| Error::WriteOutput { path, source })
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
#[instrument(skip(written), fields(root = %root.display()), err)]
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

#[instrument(skip_all, err)]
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
