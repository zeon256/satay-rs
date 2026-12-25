//! Target-specific TypeScript codegen IR lowered from [`satay_ir::Api`].

use satay_ir::{
    ArrayConstraints, BoolMapping, HttpMethod, NumericConstraints, ParameterLocation,
    StringConstraints,
};

/// Complete lowered TypeScript API model ready for rendering.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Api {
    pub(crate) server_url: Option<String>,
    pub(crate) security_schemes: Vec<SecurityScheme>,
    pub(crate) components: Vec<Component>,
    pub(crate) groups: Vec<ApiGroup>,
    pub(crate) operations: Vec<Operation>,
}

/// A credential option exposed on the generated `Api` class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SecurityScheme {
    pub(crate) scheme_name: String,
    pub(crate) ts_name: String,
    pub(crate) setter_name: String,
    pub(crate) transport: CredentialTransport,
    pub(crate) description: Option<String>,
}

/// How the generated client attaches a credential value to every request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CredentialTransport {
    /// Raw value in the named header (`apiKey` in `header`).
    Header(String),
    /// Raw value as the named query pair (`apiKey` in `query`).
    Query(String),
    /// Raw value as the named cookie in the `Cookie` header (`apiKey` in `cookie`).
    Cookie(String),
    /// `Authorization: Bearer <value>`.
    Bearer {
        source: BearerSource,
        /// Declared `bearerFormat` hint (`http` bearer only).
        format: Option<String>,
    },
}

/// Security scheme kind a bearer credential was lowered from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BearerSource {
    Http,
    OAuth2,
    OpenIdConnect,
}

/// One top-level component emitted in `models.ts`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Component {
    pub(crate) source_name: String,
    pub(crate) ts_name: String,
    pub(crate) description: Option<String>,
    pub(crate) recursive: bool,
    pub(crate) kind: ComponentKind,
}

/// Shape of a top-level generated component.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ComponentKind {
    Object(ObjectModel),
    Enum(EnumModel),
    DiscriminatedUnion(DiscriminatedUnionModel),
    Union(Vec<TsType>),
    Range(RangeModel),
    Alias(TsType),
}

/// An object schema with ordered TypeScript fields.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ObjectModel {
    pub(crate) fields: Vec<Field>,
    pub(crate) has_ignored_fields: bool,
}

impl ObjectModel {
    /// Whether this object requires a wire-to-domain `z.codec` wrapper
    /// (due to renamed fields or ignored wire properties).
    pub(crate) fn needs_codec(&self) -> bool {
        self.has_ignored_fields
            || self
                .fields
                .iter()
                .any(|field| field.wire_name != field.ts_name)
    }
}

/// One field of a lowered object schema.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Field {
    pub(crate) wire_name: String,
    pub(crate) ts_name: String,
    pub(crate) description: Option<String>,
    pub(crate) ty: TsType,
    pub(crate) required: bool,
    pub(crate) decoding: FieldDecodePolicy,
}

/// Property-local decoding policy for a field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FieldDecodePolicy {
    PropagateError,
    ErrorAsNull,
    SentinelAsNull(Vec<String>),
}

/// A string enum (closed or open with autocomplete fallback).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EnumModel {
    pub(crate) values: Vec<String>,
    pub(crate) open: bool,
}

/// A discriminator-tagged union of object component branches.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DiscriminatedUnionModel {
    pub(crate) wire_property: String,
    pub(crate) ts_property: String,
    pub(crate) branches: Vec<DiscriminatedBranch>,
}

/// One branch of a discriminated union.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DiscriminatedBranch {
    pub(crate) tag_value: String,
    pub(crate) target_ts_name: String,
    /// True when the branch component itself already declares the discriminator property.
    pub(crate) embedded: bool,
    /// True when the branch's domain type declares the discriminator as exactly
    /// `tag_value` (non-embedded branches, and embedded `const`/singleton-enum tags),
    /// so a `switch` on the domain tag narrows the union to this branch.
    pub(crate) literal_tag: bool,
}

