//! Options and output for generating separate models and client crates.

use std::fmt;

use crate::GeneratedFile;

/// Options for generating a models crate and a client crate.
///
/// Use [`SplitOptions::from_base_name`] for the conventional `<name>-models`
/// and `<name>-client` naming, or [`SplitOptions::new`] to choose custom Cargo
/// package names (for example, `nea-models` and `nea-rs`). The client refers to
/// the models through [`SplitOptions::models_crate`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitOptions {
    models_package: String,
    client_package: String,
    models_crate: String,
    client_crate: String,
}

impl SplitOptions {
    /// Creates split options with explicit Cargo package names for the models
    /// and client crates.
    ///
    /// # Errors
    ///
    /// Returns [`SplitOptionsError`] if either package name is not a valid
    /// lowercase Cargo package name, normalizes to a Rust keyword or built-in
    /// crate name, collides with a Satay-managed Cargo dependency, or if both
    /// packages normalize to the same Cargo crate name (treating `-` and `_`
    /// as equivalent).
    pub fn new(
        models_package: impl Into<String>,
        client_package: impl Into<String>,
    ) -> Result<Self, SplitOptionsError> {
        let models_package = models_package.into();
        let client_package = client_package.into();

        validate_package_syntax(&models_package, PackageRole::Models)?;
        validate_package_syntax(&client_package, PackageRole::Client)?;

        let models_crate = models_package.replace('-', "_");
        let client_crate = client_package.replace('-', "_");

        if is_reserved_crate_name(&models_crate) {
            return Err(SplitOptionsError::ReservedCrateName {
                role: PackageRole::Models,
                name: models_package,
            });
        }
        if is_reserved_crate_name(&client_crate) {
            return Err(SplitOptionsError::ReservedCrateName {
                role: PackageRole::Client,
                name: client_package,
            });
        }

        if is_managed_dependency_conflict(&models_crate) {
            return Err(SplitOptionsError::ConflictingDependencyName {
                role: PackageRole::Models,
                name: models_package,
            });
        }
        if is_managed_dependency_conflict(&client_crate) {
            return Err(SplitOptionsError::ConflictingDependencyName {
                role: PackageRole::Client,
                name: client_package,
            });
        }

        if models_crate == client_crate {
            return Err(SplitOptionsError::DuplicatePackageName {
                models: models_package,
                client: client_package,
            });
        }

        Ok(Self {
            models_package,
            client_package,
            models_crate,
            client_crate,
        })
    }

    /// Creates split options deriving `<name>-models` and `<name>-client` from
    /// a base package `name`.
    ///
    /// # Errors
    ///
    /// Returns [`SplitOptionsError::InvalidPackageName`] unless `name` starts
    /// with a lowercase ASCII letter and contains only lowercase ASCII letters,
    /// digits, `-` and `_`.
    pub fn from_base_name(name: impl Into<String>) -> Result<Self, SplitOptionsError> {
        let name = name.into();
        validate_package_syntax(&name, PackageRole::Base)?;
        Self::new(format!("{name}-models"), format!("{name}-client"))
    }

    /// The models Cargo package name (for example, `pets-models`).
    #[must_use]
    pub fn models_package(&self) -> &str {
        &self.models_package
    }

    /// The client Cargo package name (for example, `pets-client` or `nea-rs`).
    #[must_use]
    pub fn client_package(&self) -> &str {
        &self.client_package
    }

    /// The models library crate identifier the client imports (with `-`
    /// normalized to `_`).
    #[must_use]
    pub fn models_crate(&self) -> &str {
        &self.models_crate
    }

    /// The client library crate identifier (with `-` normalized to `_`).
    #[must_use]
    pub fn client_crate(&self) -> &str {
        &self.client_crate
    }
}

/// Which package name failed validation when constructing [`SplitOptions`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageRole {
    /// Base package name used to derive `<name>-models` and `<name>-client`.
    Base,
    /// Models package name.
    Models,
    /// Client package name.
    Client,
}

impl fmt::Display for PackageRole {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Base => "base",
            Self::Models => "models",
            Self::Client => "client",
        };
        f.write_str(label)
    }
}

/// Error returned when constructing [`SplitOptions`] with invalid or
/// conflicting package names.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SplitOptionsError {
    /// A package name does not start with a lowercase ASCII letter or contains
    /// characters outside lowercase ASCII letters, digits, `-`, and `_`.
    #[error(
        "invalid {role} package name `{name}`: expected a lowercase ASCII letter followed by lowercase ASCII letters, digits, `-` or `_`"
    )]
    InvalidPackageName {
        /// Which package name was invalid.
        role: PackageRole,
        /// The rejected package name.
        name: String,
    },

    /// The models and client packages resolve to the same Cargo crate name
    /// (treating `-` and `_` as equivalent).
    #[error(
        "models package `{models}` and client package `{client}` resolve to the same Cargo crate name"
    )]
    DuplicatePackageName {
        /// The models package name.
        models: String,
        /// The client package name.
        client: String,
    },

    /// A package name normalizes to a Rust keyword or built-in crate name.
    #[error(
        "invalid {role} package name `{name}`: cannot use a Rust keyword or built-in crate name"
    )]
    ReservedCrateName {
        /// Which package name was reserved.
        role: PackageRole,
        /// The rejected package name.
        name: String,
    },

    /// A package name collides with a Satay-managed Cargo dependency.
    #[error("invalid {role} package name `{name}`: conflicts with a Satay-managed dependency name")]
    ConflictingDependencyName {
        /// Which package name collided.
        role: PackageRole,
        /// The rejected package name.
        name: String,
    },
}

fn validate_package_syntax(name: &str, role: PackageRole) -> Result<(), SplitOptionsError> {
    let mut chars = name.chars();
    let valid = chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if valid {
        Ok(())
    } else {
        Err(SplitOptionsError::InvalidPackageName {
            role,
            name: name.to_owned(),
        })
    }
}

fn is_reserved_crate_name(crate_name: &str) -> bool {
    matches!(
        crate_name,
        // Rust strict and reserved keywords (including edition 2024 `gen`)
        "as" | "break"
            | "const"
            | "continue"
            | "crate"
            | "else"
            | "enum"
            | "extern"
            | "false"
            | "fn"
            | "for"
            | "if"
            | "impl"
            | "in"
            | "let"
            | "loop"
            | "match"
            | "mod"
            | "move"
            | "mut"
            | "pub"
            | "ref"
            | "return"
            | "self"
            | "static"
            | "struct"
            | "super"
            | "trait"
            | "true"
            | "type"
            | "unsafe"
            | "use"
            | "where"
            | "while"
            | "async"
            | "await"
            | "dyn"
            | "abstract"
            | "become"
            | "box"
            | "do"
            | "final"
            | "gen"
            | "macro"
            | "override"
            | "priv"
            | "try"
            | "typeof"
            | "unsized"
            | "virtual"
            | "yield"
            // Built-in / standard crate names
            | "core"
            | "std"
            | "alloc"
            | "proc_macro"
            | "test"
    )
}

fn is_managed_dependency_conflict(crate_name: &str) -> bool {
    matches!(
        crate_name,
        "satay_model" | "satay_runtime" | "serde" | "http" | "nutype"
    )
}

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
    /// Sources of the models crate.
    pub models: Vec<GeneratedFile>,
    /// Sources of the client crate.
    pub client: Vec<GeneratedFile>,
    /// Dependencies the models crate needs.
    pub model_requirements: ModelRequirements,
    /// Dependencies the client crate needs.
    pub client_requirements: ClientRequirements,
}
