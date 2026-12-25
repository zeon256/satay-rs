# Supported OpenAPI Subset

Satay targets OpenAPI 3.1.x and a small, typed subset.

## Current Support

- YAML or JSON OpenAPI documents.
- `components.schemas` as Rust structs, string enums, primitive aliases, and constrained newtypes.
- Schema types: `string` (`unixtime` and `uri` recognized specially; other formats are plain strings), `integer` (`int32`, `int64`, `uint32`, `uint64`, `unixtime`, or no format; an explicit format fixes the Rust integer type and bounds become validation newtypes, while unformatted integers infer the smallest Rust type from bounds), `number` (`float`, `double`, or no format), `boolean`, arrays, nullable values expressed as `type: [T, "null"]`, and local `#/components/schemas/...` references. Unformatted non-negative open-ended integers infer `u64`; `unixtime` generates `satay_runtime::OffsetDateTime` from Unix timestamp seconds. String `uri` generates `satay_runtime::Url` in Rust, and in TypeScript a `string` validated with `z.url()`.
- String enums are generated as strict Rust enums. A string `const` is treated as a singleton string enum; a `const` alongside a sibling `enum` narrows to the `const` value when it is one of the enum values and is rejected otherwise. Open string enum shapes such as `anyOf: [{type: string}, {type: string, enum: [...]}]` generate known variants plus `Other(String)` so unknown values round-trip. Open string enums accept any number of `anyOf` branches that are inline string enums and/or string `const` branches (bare `const` without a `type` key included) alongside exactly one unconstrained `{type: string}` branch, merged into one open enum in branch order; repeating a value across branches is rejected. `Other` is reserved only for that open-enum fallback; closed enums may use `Other` as a normal declared variant name.
- `anyOf` and `oneOf` unions whose branches are local `#/components/schemas/...` references, inline string enums, inline string `const` branches (generated as singleton-enum variants; bare `const` without a `type` key included), inline primitive schemas (`string`, `integer`, `number`, `boolean`, or `array` with supported `items`), inline discriminated `oneOf` unions of local component references, or a single inline `type: "null"` branch. Null branches make the union type nullable and are rendered as `Option<Union>`, not as enum variants. Plain unions are rendered as ordered serde-untagged Rust enums; Satay rejects statically detectable inline branch orderings where an earlier branch shadows a later branch. Plain `oneOf` support does not enforce JSON Schema's exact-one validation rule. A nested discriminated `oneOf` with a single branch and an embedded tag collapses to its referenced component, and an untagged union that reduces to a single component reference renders as that component directly, so `anyOf: [$ref, "null"]` renders as `Option<TheComponent>` rather than a one-variant wrapper enum.
- `anyOf` or `oneOf` unions with an OpenAPI `discriminator`, when every branch is a local `#/components/schemas/...` reference to an object struct component. If branch structs do not contain the discriminator property, these render as serde internally tagged Rust enums. If every branch contains the discriminator property as a required non-null singleton string enum or string `const` (mixing `enum` and `const` branch tags is fine when the resolved values are unique), these render as serde untagged Rust enums and keep the branch field. Unmapped internally tagged branches use their component schema name as the wire tag value; explicit `mapping` entries may override individual branches and may target local `#/components/schemas/...` refs or bare component schema names. A redundant sibling `type: object` on a discriminated union is accepted and ignored. A `discriminator` on a plain object schema with no `oneOf`/`anyOf` branches is annotation only and is ignored; the schema generates a plain struct.
- Map schemas: `type: object` with `additionalProperties` and no `properties` generates `std::collections::BTreeMap<String, V>`, where `V` is the validated `additionalProperties` schema (local `$ref`s, primitives, nullable values, and nested maps all work). `additionalProperties: true` generates a freeform `BTreeMap<String, satay_runtime::JsonValue>`. Empty JSON schemas (`{}`, and the post-parse-indistinguishable `anyOf: []` / `allOf: []`) mean "any JSON value" and generate `satay_runtime::JsonValue`; empty-schema components become type aliases. `satay_runtime::JsonValue` is exported behind the runtime's `json` feature (enabled by default), so generated crates from specs using freeform maps or empty schemas need that feature. Structs that also declare `additionalProperties` beside `properties` generate plain structs and ignore the extra-properties allowance. Propertyless `type: object` components with `additionalProperties` follow the same map rules and generate `BTreeMap` (or freeform map) type aliases.
- Rust keyword field names use raw identifiers where Rust allows them, for example an OpenAPI property named `type` generates a Rust field named `r#type`.
- Non-Satay vendor extensions on supported union schemas, such as `x-oaiMeta`, are treated as metadata annotations and ignored by generation.
- `allOf` object schemas whose branches are local component object references or inline object branches, rendered by flattening branch fields into one Rust struct. Component `allOf` uses the component name; nested JSON schemas such as object properties, array items, request bodies, and response bodies generate named inline structs. Annotation-only `allOf` wrappers around a single local `$ref` (only `title`/`description`/examples/non-Satay vendor-extension siblings) unwrap to the referenced component in `anyOf`/`oneOf` branches (any target) and in nested type positions when the target is not a struct-shaped component; struct targets keep field flattening. Flattened object branches that declare `properties` ignore an `additionalProperties` allowance, matching plain component structs; propertyless object branches still reject it.
- Operations for standard HTTP methods with explicit `operationId`, or inferred names from method + path.
- Satay-specific operation-level `x-satay.skip` hints for excluding unsupported operations and their skipped-only component schemas from generation.
- Satay-specific operation-level `x-satay.output` response projection, selecting a top-level `unwrap-field` and optionally mapping one field from every item of an unwrapped array.
- Path, query, and header parameters declared with `schema`.
- Path-level parameters with operation-level overrides.
- JSON request bodies using `application/json` or structured JSON media types such as `application/problem+json`.
- Generated `<operation>_parts` functions that return `satay_runtime::RequestParts<B>` without requiring an HTTP client.
- Generated input constructors and chainable setters for optional operation inputs.
- Optional scalar query and header parameters apply valid schema `default` values when generated inputs are constructed. Numeric, string, boolean, and string-enum defaults are supported; explicit setters override them. Invalid defaults and defaults on unsupported parameter shapes are rejected during generation.
- Generated `SERVER_URL` from the first OpenAPI `servers` entry.
- Generated `encode_<operation>` helpers, behind the generated crate's `json` feature, that produce `http::Request<Vec<u8>>`.
- Generated `decode_<operation>_response` helpers, behind the generated crate's `json` feature, that decode known JSON responses into named PascalCase variants for common RFC 7231 / REST HTTP status codes (falling back to `Status<code>` for unmapped or non-standard codes) and preserve unknown statuses as `UnexpectedStatus(http::StatusCode, Vec<u8>)`.
- OpenAPI `1XX`–`5XX` wildcard response keys, decoded as range variants (`Informational`, `Success`, `Redirection`, `ClientError`, `ServerError`) carrying the concrete `http::StatusCode` plus the JSON body when one is declared; explicit status codes take precedence over the range covering them.
- Generated `Api` action builders, behind the generated crate's `json` feature, for base URL, API-key auth, request construction, and response decoding without choosing a transport.
- Header and query `apiKey` security schemes for generated action builders.
- TypeScript backend: header, query, and cookie `apiKey`, `http` bearer, `oauth2`, and `openIdConnect` security schemes; operations whose required security cannot be sent fail generation. See the [TypeScript backend README](../crates/satay-codegen-typescript/README.md#authentication).
- Percent-encoded path and query values.
- Repeated query parameters for array query values.
- Optional fields and optional request bodies.
- `serde` derives and field renames behind the generated crate's `serde` feature.
- Satay-specific `x-satay.parse-as` hints for string fields whose wire values should become stronger Rust types (`date`, `naive-datetime`, `offset-datetime`, `time`, numeric primitives, and others).
- Field-local `x-satay.parse-as: coordinates` codecs that reuse a referenced generated two-number object, with explicit field order, a configurable literal delimiter, existing numeric validation, and optional/sentinel/lossy decoding. See [coordinate codecs](extensions.md#parse-as-coordinates) for placement and serialization rules.
- Satay-specific `x-satay.true-values`, `x-satay.false-values`, and `x-satay.unknown-as` options for exact, canonical string-backed boolean mappings on struct fields and parameters.
- Satay-specific `x-satay.none-if` sentinel lists for string-backed parsed struct fields, producing `Option<T>` while preserving errors for unconfigured invalid strings.
- Satay-specific `x-satay.integer-type` hints for overriding inferred Rust integer primitives.
- Satay-specific `x-satay.enum-variants` hints for naming generated Rust enum variants.
- Satay-specific `x-satay.treat-error-as-none` hints for struct fields where deserialization errors should produce `None` instead of failing.
- Satay-specific `x-satay.ignore` hints for validated wire-only object properties that should be accepted during deserialization but omitted from generated public structs and serialization.
- Satay-specific `x-satay.identifier` overrides for target-neutral public property names, using canonical lower-kebab-case words that the Rust backend renders as snake_case while preserving the original wire key.
- Validation constraints rendered through `nutype` for:
  - string `minLength` / `maxLength`
  - string `pattern` through `nutype`'s `regex` validator
  - integer and number `minimum` / `maximum` with `exclusiveMinimum` / `exclusiveMaximum`
  - array `minItems` / `maxItems`

## Not Supported Yet

These are known gaps rather than silent compatibility promises:

- OpenAPI 3.0.x documents.
- Remote or file `$ref`s.
- Retries, non-API-key authentication in the Rust backend, server variables, or automatic server selection beyond the first `servers` entry.
- Cookie parameters.
- `content` parameters; parameters must use `schema`.
- Nullable required parameters and nullable path parameters. On optional query/header parameters, nullability (`anyOf`/`oneOf` with a `type: "null"` branch, or `type: [T, "null"]`) folds into optionality and renders `Option<T>`.
- Array path parameters and OpenAPI parameter style/explode variants beyond repeated query pairs.
- Non-JSON request or response bodies, including form, multipart, and raw byte bodies.
- Default response bodies.
- Inline object schemas outside `components.schemas`, except supported object-branch `allOf` schemas that generate named inline structs.
- Map or JSON-value parameters, objects with neither `properties` nor a supported `additionalProperties` schema, and `additionalProperties: false` on propertyless objects.
- `anyOf`/`oneOf` inline object branches, nested plain (undiscriminated) union branches, nested discriminated `anyOf` branches, duplicate or null-only `anyOf`/`oneOf` null branches, `anyOf`/`oneOf` parameters (except the optional query/header nullable shape above), recursive union cycles, full JSON Schema `anyOf`/`oneOf` validation semantics, discriminator union branches that are ref-only component aliases, mixed embedded discriminator branches where only some branch structs contain the discriminator property, embedded discriminator properties that are optional or not singleton string enums or string consts, `const` values that disagree with a sibling `enum`, discriminator mappings that disagree with embedded branch tag values, multiple discriminator mapping values targeting the same branch, remote or absolute discriminator mapping targets, OpenAPI `allOf` base discriminator/inheritance patterns, `allOf` parameters, and `allOf` scalar/intersection semantics.
- JSON Schema boolean schemas (`true` / `false`), except `additionalProperties: true` for freeform maps.
- `$ref` siblings other than Satay-owned `x-satay` extensions.
- Non-string enums.
- Numeric `multipleOf`.
- Array `uniqueItems`.
- Object `minProperties` / `maxProperties`.

## Roadmap

- Schema coverage: inline objects and broader composition semantics.
- Parameter support: header/cookie parameters and OpenAPI style/explode encoding.
- Body support beyond JSON: form data, multipart, and bytes.
- Validated schema references and remote reference loading.
- First-class examples for common transports, keeping generated clients Sans-IO.