/// A string-encoded numeric range (`{ min: number | null; max: number | null }`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RangeModel {
    pub(crate) integer: bool,
    pub(crate) bounds: NumericConstraints,
}

/// Target-specific TypeScript / Zod schema type expression.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TsType {
    String(StringConstraints),
    StringConst(String),
    Integer(NumericConstraints),
    Number(NumericConstraints),
    Boolean,
    Null,
    JsonValue,
    Array {
        item: Box<TsType>,
        constraints: ArrayConstraints,
    },
    Map(Box<TsType>),
    InlineObject(ObjectModel),
    InlineEnum(EnumModel),
    InlineUnion(Vec<TsType>),
    InlineDiscriminatedUnion(DiscriminatedUnionModel),
    ParsedString(ParsedStringKind),
    ParsedInteger(ParsedIntegerKind),
    Range(RangeModel),
    Named(String),
    Nullable(Box<TsType>),
}

/// String-backed wire types decoded into richer TypeScript values.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ParsedStringKind {
    Integer(NumericConstraints),
    Number(NumericConstraints),
    Bool,
    MappedBool(BoolMapping),
    Date,
    NaiveDatetime,
    OffsetDatetime,
    Time,
    UnixTime,
    /// `format: uri`; validated on both sides, but the domain value stays a `string`.
    Url(StringConstraints),
    Coordinates {
        target_ts_name: String,
        wire_fields: [String; 2],
        ts_fields: [String; 2],
        delimiter: String,
    },
}

/// Integer-backed wire types decoded into richer TypeScript values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ParsedIntegerKind {
    Bool,
    UnixTime,
}

/// One lowered HTTP operation.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Operation {
    pub(crate) fn_name: String,
    pub(crate) type_prefix: String,
    pub(crate) input_name: String,
    pub(crate) response_name: String,
    pub(crate) action_name: String,
    pub(crate) method: HttpMethod,
    pub(crate) path: String,
    pub(crate) path_segments: Vec<PathSegment>,
    pub(crate) description: Option<String>,
    pub(crate) tags: Vec<String>,
    pub(crate) parameters: Vec<Parameter>,
    pub(crate) request_body: Option<RequestBody>,
    pub(crate) responses: Vec<ResponseCase>,
}

/// One segment of an HTTP path template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PathSegment {
    Literal(String),
    Param { wire_name: String, ts_name: String },
}

/// One lowered operation parameter.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Parameter {
    pub(crate) wire_name: String,
    pub(crate) ts_name: String,
    pub(crate) location: ParameterLocation,
    pub(crate) required: bool,
    pub(crate) description: Option<String>,
    pub(crate) ty: TsType,
    pub(crate) default: Option<ParameterDefault>,
}

/// Supported parameter default values.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ParameterDefault {
    String(String),
    Number(f64),
    Bool(bool),
}

/// Lowered JSON request body.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RequestBody {
    pub(crate) ts_name: String,
    pub(crate) media_type: String,
    pub(crate) required: bool,
    pub(crate) description: Option<String>,
    pub(crate) ty: TsType,
}

/// One lowered HTTP response case.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ResponseCase {
    pub(crate) status: ResponseStatus,
    pub(crate) ok: bool,
    pub(crate) description: Option<String>,
    pub(crate) body: Option<TsType>,
    pub(crate) projection: Option<ResponseProjection>,
}

/// Response status selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum ResponseStatus {
    Exact(u16),
    Range(u8),
}

/// Response envelope projection (`x-satay.output`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResponseProjection {
    pub(crate) unwrap_field: String,
    pub(crate) unwrap_required: bool,
    pub(crate) map_field: Option<String>,
    pub(crate) map_required: Option<bool>,
}

/// One `OpenAPI` tag group exposed as a property on `Api`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ApiGroup {
    pub(crate) wire_name: Option<String>,
    pub(crate) ts_name: String,
    pub(crate) class_name: String,
    pub(crate) description: Option<String>,
    pub(crate) operations: Vec<GroupOperation>,
}

/// One method inside a tag group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GroupOperation {
    pub(crate) operation_index: usize,
    pub(crate) method_name: String,
}
