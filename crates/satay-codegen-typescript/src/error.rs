//! Error types for TypeScript code generation.

use satay_ir::Diagnostic;

/// Errors returned by [`crate::generate`] and [`crate::generate_split`].
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A TypeScript-backend representability or policy validation error.
    #[error(transparent)]
    TypeScript(#[from] ValidationError),

    /// A semantic diagnostic retained in the input IR graph.
    #[error(transparent)]
    Frontend(#[from] Diagnostic),

    /// An internal codegen error (for example, generated TypeScript failed AST validation).
    #[error("internal TypeScript codegen error: {message}")]
    Internal {
        /// Description of the internal failure.
        message: String,
    },
}

/// Validation failures raised while lowering a [`satay_ir::Api`] to TypeScript.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ValidationError {
    /// A schema uses an unsupported type or shape.
    #[error("{context} uses unsupported schema shape: {reason}")]
    UnsupportedSchema {
        /// Location context of the schema.
        context: String,
        /// Explanation of why the shape is unsupported.
        reason: String,
    },

    /// A coordinate interpretation has an invalid target or configuration.
    #[error("{context} has invalid x-satay coordinates configuration: {reason}")]
    InvalidCoordinates {
        /// Location context of the schema.
        context: String,
        /// Explanation of the invalid configuration.
        reason: String,
    },

    /// Two object properties map to the same TypeScript field name.
    #[error(
        "{context} maps properties `{first_property}` and `{second_property}` to duplicate TypeScript field `{ts_name}`"
    )]
    DuplicateFieldName {
        /// Location context of the object.
        context: String,
        /// First wire property name.
        first_property: String,
        /// Second wire property name.
        second_property: String,
        /// Colliding TypeScript field name.
        ts_name: String,
    },

    /// Two `allOf` branches declare the same wire property.
    #[error("{context} declares duplicate `allOf` property `{property}`")]
    DuplicateAllOfProperty {
        /// Location context of the composition.
        context: String,
        /// Duplicate wire property name.
        property: String,
    },

    /// An `allOf` composition forms a flattening cycle.
    #[error("{context} forms a recursive `allOf` cycle through schema `{schema}`")]
    RecursiveAllOf {
        /// Location context of the composition.
        context: String,
        /// Name of the cyclic component schema.
        schema: String,
    },

    /// A composition branch is invalid for this composition kind.
    #[error("{context} has unsupported composition branch: {reason}")]
    UnsupportedComposition {
        /// Location context of the composition.
        context: String,
        /// Explanation of the invalid composition.
        reason: String,
    },

    /// A discriminator declaration is invalid or inconsistent with its branches.
    #[error("{context} has invalid discriminator: {reason}")]
    InvalidDiscriminator {
        /// Location context of the discriminated union.
        context: String,
        /// Explanation of the discriminator mismatch.
        reason: String,
    },

    /// A string/numeric/array constraint is invalid or contradictory.
    #[error("{context} has invalid constraint: {reason}")]
    InvalidConstraint {
        /// Location context of the constrained schema.
        context: String,
        /// Explanation of the constraint error.
        reason: String,
    },

    /// An operation definition is invalid or uses an unsupported HTTP feature.
    #[error("{context} has invalid operation definition: {reason}")]
    InvalidOperation {
        /// Location context of the operation.
        context: String,
        /// Explanation of the operation error.
        reason: String,
    },

    /// A referenced definition ID was not found in the IR graph.
    #[error("{context} references unknown definition")]
    MissingDefinition {
        /// Location context of the reference.
        context: String,
    },
}
