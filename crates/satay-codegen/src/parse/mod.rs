use oas3::spec::Spec as OasSpec;

use crate::Error;
use crate::error::ParseError;
use normalize::NormalizeError;
use satay_codegen_rust::Error as BackendError;
use satay_codegen_rust::GenerateOptions;
use satay_codegen_rust::GeneratedFile;
use satay_codegen_rust::{SplitOptions, SplitOutput};

mod diagnostic;
mod helpers;
mod normalize;
mod reference;
mod resolve;
mod satay;
#[cfg(test)]
mod tests;

#[derive(Debug)]
pub(crate) struct Document {
    spec: OasSpec,
}

/// Normalizes an OpenAPI document into the owned semantic IR graph for Rust.
pub(crate) fn normalize_api(spec: &str) -> Result<satay_ir::Api, Error> {
    normalize::normalize_for_rust(spec, "input.yaml").map_err(map_normalize_error)
}

/// Normalizes an OpenAPI document into the owned target-neutral semantic IR graph.
pub(crate) fn normalize_strict(spec: &str) -> Result<satay_ir::Api, Error> {
    normalize::normalize_spec(spec, "input.yaml").map_err(map_normalize_error)
}

fn map_normalize_error(error: NormalizeError) -> Error {
    match error {
        NormalizeError::Parse(error) => Error::Parse(error),
        NormalizeError::Validation { source, .. } => Error::Validation(*source),
        error => Error::Internal {
            message: error.to_string(),
        },
    }
}

/// Normalizes, lowers through the Rust backend, and translates backend
/// errors into the public facade diagnostics.
pub(crate) fn generate_api(
    spec: &str,
    options: GenerateOptions,
) -> Result<Vec<GeneratedFile>, Error> {
    let api = normalize_api(spec)?;
    satay_codegen_rust::generate(&api, options).map_err(backend_error)
}

/// Like [`generate_api`], but renders separate models and client crates.
pub(crate) fn generate_split_api(spec: &str, options: &SplitOptions) -> Result<SplitOutput, Error> {
    let api = normalize_api(spec)?;
    satay_codegen_rust::generate_split(&api, options).map_err(backend_error)
}

fn backend_error(error: BackendError) -> Error {
    match error {
        BackendError::Rust(error) => Error::Validation(error.into()),
        BackendError::Frontend(error) => match diagnostic::try_restore(error) {
            Ok(error) => Error::Validation(error),
            Err(kind) => Error::Internal {
                message: format!("unrepresentable semantic diagnostic: {kind:?}"),
            },
        },
    }
}

pub(crate) fn parse_document(spec: &str) -> Result<Document, ParseError> {
    let spec = oas3::from_yaml(spec)?;

    Ok(Document { spec })
}
