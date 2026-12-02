use oas3::spec::{self, ExtensionError};
use serde::de::Error as SerdeError;

/// Errors that can occur while validating an OpenAPI document.
///
/// This enum is [`non_exhaustive`](https://doc.rust-lang.org/reference/attributes/type_system.html)
/// so new variants may be added in future releases without a semver break.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ValidationError {
    // -- Document and component shape validation --
    /// The OpenAPI version is not supported.
    ///
    /// Error message: `unsupported OpenAPI version `{version}`; Satay supports OpenAPI 3.1`
    #[error("unsupported OpenAPI version `{version}`; Satay supports OpenAPI 3.1")]
    UnsupportedOpenApiVersion { version: String },

    /// A schema component uses a type that is not supported.
    ///
    /// Error message: `unsupported type `{kind}` in schema `{schema}``
    #[error("unsupported type `{kind}` in schema `{schema}`")]
    UnsupportedComponentType { schema: String, kind: String },

    /// A schema component is missing a required `type`, `$ref`, `enum`, or `properties` declaration.
    ///
    /// Error message: `schema `{schema}` must declare `type`, `$ref`, `enum`, or `properties``
    #[error("schema `{schema}` must declare `type`, `$ref`, `enum`, or `properties`")]
    MissingComponentSchemaType { schema: String },

    /// An object schema is missing the required `properties` field.
    ///
    /// Error message: `object schema `{schema}` must declare `properties``
    #[error("object schema `{schema}` must declare `properties`")]
    MissingObjectProperties { schema: String },

    /// The OpenAPI document is missing the required `paths` field.
    ///
    /// Error message: `OpenAPI document must declare `paths``
    #[error("OpenAPI document must declare `paths`")]
    MissingPaths,

    // -- Enum and schema type validation --
    /// A schema uses an enum with a non-string type.
    ///
    /// Error message: `{context} uses enum type `{kind}`; only string enums are supported`
    #[error("{context} uses enum type `{kind}`; only string enums are supported")]
    UnsupportedEnumType { context: String, kind: String },

    /// A schema declares an enum that is not an array.
    ///
    /// Error message: `{context} has a non-array enum`
    #[error("{context} has a non-array enum")]
    NonArrayEnum { context: String },

    /// A schema declares an enum with no values.
    ///
    /// Error message: `{context} has an empty enum`
    #[error("{context} has an empty enum")]
    EmptyEnum { context: String },

    /// A schema enum contains a non-string value.
    ///
    /// Error message: `{context} contains a non-string enum value; only string enums are supported`
    #[error("{context} contains a non-string enum value; only string enums are supported")]
    NonStringEnumValue { context: String },

    /// A schema declares a `const` value that is not one of its `enum` values.
    ///
    /// Error message: `{context} declares a `const` value that is not in its `enum``
    #[error("{context} declares a `const` value that is not in its `enum`")]
    ConstNotInEnum { context: String },

    /// A typed specification extension could not be deserialized.
    ///
    /// Error message: `{context}: failed to deserialize specification extension at `{path}`: {source}`
    #[error("{context}: failed to deserialize specification extension at `{path}`: {source}")]
    InvalidExtension {
        context: String,
        path: String,
        source: serde_json::Error,
    },
    /// `x-satay.enum-variants` was applied to a schema without enum values.
    ///
    /// Error message: `{context} uses x-satay.enum-variants without enum values`
    #[error("{context} uses x-satay.enum-variants without enum values")]
    SatayEnumVariantsRequireEnum { context: String },

    /// `x-satay.parse-as` was combined with enum values.
    ///
    /// Error message: `{context} cannot combine x-satay.parse-as `{parse_as}` with enum values`
    #[error("{context} cannot combine x-satay.parse-as `{parse_as}` with enum values")]
    SatayParseAsWithEnum { context: String, parse_as: String },

    /// An `x-satay` type option was combined with enum values even though the
    /// option has no enum consumer.
    ///
    /// Error message: `{context} uses x-satay.{keyword} with enum values, but that option does not apply to enums`
    #[error(
        "{context} uses x-satay.{keyword} with enum values, but that option does not apply to enums"
    )]
    SatayOptionUnsupportedWithEnum {
        context: String,
        keyword: &'static str,
    },

    /// A coordinate selector is missing, inconsistent, or selects an invalid target shape.
    #[error("{context} has invalid x-satay coordinates configuration: {reason}")]
    InvalidSatayCoordinates { context: String, reason: String },

    /// A coordinate-specific option was configured without the coordinate codec.
    #[error("{context} uses x-satay.{keyword} without x-satay.parse-as `coordinates`")]
    SatayOptionRequiresCoordinates {
        context: String,
        keyword: &'static str,
    },

    /// A field-local coordinate codec would be lost in this value context.
    #[error(
        "{context} uses a coordinates string codec outside a direct object property; coordinate codecs require a serde-bearing struct field"
    )]
    SatayCoordinatesRequireStructField { context: String },

    /// An `x-satay.enum-variants` entry points at a value that is not in the enum.
    ///
    /// Error message: `{context}.x-satay.enum-variants contains `{wire_name}`, which is not declared in the enum`
    #[error(
        "{context}.x-satay.enum-variants contains `{wire_name}`, which is not declared in the enum"
    )]
    UnknownSatayEnumVariantValue { context: String, wire_name: String },

    /// An `x-satay.enum-variants` entry uses a name reserved for generated fallback variants.
    ///
    /// Error message: `{context}.x-satay.enum-variants[{wire_name:?}] uses reserved fallback variant `{rust_name}``
    #[error(
        "{context}.x-satay.enum-variants[{wire_name:?}] uses reserved fallback variant `{rust_name}`"
    )]
    ReservedSatayEnumVariantName {
        context: String,
        wire_name: String,
        rust_name: String,
    },

    /// Two `x-satay.enum-variants` entries produce the same Rust variant name.
    ///
    /// Error message: `{context}.x-satay.enum-variants maps multiple values to `{rust_name}``
    #[error("{context}.x-satay.enum-variants maps multiple values to `{rust_name}`")]
    DuplicateSatayEnumVariantName { context: String, rust_name: String },

    /// A schema has a `required` field that is not an array.
    ///
    /// Error message: `{context} has a non-array `required` field`
    #[error("{context} has a non-array `required` field")]
    NonArrayRequired { context: String },

    /// A schema `required` array contains a non-string element.
    ///
    /// Error message: `{context} has a non-string required field name`
    #[error("{context} has a non-string required field name")]
    NonStringRequiredField { context: String },

    /// An integer schema uses an unsupported format.
    ///
    /// Error message: `{context} uses unsupported integer format `{format}``
    #[error("{context} uses unsupported integer format `{format}`")]
    UnsupportedIntegerFormat { context: String, format: String },

    /// A number schema uses an unsupported format.
    ///
    /// Error message: `{context} uses unsupported number format `{format}``
    #[error("{context} uses unsupported number format `{format}`")]
    UnsupportedNumberFormat { context: String, format: String },

    /// `x-satay.parse-as` was applied to an unsupported wire schema.
    ///
    /// Error message: `{context} uses x-satay.parse-as `{parse_as}` on `{kind}`; supported parse-as wire schemas are string schemas, plus integer schemas for bool`
    #[error(
        "{context} uses x-satay.parse-as `{parse_as}` on `{kind}`; supported parse-as wire schemas are string schemas, plus integer schemas for bool"
    )]
    SatayParseAsRequiresString {
        context: String,
        parse_as: String,
        kind: String,
    },

    /// Integer-backed boolean parsing was combined with `x-satay.integer-type`.
    ///
    /// Error message: `{context} cannot combine x-satay.parse-as `bool` with x-satay.integer-type `{integer_type}``
    #[error(
        "{context} cannot combine x-satay.parse-as `bool` with x-satay.integer-type `{integer_type}`"
    )]
    SatayParseAsBoolWithIntegerType {
        context: String,
        integer_type: String,
    },

    /// An `x-satay.none-if` array is empty.
    ///
    /// Error message: `{context}.x-satay.none-if must contain at least one string`
    #[error("{context}.x-satay.none-if must contain at least one string")]
    EmptySatayNoneIf { context: String },

    /// `x-satay.none-if` was applied outside a struct property.
    ///
    /// Error message: `{context} uses x-satay.none-if outside a struct field`
    #[error("{context} uses x-satay.none-if outside a struct field")]
    SatayNoneIfRequiresStructField { context: String },

    /// `x-satay.none-if` was not paired with a string-backed parser.
    ///
    /// Error message: `{context} uses x-satay.none-if without a string-backed x-satay.parse-as`
    #[error("{context} uses x-satay.none-if without a string-backed x-satay.parse-as")]
    SatayNoneIfRequiresParsedString { context: String },

    /// `x-satay.none-if` and `x-satay.treat-error-as-none` were combined.
    ///
    /// Error message: `{context} cannot combine x-satay.none-if with x-satay.treat-error-as-none`
    #[error("{context} cannot combine x-satay.none-if with x-satay.treat-error-as-none")]
    ConflictingSatayNoneHandling { context: String },

    /// A boolean string mapping was not paired with a string-backed bool parser.
    ///
    /// Error message: `{context} uses boolean string mappings without string-backed x-satay.parse-as bool`
    #[error("{context} uses boolean string mappings without string-backed x-satay.parse-as bool")]
    SatayBoolMappingRequiresParsedStringBool { context: String },

    /// A boolean string mapping omitted one of its required value lists.
    ///
    /// Error message: `{context} must define both x-satay.true-values and x-satay.false-values`
    #[error("{context} must define both x-satay.true-values and x-satay.false-values")]
    IncompleteSatayBoolMapping { context: String },

    /// A boolean string mapping contains an empty value list.
    ///
    /// Error message: `{context}.x-satay.{keyword} must contain at least one string`
    #[error("{context}.x-satay.{keyword} must contain at least one string")]
    EmptySatayBoolMapping {
        context: String,
        keyword: &'static str,
    },

    /// A value appears in both true and false boolean string mappings.
    ///
    /// Error message: `{context} maps `{value}` as both true and false`
    #[error("{context} maps `{value}` as both true and false")]
    OverlappingSatayBoolMapping { context: String, value: String },

    /// A boolean mapping value is also configured as a null sentinel.
    ///
    /// Error message: `{context} maps `{value}` as both a boolean and x-satay.none-if`
    #[error("{context} maps `{value}` as both a boolean and x-satay.none-if")]
    OverlappingSatayBoolMappingNoneIf { context: String, value: String },

    /// `x-satay.treat-error-as-none` was applied outside an object property.
    ///
    /// Error message: `{context} uses x-satay.treat-error-as-none outside an object property`
    #[error("{context} uses x-satay.treat-error-as-none outside an object property")]
    SatayTreatErrorAsNoneRequiresObjectProperty { context: String },

    /// `x-satay.ignore` was applied outside an object property.
    ///
    /// Error message: `{context} uses x-satay.ignore outside an object property`
    #[error("{context} uses x-satay.ignore outside an object property")]
    SatayIgnoreRequiresObjectProperty { context: String },

    /// `x-satay.ignore: true` was combined with another schema-level `x-satay` option.
    ///
    /// Error message: `{context} cannot combine x-satay.ignore `true` with x-satay.{keyword}`
    #[error("{context} cannot combine x-satay.ignore `true` with x-satay.{keyword}")]
    SatayOptionConflictsWithIgnore {
        context: String,
        keyword: &'static str,
    },

    /// `x-satay.identifier` was applied outside an object property.
    ///
    /// Error message: `{context} uses x-satay.identifier outside an object property`
    #[error("{context} uses x-satay.identifier outside an object property")]
    SatayIdentifierRequiresObjectProperty { context: String },

    /// An explicit property identifier collides with another Rust field after normalization.
    ///
    /// Error message: `{context} maps properties `{first_property}` and `{second_property}` to duplicate Rust field `{rust_name}``
    #[error(
        "{context} maps properties `{first_property}` and `{second_property}` to duplicate Rust field `{rust_name}`"
    )]
    DuplicateSatayIdentifierRustField {
        context: String,
        first_property: String,
        second_property: String,
        rust_name: String,
    },

    /// `x-satay.integer-type` was applied to a non-integer schema.
    ///
    /// Error message: `{context} uses x-satay.integer-type `{integer_type}` on `{kind}`; supported integer-type wire schemas are integer schemas and string schemas with x-satay.parse-as integer-range`
    #[error(
        "{context} uses x-satay.integer-type `{integer_type}` on `{kind}`; supported integer-type wire schemas are integer schemas and string schemas with x-satay.parse-as integer-range"
    )]
    SatayIntegerTypeRequiresInteger {
        context: String,
        integer_type: String,
        kind: String,
    },

    /// An array schema is missing the required `items` field.
    ///
    /// Error message: `{context} array schema must declare `items``
    #[error("{context} array schema must declare `items`")]
    MissingArrayItems { context: String },

    /// A schema defines an inline object instead of using a `$ref`.
    ///
    /// Error message: `{context} is an inline object schema; move it to components/schemas and use `$ref``
    #[error("{context} is an inline object schema; move it to components/schemas and use `$ref`")]
    InlineObjectSchema { context: String },

    /// An object schema has no properties (i.e. acts as a map/dictionary), which is unsupported.
    ///
    /// Error message: `{context} is an object with neither `properties` nor a supported `additionalProperties` schema`
    #[error(
        "{context} is an object with neither `properties` nor a supported `additionalProperties` schema"
    )]
    UnsupportedMapObjectSchema { context: String },

    /// A schema uses an unsupported type.
    ///
    /// Error message: `{context} uses unsupported schema type `{kind}``
    #[error("{context} uses unsupported schema type `{kind}`")]
    UnsupportedSchemaType { context: String, kind: String },

    /// A schema is missing a required `type`, `$ref`, or `enum` declaration.
    ///
    /// Error message: `{context} must declare `type`, `$ref`, or `enum``
    #[error("{context} must declare `type`, `$ref`, or `enum`")]
    MissingSchemaType { context: String },

    /// A JSON Schema boolean schema was used; Satay has no IR equivalent yet.
    ///
    /// Error message: `{context} is a boolean schema; boolean JSON Schemas are not supported yet`
    #[error("{context} is a boolean schema; boolean JSON Schemas are not supported yet")]
    UnsupportedBooleanSchema { context: String },

    /// A schema type array contains more than one non-null type.
    ///
    /// Error message: `{context} declares multiple non-null schema types; Satay supports at most one plus null`
    #[error(
        "{context} declares multiple non-null schema types; Satay supports at most one plus null"
    )]
    MultipleNonNullSchemaTypesUnsupported { context: String },

    /// A schema uses a composition keyword (`allOf`, `anyOf`, `oneOf`) in an unsupported context.
    ///
    /// Error message: `{context} uses `{keyword}`, which is not supported in this context`
    #[error("{context} uses `{keyword}`, which is not supported in this context")]
    UnsupportedComposition {
        context: String,
        keyword: &'static str,
    },

    /// A schema uses a sibling beside `$ref` that Satay cannot apply.
    ///
    /// Error message: `{context} uses unsupported `$ref` sibling `{keyword}``
    #[error("{context} uses unsupported `$ref` sibling `{keyword}`")]
    UnsupportedRefSiblingKeyword { context: String, keyword: String },

    /// An `allOf` schema combines supported struct flattening with another schema keyword.
    ///
    /// Error message: `{context} uses `allOf` with `{keyword}`; only object branch flattening is supported`
    #[error("{context} uses `allOf` with `{keyword}`; only object branch flattening is supported")]
    UnsupportedAllOfSiblingKeyword { context: String, keyword: String },

    /// An `allOf` branch cannot be flattened into a generated Rust struct.
    ///
    /// Error message: `{context}.allOf[{index}] must be a local component schema reference or object schema with properties`
    #[error(
        "{context}.allOf[{index}] must be a local component schema reference or object schema with properties"
    )]
    UnsupportedAllOfBranch { context: String, index: usize },

    /// Two `allOf` branches declare the same object property.
    ///
    /// Error message: `{context} declares duplicate `allOf` property `{property}``
    #[error("{context} declares duplicate `allOf` property `{property}`")]
    DuplicateAllOfProperty { context: String, property: String },

    /// `allOf` component schemas form a recursive flattening cycle.
    ///
    /// Error message: `{context} forms a recursive `allOf` cycle through schema `{schema}``
    #[error("{context} forms a recursive `allOf` cycle through schema `{schema}`")]
    RecursiveAllOf { context: String, schema: String },

    /// A discriminator union branch component recursively contains its own union.
    ///
    /// Error message: `{context} forms a recursive discriminator cycle through branch schema `{schema}``
    #[error("{context} forms a recursive discriminator cycle through branch schema `{schema}`")]
    RecursiveDiscriminatorBranch { context: String, schema: String },

    /// An `anyOf` schema combines a supported union with another schema keyword.
    ///
    /// Error message: `{context} uses `anyOf` with `{keyword}`; only annotation siblings are supported`
    #[error("{context} uses `anyOf` with `{keyword}`; only annotation siblings are supported")]
    UnsupportedAnyOfSiblingKeyword { context: String, keyword: String },

    /// An `anyOf` branch is not a supported union branch.
    ///
    /// Error message: `{context}.anyOf[{index}] must be a local component schema reference, inline string enum, inline primitive schema, or null schema`
    #[error(
        "{context}.anyOf[{index}] must be a local component schema reference, inline string enum, inline primitive schema, or null schema"
    )]
    UnsupportedAnyOfBranch { context: String, index: usize },

    /// A `oneOf` schema combines a supported union with another schema keyword.
    ///
    /// Error message: `{context} uses `oneOf` with `{keyword}`; only annotation siblings are supported`
    #[error("{context} uses `oneOf` with `{keyword}`; only annotation siblings are supported")]
    UnsupportedOneOfSiblingKeyword { context: String, keyword: String },

    /// A `oneOf` branch is not a supported union branch.
    ///
    /// Error message: `{context}.oneOf[{index}] must be a local component schema reference, inline string enum, inline primitive schema, or null schema`
    #[error(
        "{context}.oneOf[{index}] must be a local component schema reference, inline string enum, inline primitive schema, or null schema"
    )]
    UnsupportedOneOfBranch { context: String, index: usize },

    /// A plain `anyOf` or `oneOf` union has more than one null branch.
    ///
    /// Error message: `{context}.{keyword}[{index}] duplicates the union null branch`
    #[error("{context}.{keyword}[{index}] duplicates the union null branch")]
    DuplicateUnionNullBranch {
        context: String,
        keyword: &'static str,
        index: usize,
    },

    /// An open string enum `anyOf` repeats an enum or `const` value across branches.
    ///
    /// Error message: `{context} declares duplicate open string enum value `{value}` across `anyOf` branches`
    #[error(
        "{context} declares duplicate open string enum value `{value}` across `anyOf` branches"
    )]
    DuplicateOpenStringEnumValue { context: String, value: String },

    /// A nullable plain `anyOf` or `oneOf` union has no non-null branches.
    ///
    /// Error message: `{context}.{keyword} must declare at least one non-null branch`
    #[error("{context}.{keyword} must declare at least one non-null branch")]
    NullableUnionWithoutVariants {
        context: String,
        keyword: &'static str,
    },

    /// A plain `anyOf` or `oneOf` union has a branch that is statically shadowed by an earlier branch.
    ///
    /// Error message: `{context}.{keyword}[{index}] is shadowed by earlier branch {shadowed_by} under ordered serde untagged deserialization`
    #[error(
        "{context}.{keyword}[{index}] is shadowed by earlier branch {shadowed_by} under ordered serde untagged deserialization"
    )]
    ShadowedUnionBranch {
        context: String,
        keyword: &'static str,
        index: usize,
        shadowed_by: usize,
    },

    /// A composition schema declares no branches.
    ///
    /// Raised for empty `anyOf` and, today, for empty component `allOf` that is routed
    /// through the shared empty composition-shape check.
    ///
    /// Error message: `{context} must declare at least one `anyOf` branch`
    #[error("{context} must declare at least one `anyOf` branch")]
    EmptyAnyOf { context: String },

    /// `anyOf` component schemas form a recursive union cycle.
    ///
    /// Error message: `{context} forms a recursive `anyOf` cycle through schema `{schema}``
    #[error("{context} forms a recursive `anyOf` cycle through schema `{schema}`")]
    RecursiveAnyOf { context: String, schema: String },

    /// A discriminator union does not use exactly one non-empty `anyOf` or `oneOf` branch list.
    ///
    /// Error message: `{context} discriminator unions must declare exactly one non-empty `anyOf` or `oneOf` branch list`
    #[error(
        "{context} discriminator unions must declare exactly one non-empty `anyOf` or `oneOf` branch list"
    )]
    InvalidDiscriminatorUnion { context: String },

    /// A discriminator union branch is not a local component schema reference.
    ///
    /// Error message: `{context}.{keyword}[{index}] must be a local component schema reference when using `discriminator``
    #[error(
        "{context}.{keyword}[{index}] must be a local component schema reference when using `discriminator`"
    )]
    UnsupportedDiscriminatorBranch {
        context: String,
        keyword: &'static str,
        index: usize,
    },

    /// A discriminator union branch target does not generate as an object struct.
    ///
    /// Error message: `{context} discriminator branch `{schema}` must be an object struct component`
    #[error("{context} discriminator branch `{schema}` must be an object struct component")]
    DiscriminatorBranchNotObject { context: String, schema: String },

    /// A discriminator branch object contains the discriminator property.
    ///
    /// Error message: `{context} discriminator branch `{schema}` contains discriminator property `{property}``
    #[error(
        "{context} discriminator branch `{schema}` contains discriminator property `{property}`"
    )]
    DiscriminatorPropertyConflict {
        context: String,
        schema: String,
        property: String,
    },

    /// A discriminator branch object contains an invalid embedded discriminator property.
    ///
    /// Error message: `{context} discriminator branch `{schema}` property `{property}` must be {expected}`
    #[error("{context} discriminator branch `{schema}` property `{property}` must be {expected}")]
    InvalidDiscriminatorProperty {
        context: String,
        schema: String,
        property: String,
        expected: &'static str,
    },

    /// A discriminator mapping entry targets a non-local schema or a schema outside the union branches.
    ///
    /// Error message: `{context}.discriminator.mapping[{value:?}] targets `{target}`, which is not a local union branch schema`
    #[error(
        "{context}.discriminator.mapping[{value:?}] targets `{target}`, which is not a local union branch schema"
    )]
    InvalidDiscriminatorMapping {
        context: String,
        value: String,
        target: String,
    },

    /// Multiple discriminator mapping values target the same union branch schema.
    ///
    /// Error message: `{context}.discriminator.mapping maps multiple values to branch schema `{schema}``
    #[error("{context}.discriminator.mapping maps multiple values to branch schema `{schema}`")]
    DuplicateDiscriminatorMapping { context: String, schema: String },

    /// A discriminator mapping value disagrees with a branch's embedded discriminator property value.
    ///
    /// Error message: `{context}.discriminator.mapping maps value `{value}` to branch schema `{schema}`, but the branch declares discriminator value `{actual}`
    #[error(
        "{context}.discriminator.mapping maps value `{value}` to branch schema `{schema}`, but the branch declares discriminator value `{actual}`"
    )]
    DiscriminatorMappingValueMismatch {
        context: String,
        schema: String,
        value: String,
        actual: String,
    },

    /// Multiple discriminator branches resolve to the same discriminator value after implicit defaults are applied.
    ///
    /// Error message: `{context}.discriminator resolves multiple branch schemas to value `{value}``
    #[error("{context}.discriminator resolves multiple branch schemas to value `{value}`")]
    DuplicateDiscriminatorValue { context: String, value: String },

    // -- Schema constraint validation --
    /// A string schema specifies a `minLength` greater than its `maxLength`.
    ///
    /// Error message: `{context} has minLength {min_length} greater than maxLength {max_length}`
    #[error("{context} has minLength {min_length} greater than maxLength {max_length}")]
    InvalidStringLengthBounds {
        context: String,
        min_length: u64,
        max_length: u64,
    },

    /// A string schema specifies a `pattern` that is not a valid Rust regular expression.
    ///
    /// Error message: `{context} has invalid regex pattern `{pattern}`: {reason}`
    #[error("{context} has invalid regex pattern `{pattern}`: {reason}")]
    InvalidStringPattern {
        context: String,
        pattern: String,
        reason: String,
    },

    /// A schema uses `uniqueItems`, which cannot be enforced by generated `Vec`-backed types.
    ///
    /// Error message: `{context} uses `uniqueItems`; generated Vec-backed types cannot enforce uniqueness yet`
    #[error(
        "{context} uses `uniqueItems`; generated Vec-backed types cannot enforce uniqueness yet"
    )]
    UniqueItemsUnsupported { context: String },

    /// An array schema specifies `minItems` greater than `maxItems`.
    ///
    /// Error message: `{context} has minItems {min_items} greater than maxItems {max_items}`
    #[error("{context} has minItems {min_items} greater than maxItems {max_items}")]
    InvalidArrayLengthBounds {
        context: String,
        min_items: u64,
        max_items: u64,
    },

    /// A schema uses a keyword that is not safely supported.
    ///
    /// Error message: `{context} uses `{keyword}`, which is not safely supported yet`
    #[error("{context} uses `{keyword}`, which is not safely supported yet")]
    UnsupportedKeyword { context: String, keyword: String },

    /// A schema keyword that must be a non-negative integer has an invalid value.
    ///
    /// Error message: `{context}.{keyword} must be a non-negative integer`
    #[error("{context}.{keyword} must be a non-negative integer")]
    InvalidNonNegativeIntegerKeyword {
        context: String,
        keyword: &'static str,
    },

    /// An `exclusiveMinimum`/`exclusiveMaximum` keyword is present but the corresponding bound is missing.
    ///
    /// Error message: `{context}.{exclusive_keyword} requires `{keyword}``
    #[error("{context}.{exclusive_keyword} requires `{keyword}`")]
    ExclusiveLimitRequiresBound {
        context: String,
        exclusive_keyword: &'static str,
        keyword: &'static str,
    },

    /// A schema keyword that must be a finite number has a non-finite value.
    ///
    /// Error message: `{context}.{keyword} must be a finite number`
    #[error("{context}.{keyword} must be a finite number")]
    InvalidFiniteNumberKeyword {
        context: String,
        keyword: &'static str,
    },

    /// A value expected to be an integer is not.
    ///
    /// Error message: `{context} must be an integer`
    #[error("{context} must be an integer")]
    ExpectedInteger { context: String },

    /// Integer bounds (minimum/maximum) do not permit any value.
    ///
    /// Error message: `{context} integer bounds do not allow any value`
    #[error("{context} integer bounds do not allow any value")]
    EmptyIntegerBounds { context: String },

    /// An exclusive integer minimum overflows `i64`.
    ///
    /// Error message: `exclusive integer minimum overflows`
    #[error("exclusive integer minimum overflows")]
    ExclusiveIntegerMinimumOverflow,

    /// An exclusive integer maximum overflows `i64`.
    ///
    /// Error message: `exclusive integer maximum overflows`
    #[error("exclusive integer maximum overflows")]
    ExclusiveIntegerMaximumOverflow,

    /// Number bounds (minimum/maximum) do not permit any value.
    ///
    /// Error message: `{context} number bounds do not allow any value`
    #[error("{context} number bounds do not allow any value")]
    EmptyNumberBounds { context: String },

    // -- Operation, parameter, and response validation --
    /// An operation does not declare any responses.
    ///
    /// Error message: `operation `{operation_id}` must declare responses`
    #[error("operation `{operation_id}` must declare responses")]
    MissingOperationResponses { operation_id: String },

    /// A value expected to be an array is not.
    ///
    /// Error message: `{context} must be an array`
    #[error("{context} must be an array")]
    ExpectedArray { context: String },

    /// A parameter uses an unsupported location (e.g. cookie) instead of path, query, or header.
    ///
    /// Error message: `{context} parameter `{wire_name}` is in `{location}`; only path, query, and header parameters are supported`
    #[error(
        "{context} parameter `{wire_name}` is in `{location}`; only path, query, and header parameters are supported"
    )]
    UnsupportedParameterLocation {
        context: String,
        wire_name: String,
        location: String,
    },

    /// A parameter uses `content` instead of `schema`.
    ///
    /// Error message: `{context} parameter `{wire_name}` uses `content`; schema parameters are required`
    #[error("{context} parameter `{wire_name}` uses `content`; schema parameters are required")]
    ContentParameterUnsupported { context: String, wire_name: String },

    /// A parameter is missing a required `schema` declaration.
    ///
    /// Error message: `{context} parameter `{wire_name}` must declare schema`
    #[error("{context} parameter `{wire_name}` must declare schema")]
    MissingParameterSchema { context: String, wire_name: String },

    /// A parameter schema declares a default that cannot be represented by the generated input.
    ///
    /// Error message: `parameter `{wire_name}` has invalid default {value}: {reason}`
    #[error("parameter `{wire_name}` has invalid default {value}: {reason}")]
    InvalidParameterDefault {
        wire_name: String,
        value: String,
        reason: String,
    },

    /// A parameter is nullable, which is not supported.
    ///
    /// Error message: `parameter `{wire_name}` is nullable; nullable parameters are not supported`
    #[error("parameter `{wire_name}` is nullable; nullable parameters are not supported")]
    NullableParameterUnsupported { wire_name: String },

    /// A parameter uses `anyOf`, which is not supported for URI/header encoding yet.
    ///
    /// Error message: `parameter `{wire_name}` uses `anyOf`; anyOf parameters are not supported yet`
    #[error("parameter `{wire_name}` uses `anyOf`; anyOf parameters are not supported yet")]
    AnyOfParameterUnsupported { wire_name: String },

    /// A parameter is a map or arbitrary JSON value, which has no URI/header encoding.
    ///
    /// Error message: `parameter `{wire_name}` is a map or JSON value; map parameters are not supported`
    #[error("parameter `{wire_name}` is a map or JSON value; map parameters are not supported")]
    MapParameterUnsupported { wire_name: String },

    /// A path parameter is an array, which is not supported.
    ///
    /// Error message: `path parameter `{wire_name}` is an array; array path parameter styles are not supported`
    #[error(
        "path parameter `{wire_name}` is an array; array path parameter styles are not supported"
    )]
    ArrayPathParameterUnsupported { wire_name: String },

    /// A header parameter is an array, which is not supported.
    ///
    /// Error message: `header parameter `{wire_name}` is an array; array header parameter styles are not supported`
    #[error(
        "header parameter `{wire_name}` is an array; array header parameter styles are not supported"
    )]
    ArrayHeaderParameterUnsupported { wire_name: String },

    /// A path parameter does not set `required: true`.
    ///
    /// Error message: `path parameter `{wire_name}` must set required: true`
    #[error("path parameter `{wire_name}` must set required: true")]
    PathParameterNotRequired { wire_name: String },

    /// A context is missing a required `content` declaration.
    ///
    /// Error message: `{context} must declare content`
    #[error("{context} must declare content")]
    MissingContent { context: String },

    /// A context is missing the required `application/json` content type.
    ///
    /// Error message: `{context} must declare application/json content`
    #[error("{context} must declare application/json content")]
    MissingJsonContent { context: String },

    /// A context's `application/json` content is missing a schema.
    ///
    /// Error message: `{context} application/json content must declare schema`
    #[error("{context} application/json content must declare schema")]
    MissingJsonSchema { context: String },

    /// A response body uses the `default` status, which is not yet supported for decoding.
    ///
    /// Error message: `{context} contains a default response body; default response decoding is not supported yet`
    #[error(
        "{context} contains a default response body; default response decoding is not supported yet"
    )]
    DefaultResponseBodyUnsupported { context: String },

    /// A response contains an invalid HTTP status code string.
    ///
    /// Error message: `{context} contains invalid status code `{status}``
    #[error("{context} contains invalid status code `{status}`")]
    InvalidStatusCode { context: String, status: String },

    /// A response contains a status code outside the valid 100–599 range.
    ///
    /// Error message: `{context} contains out-of-range status code `{status_code}``
    #[error("{context} contains out-of-range status code `{status_code}`")]
    OutOfRangeStatusCode { context: String, status_code: u16 },

    /// A wildcard response status class is outside the valid 1–5 range.
    #[error("{context} contains out-of-range status class `{class}`; expected 1 through 5")]
    OutOfRangeStatusClass { context: String, class: u8 },

    /// A mapped response projection does not lower to an array.
    #[error("{context} mapped response projection must lower to an array")]
    MappedResponseProjectionRequiresArray { context: String },

    /// A response for a given status code is missing `application/json` content.
    ///
    /// Error message: `{context} {status} response must declare application/json content`
    #[error("{context} {status} response must declare application/json content")]
    MissingResponseJsonContent { context: String, status: String },

    /// `x-satay.output` was configured on an operation with no JSON response body.
    ///
    /// Error message: `operation `{operation_id}` uses x-satay.output but has no JSON response body`
    #[error("operation `{operation_id}` uses x-satay.output but has no JSON response body")]
    SatayOutputRequiresResponseBody { operation_id: String },

    /// A response projection selector was applied to a schema that is not an object with fields.
    ///
    /// Error message: `{context} cannot apply x-satay.output.{selector}; expected an object schema with properties`
    #[error(
        "{context} cannot apply x-satay.output.{selector}; expected an object schema with properties"
    )]
    SatayOutputExpectedObject {
        context: String,
        selector: &'static str,
    },

    /// A response projection selector names a field absent from its object schema.
    ///
    /// Error message: `{context} x-satay.output.{selector} `{field}` does not match a declared property`
    #[error("{context} x-satay.output.{selector} `{field}` does not match a declared property")]
    UnknownSatayOutputField {
        context: String,
        selector: &'static str,
        field: String,
    },

    /// `x-satay.output.map-field` follows an unwrapped value that is not an array.
    ///
    /// Error message: `{context} cannot apply x-satay.output.map-field after `{field}`; the unwrapped schema must be an array`
    #[error(
        "{context} cannot apply x-satay.output.map-field after `{field}`; the unwrapped schema must be an array"
    )]
    SatayOutputMapRequiresArray { context: String, field: String },

    /// A path template contains a parameter that is never closed.
    ///
    /// Error message: `path `{path}` contains an unclosed parameter`
    #[error("path `{path}` contains an unclosed parameter")]
    UnclosedPathParameter { path: String },

    /// A path template contains an empty parameter (e.g. `{}`).
    ///
    /// Error message: `path `{path}` contains an empty parameter`
    #[error("path `{path}` contains an empty parameter")]
    EmptyPathParameter { path: String },

    /// A path template references a parameter that is not declared in the operation's parameters.
    ///
    /// Error message: `path `{path}` uses parameter `{name}` but it is not declared`
    #[error("path `{path}` uses parameter `{name}` but it is not declared")]
    UndeclaredPathParameter { path: String, name: String },

    /// A parameter is declared for a path but never used in the path template.
    ///
    /// Error message: `path parameter `{name}` is declared but not used in path `{path}``
    #[error("path parameter `{name}` is declared but not used in path `{path}`")]
    UnusedPathParameter { path: String, name: String },

    // -- Reference resolution and JSON shape validation --
    /// A `$ref` could not be resolved because the referenced component failed validation.
    ///
    /// Error message: `failed to resolve reference `{reference}` in {context}: {source}`
    #[error("failed to resolve reference `{reference}` in {context}: {source}")]
    ResolveReference {
        reference: String,
        context: String,
        #[source]
        source: Box<ValidationError>,
    },

    /// A reference points to an external document; only local (`#`) references are supported.
    ///
    /// Error message: `only local references are supported`
    #[error("only local references are supported")]
    NonLocalReference,

    /// A local reference is not a valid JSON pointer.
    ///
    /// Error message: `local reference must be a JSON pointer`
    #[error("local reference must be a JSON pointer")]
    InvalidLocalReference,

    /// A JSON pointer is missing a required token segment.
    ///
    /// Error message: `missing `{token}``
    #[error("missing `{token}`")]
    MissingJsonPointerToken { token: String },

    /// A `$ref` does not point to the expected `#/components/{section}/…` path.
    ///
    /// Error message: `reference `{reference}` must point to #/components/{section}/...`
    #[error("reference `{reference}` must point to #/components/{section}/...")]
    InvalidComponentReference {
        reference: String,
        section: &'static str,
    },

    /// A local `$ref` chain references itself.
    ///
    /// Error message: `circular reference `{reference}``
    #[error("circular reference `{reference}`")]
    CircularReference { reference: String },

    /// A value expected to be an object is not.
    ///
    /// Error message: `{context} must be an object`
    #[error("{context} must be an object")]
    ExpectedObject { context: String },
}

impl ValidationError {
    /// Wraps an [`ExtensionError`] with a codegen context string such as a schema
    /// or operation identifier.
    pub(crate) fn extension_error(context: &str, source: ExtensionError) -> Self {
        match source {
            ExtensionError::InvalidValue { path, source, .. } => {
                ValidationError::InvalidExtension {
                    context: context.to_owned(),
                    path,
                    source,
                }
            }
            // `x-satay` is always a valid extension name when used by codegen.
            // The invalid-name case only fires when a caller passes a bad name
            // itself; preserve it here as a fallback diagnostic.
            other => ValidationError::InvalidExtension {
                context: context.to_owned(),
                path: name_or_other_path(other),
                source: SerdeError::custom("invalid specification extension"),
            },
        }
    }
}

fn name_or_other_path(error: spec::ExtensionError) -> String {
    match error {
        ExtensionError::InvalidName { name } => name,
        _ => "x-satay".to_owned(),
    }
}
