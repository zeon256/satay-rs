//! Options and output for split TypeScript models and client generation.

use crate::GeneratedFile;

/// Options for generating separate TypeScript models and client directories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitOptions {
    /// Module specifier used by the generated client to import models
    /// (for example, `"@acme/petstore-models"` or `"../models"`).
    pub models_import: String,
}

impl SplitOptions {
    /// Creates split options with the given models import specifier.
    ///
    /// # Errors
    ///
    /// Returns [`SplitOptionsError::EmptyModelsImport`] if `models_import` is empty
    /// or whitespace-only.
    pub fn new(models_import: impl Into<String>) -> Result<Self, SplitOptionsError> {
        let models_import = models_import.into();
        if models_import.trim().is_empty() {
            return Err(SplitOptionsError::EmptyModelsImport);
        }
        Ok(Self { models_import })
    }
}

/// Errors produced when validating [`SplitOptions`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SplitOptionsError {
    /// The models import specifier was empty.
    #[error("models import specifier cannot be empty")]
    EmptyModelsImport,
}

/// Generated files partitioned into models and client outputs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitOutput {
    /// Files belonging to the models output (depends only on `zod`).
    pub models: Vec<GeneratedFile>,
    /// Files belonging to the client output (depends on `zod`, `better-result`, and models).
    pub client: Vec<GeneratedFile>,
}
