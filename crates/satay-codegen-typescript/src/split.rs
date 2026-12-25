//! Options and output for split TypeScript models and client generation.

use crate::{GeneratedFile, ImportExtension};

/// Options for generating separate TypeScript models and client directories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitOptions {
    /// Module specifier used by the generated client to import models
    /// (for example, `"@acme/petstore-models"` or `"../models"`).
    ///
    /// [`Self::import_extension`] is not added to it. Node does not resolve
    /// directory imports, so name the file there (`"../models/index.ts"`).
    pub models_import: String,
    /// Extension appended to generated relative import and export specifiers
    /// within the client output.
    pub import_extension: ImportExtension,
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
        Ok(Self {
            models_import,
            import_extension: ImportExtension::None,
        })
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
