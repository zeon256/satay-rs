//! Options and output for generating separate models and client crates.

use crate::GeneratedFile;

/// Options for generating a models crate and a client crate.
///
/// The generated packages are always named `<name>-models` and
/// `<name>-client`; the client refers to the models through the
/// `<name>_models` library crate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitOptions {
    name: String,
}

impl SplitOptions {
    /// Creates split options for the base package `name`.
    ///
    /// # Errors
    ///
    /// Returns an error unless `name` starts with a lowercase ASCII letter and
    /// contains only lowercase ASCII letters, digits, `-` and `_`.
    pub fn new(name: impl Into<String>) -> Result<Self, InvalidCrateName> {
        let name = name.into();
        let mut chars = name.chars();
        let valid = chars.next().is_some_and(|c| c.is_ascii_lowercase())
            && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
        if valid {
            Ok(Self { name })
        } else {
            Err(InvalidCrateName(name))
        }
    }

    /// The base package name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The models package name, `<name>-models`.
    #[must_use]
    pub fn models_package(&self) -> String {
        format!("{}-models", self.name)
    }

    /// The client package name, `<name>-client`.
    #[must_use]
    pub fn client_package(&self) -> String {
        format!("{}-client", self.name)
    }

    /// The models library crate name the client imports, `<name>_models`.
    #[must_use]
    pub fn models_crate(&self) -> String {
        self.models_package().replace('-', "_")
    }
}

/// A base package name that cannot form valid Cargo package names.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "invalid package name `{0}`: expected a lowercase ASCII letter followed by lowercase ASCII letters, digits, `-` or `_`"
)]
pub struct InvalidCrateName(pub String);

/// Dependencies the generated models crate needs, derived from the API.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
#[allow(clippy::struct_excessive_bools)]
pub struct ModelRequirements {
    /// A validated newtype is rendered with `nutype`.
    pub nutype: bool,
    /// A validated newtype checks a `pattern`, so `nutype` and `satay-model` need `regex`.
    pub regex: bool,
    /// A model holds a free-form JSON value, so `satay-model/json` is
    /// required even without serde support.
    pub json_value: bool,
    /// A field decodes invalid values as `None`, so serde support also
    /// requires `satay-model/json`.
    pub treat_error_as_none: bool,
    /// A model holds a URI value, so `satay-model/url` is required.
    pub url: bool,
}

/// Dependencies the generated client crate needs, derived from the API.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ClientRequirements {
    /// A model, operation input, or response holds a free-form JSON value, so
    /// `satay-runtime/json` is required even without the `json` feature.
    pub json_value: bool,
    /// A model, operation input, or response holds a URI value, so
    /// `satay-runtime/url` is required.
    pub url: bool,
}

/// Generated sources for a models crate and a client crate.
///
/// File paths are relative to each crate's `src` directory; both roots are
/// `lib.rs`.
#[derive(Debug)]
#[non_exhaustive]
pub struct SplitOutput {
    /// Sources of the `<name>-models` crate.
    pub models: Vec<GeneratedFile>,
    /// Sources of the `<name>-client` crate.
    pub client: Vec<GeneratedFile>,
    /// Dependencies the models crate needs.
    pub model_requirements: ModelRequirements,
    /// Dependencies the client crate needs.
    pub client_requirements: ClientRequirements,
}
