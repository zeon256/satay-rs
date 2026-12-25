# Satay Extensions

Satay accepts OpenAPI vendor extensions under `x-satay` when the spec's shape alone cannot produce the Rust type you want.

## `skip`

Use `x-satay.skip` on an operation that Satay cannot represent yet, such as a multipart upload or binary download:

```yaml
paths:
  /files:
    post:
      operationId: uploadFile
      x-satay:
        skip: true
      requestBody:
        content:
          multipart/form-data: {}
      responses:
        "204":
          description: Uploaded
```

Skipped operations are not validated or generated. `skip: false` keeps normal behavior. The operation-level `x-satay` value must be an object containing supported operation keys such as `skip` and `output`.

When every operation on a path is skipped, Satay also skips the path-level parameters. Component schemas reachable only from skipped operations are excluded from validation and generation, including transitive references. A schema remains included when a retained operation or an otherwise unreferenced component needs it, preventing dangling generated references.

Skipping does not bypass OpenAPI parsing or the document's reference-resolution pass. The document must still be structurally valid.

## `output`

Use operation-level `x-satay.output` when the JSON response has a wire wrapper but the generated public response should contain a nested payload directly. `unwrap-field` selects one field from the top-level response object:

```yaml
paths:
  /BusServices:
    get:
      operationId: getBusServices
      x-satay:
        output:
          unwrap-field: value
      responses:
        "200":
          description: Bus services
          content:
            application/json:
              schema:
                $ref: "#/components/schemas/BusServicesEnvelope"
```

For a wire response such as:

```json
{
  "odata.metadata": "https://example.test/metadata",
  "value": [{ "ServiceNo": "10" }]
}
```

the generated success response carries the schema type of `value`, such as `Vec<BusService>`, rather than `BusServicesEnvelope`.

Add `map-field` when the unwrapped field is an array of objects and the public payload should contain one field from every item:

```yaml
x-satay:
  output:
    unwrap-field: value
    map-field: Link
```

This projects `{"value": [{"Link": "a"}, {"Link": "b"}]}` into `Vec<String>`. Both selectors must be non-empty and must match declared schema properties. `map-field` requires the unwrapped schema to be an array whose item schema is an object. Optional selected fields become `Option` at the corresponding level. The projection applies to every declared JSON response body for the operation; bodyless responses remain bodyless. An operation with `output` but no JSON response body is rejected.

Generated JSON decoders validate the response's container shape before deserializing the projected payload. Missing selected fields become JSON `null`, so required projected types fail normal serde validation while optional projected types decode as `None`.

## `identifier`

Use `x-satay.identifier` on an object property when its generated public name should differ from its OpenAPI wire name:

```yaml
BusStop:
  type: object
  required: [Description, Latitude, Longitude, RequestIdentifier]
  properties:
    Description:
      type: string
      x-satay:
        identifier: desc
    Latitude:
      type: number
      format: double
      x-satay:
        identifier: lat
    Longitude:
      type: number
      format: double
      x-satay:
        identifier: long
    RequestIdentifier:
      type: string
      x-satay:
        identifier: request-id
```

This generates Rust fields using the requested public semantics while preserving the original wire keys:

```rust
pub struct BusStop {
    #[cfg_attr(feature = "serde", serde(rename = "Description"))]
    pub desc: String,
    #[cfg_attr(feature = "serde", serde(rename = "Latitude"))]
    pub lat: f64,
    #[cfg_attr(feature = "serde", serde(rename = "Longitude"))]
    pub long: f64,
    #[cfg_attr(feature = "serde", serde(rename = "RequestIdentifier"))]
    pub request_id: String,
}
```

The extension value is target-neutral, not a Rust token. It must be one or more lower-kebab-case ASCII words: lowercase letters and digits separated by single hyphens. Satay retains those word boundaries, and the Rust backend renders them as snake_case. Rust keywords use raw identifiers where possible, so `identifier: type` renders as `r#type`. A future backend can apply its own casing and keyword policy to the same words.

`identifier` changes only the generated public symbol. The OpenAPI property key remains the canonical serialization and deserialization name; this extension is therefore distinct from a Serde alias, which accepts additional wire spellings. Omitting `identifier` preserves the existing wire-name-derived behavior exactly. If an explicit identifier collides with another generated Rust field after snake_case normalization and keyword escaping, Satay reports a validation error instead of changing the requested name with a suffix.

`identifier` is valid only on object properties, including beside a property `$ref`. Target-specific names and identifier overrides for schemas, operations, parameters, and enum variants are intentionally outside this extension's scope.

## `ignore`

Use `x-satay.ignore` on an object property that is present on the wire but should not be part of the generated public Rust model:

```yaml
BusArrivalResponse:
  type: object
  additionalProperties: false
  required: [odata.metadata, BusStopCode, Services]
  properties:
    odata.metadata:
      type: string
      format: uri
      x-satay:
        ignore: true
    BusStopCode:
      type: string
    Services:
      type: array
      items:
        type: string
```

This generates a struct without an `odata_metadata` field:

```rust
pub struct BusArrivalResponse {
    pub bus_stop_code: String,
    pub services: Vec<String>,
}
```

With the generated crate's `serde` feature, `odata.metadata` is accepted and discarded during deserialization. Whether the ignored property is required, optional, or nullable does not change the Rust struct, and missing ignored required properties do not cause deserialization to fail.

Serialization is intentionally lossy: an ignored property can never be supplied through or emitted from the generated struct, so deserialize-then-serialize round trips remove it. Do not use `ignore` on a request model when the server requires that property to be sent.

The property's schema and references are still validated. Unlike operation-level `x-satay.skip`, `ignore` does not bypass validation or remove the containing operation or schema; it only prevents the validated property from reaching the generated model. `ignore` is valid only directly on object properties, including beside a property `$ref`. Placement validation is presence-based, so `ignore: false` is also rejected outside an object property.

When `ignore: true`, `ignore` must be the only schema-level key in that property's `x-satay` object. Combining it with any other schema-level option, such as `identifier`, `integer-type`, or `parse-as`, is rejected because generation and decoding options cannot affect a property omitted from the public model. `ignore: false` is equivalent to omitting `ignore` and may coexist normally with other applicable schema-level options.

## Standard `unixtime` Format

Satay supports the OpenAPI format registry's `unixtime` format on `type: integer` and `type: string` schemas. Both generate `satay_runtime::OffsetDateTime` and represent Unix timestamp seconds.

```yaml
StartedAt:
  type: integer
  format: unixtime

StartedAtString:
  type: string
  format: unixtime
```

Integer-backed fields deserialize from JSON numbers and serialize back to numbers. String-backed fields deserialize from JSON strings and serialize back to strings. Path, query, and header parameters encode as decimal seconds.

## `parse-as`

Use `x-satay.parse-as` on `type: string` schemas when an API sends a value as a JSON string but the Rust field should be a stronger type. Serde deserializes from a string and serializes back to a string, so the wire format stays the same.

```yaml
BusStopCode:
  type: string
  x-satay:
    parse-as: u32

Latitude:
  type: string
  x-satay:
    parse-as: f64

EstimatedArrival:
  type: string
  x-satay:
    parse-as: offset-datetime

ReadingDay:
  type: string
  x-satay:
    parse-as: date

ReadingAt:
  type: string
  x-satay:
    parse-as: naive-datetime

FirstBus:
  type: [string, "null"]
  x-satay:
    parse-as: time

Monitored:
  type: integer
  x-satay:
    parse-as: bool
```

For example, a `Bus` struct with `parse-as` fields generates:

```rust
#[cfg(feature = "serde")]
use satay_runtime::{serde_integer, serde_string};

pub struct Bus {
    #[cfg_attr(
        feature = "serde",
        serde(rename = "BusStopCode", with = "serde_string::as_u32")
    )]
    pub bus_stop_code: u32,

    #[cfg_attr(
        feature = "serde",
        serde(rename = "Latitude", with = "serde_string::as_f64")
    )]
    pub latitude: f64,

    #[cfg_attr(
        feature = "serde",
        serde(rename = "EstimatedArrival", with = "serde_string::as_offset_datetime")
    )]
    pub estimated_arrival: satay_runtime::OffsetDateTime,

    #[cfg_attr(
        feature = "serde",
        serde(rename = "ReadingDay", with = "serde_string::as_date")
    )]
    pub reading_day: satay_runtime::Date,

    #[cfg_attr(
        feature = "serde",
        serde(rename = "ReadingAt", with = "serde_string::as_naive_datetime")
    )]
    pub reading_at: satay_runtime::PrimitiveDateTime,

    #[cfg_attr(
        feature = "serde",
        serde(rename = "FirstBus", with = "serde_string::as_time::option")
    )]
    pub first_bus: Option<satay_runtime::Time>,

    #[cfg_attr(
        feature = "serde",
        serde(rename = "Monitored", with = "serde_integer::as_bool")
    )]
    pub monitored: bool,
}
```


The wire format stays a string: serde deserializes from a JSON string and serializes back to one. Supported string-backed `parse-as` values are `u8`, `u16`, `u32`, `u64`, `i8`, `i16`, `i32`, `i64`, `f32`, `f64`, `bool`, `date`, `naive-datetime`, `offset-datetime`, and `time`. Float parsing uses `fast-float`; `date` generates `satay_runtime::Date` and expects `YYYY-MM-DD` values such as `2024-07-16`; optional query parameters become `Option<satay_runtime::Date>` and encode with `satay_runtime::format_date`. `naive-datetime` generates `satay_runtime::PrimitiveDateTime` and expects `YYYY-MM-DDTHH:mm:ss` values such as `2024-07-16T23:59:00`; optional query parameters encode with `satay_runtime::format_naive_datetime`. `offset-datetime` generates `satay_runtime::OffsetDateTime`; `time` generates `satay_runtime::Time` and expects `HHMM` values such as `0620` or `2352`. Nullable `time` fields generate `Option<satay_runtime::Time>` and treat an empty string as `None`. `bool` also supports integer schemas, accepting `1`, `0`, `"1"`, `"0"`, `true`, and `false`; integer-backed bool fields serialize as `1` or `0`.

## `parse-as: coordinates`

Use a field-local string codec to reuse an existing generated object type rather than introduce a separate coordinate type:

```yaml
components:
  schemas:
    Coordinates:
      type: object
      required: [Latitude, Longitude]
      properties:
        Latitude:
          type: number
          format: double
          minimum: -90
          maximum: 90
          x-satay:
            identifier: lat
        Longitude:
          type: number
          format: double
          minimum: -180
          maximum: 180
          x-satay:
            identifier: long
    CarPark:
      type: object
      required: [Location]
      properties:
        Location:
          type: string
          x-satay:
            identifier: coords
            parse-as: coordinates
            target:
              $ref: "#/components/schemas/Coordinates"
            fields: [Latitude, Longitude]
            delimiter: " "
            treat-error-as-none: true
```

This generates `CarPark.coords: Option<Coordinates>`. Valid location strings such as `"1.25 103.5"` construct the existing `Coordinates`, including its existing validated numeric newtypes. Other fields referencing `Coordinates` still deserialize and serialize ordinary JSON objects.

### Target and separator contract

- `target` must contain a local schema `$ref`. Object and numeric aliases are resolved through the existing schema pipeline.
- `fields` must contain exactly two distinct **wire property names**, in input/output order. These are not generated Rust identifiers; `[Longitude, Latitude]` reverses the order even when the fields are renamed to `long` and `lat`.
- The target must generate an object with precisely those two required, nonnullable, strictly decoded numeric fields. Each field must resolve to `f32` or `f64`, with optional existing numeric validation. Object `allOf` composition is supported when its resulting fields meet the same contract.
- Numeric precision and bounds come from the target schema. Satay does not infer geographic meaning from names or add latitude/longitude bounds automatically. Non-finite values are rejected during both decoding and encoding, including for unconstrained numeric fields.
- `delimiter` is a nonempty literal string, defaulting to one ASCII space. Use `","` for comma-separated values or a multi-character separator such as `"::"`. It is not a regex, a decimal separator, or an auto-detection rule; choose a separator that does not occur inside the numbers.
- Input and individual components are trimmed. Exactly two nonempty components are required: extra coordinates, empty components, and repeated separators fail. With the default delimiter, `"1.25  103.5"` is invalid; a tab is not a space separator.
- Serialization emits the configured order and delimiter with the numeric types' canonical display. Original whitespace, exponent notation, and decimal spelling are not preserved.

`target`, `fields`, and `delimiter` are rejected without `parse-as: coordinates`. String constraints and `format` on the coordinate string are rejected: numeric constraints belong on the target's fields instead.

### Missing, invalid, and sentinel values

Without a none-handling option, invalid input fails deserialization. Required nonnullable fields produce `Coordinates`; optional or nullable fields produce `Option<Coordinates>` using the existing missing/null rules.

- `none-if: ["", "-"]` makes only the listed exact strings decode as `None`; other malformed strings remain errors. A required sentinel field serializes `None` as the first configured sentinel.
- `treat-error-as-none: true` makes missing fields, JSON null, non-string JSON, invalid pairs, and target validation failures decode as `None`. This includes strings containing four numbers: no trailing coordinates are silently discarded. `None` is omitted during serialization.
- `none-if` and `treat-error-as-none` remain mutually exclusive. Optional fields are omitted when `None`, including optional sentinel fields.

The codec may be declared directly on an object property or on a string component referenced by an object property. It is field-local: directly using a codec as a request/response body, parameter, array item, map value, union variant, or projected response value is rejected instead of falling back to object serde. Enclosing models containing coordinate fields can still be used in those supported model contexts. A generated alias itself retains the target object's serde; the owning field applies the string representation.

Generated field helpers import `satay_runtime::serde_string::pair` behind `serde`. Strict and sentinel codecs need the generated crate's `serde` feature and `satay-runtime/serde`; lossy decoding additionally requires `json` and `satay-runtime/json`, as with other `treat-error-as-none` fields. Target validation newtypes use the existing `nutype` dependency. No geographic crate or additional public coordinate type is introduced.

## `true-values`, `false-values`, and `unknown-as`

Use `x-satay.true-values` and `x-satay.false-values` together on an inline struct property with `type: string` and `parse-as: bool` when the API uses custom boolean strings:

```yaml
Bfa:
  type: string
  x-satay:
    parse-as: bool
    true-values: ["Y", "Yes", "1", "true"]
    false-values: ["N", "No", "0", "false", ""]
    unknown-as: false
```

Both value lists are required and must be non-empty. A string cannot appear in both lists. Matching is exact and case-sensitive, with no trimming or normalization; empty strings are valid values. Configuring mappings replaces the default string matching for that field. JSON booleans and numeric `0` or `1` retain their natural boolean meaning, while other JSON numbers are rejected.

An unmatched string fails deserialization by default. Optional `unknown-as: true` or `unknown-as: false` instead maps every unmatched string to that boolean. This fallback applies only to strings and can hide upstream wire-format changes; omit it when drift should fail loudly.

Serialization is canonical: `true` uses the first `true-values` entry and `false` uses the first `false-values` entry. Nullable and optional fields keep the normal Satay field rules: nullable fields accept JSON `null`, optional fields accept missing keys, and optional `None` fields are omitted during serialization.

Boolean mappings can be combined with `none-if` when all configured strings are disjoint. Satay rejects overlap between a boolean list and `none-if`. On deserialization, a `none-if` sentinel becomes `None`; all other strings use the boolean mapping and then `unknown-as`, if present. On serialization, `Some(bool)` uses the canonical boolean value, while a required `None` uses the first `none-if` sentinel.

Mappings may be declared directly on an inline struct property or on a reusable string component. Referencing struct fields inherit the mapping. Path, query, and header parameters also support mappings and encode booleans with the first canonical entries. The options are rejected on `$ref` siblings, integer-backed `parse-as: bool`, and other parsers. `none-if` remains field-only.

## `none-if`

Use `x-satay.none-if` on a struct property with a string-backed `parse-as`, or with `format: uri`, when the API uses one or more sentinel strings for an unavailable value:

```yaml
wbgt:
  type: string
  x-satay:
    parse-as: f64
    none-if: [NA, "-"]
```

The list must contain at least one string. Matching is exact and case-sensitive, with no trimming or normalization. Empty strings are valid configured values. Satay checks the raw string against the list and then invokes the normal `parse-as` parser for every non-match, so an unexpected invalid value still fails deserialization.

A field with `none-if` generates `Option<T>`. Required, non-null fields still reject missing keys and JSON `null`; optional fields accept missing keys and `null` as `None`; required nullable fields accept `null`. Existing parser-specific behavior is preserved, including numeric and boolean inputs accepted by `parse-as: bool` and blank optional `time` values.

On serialization, `Some(T)` uses the configured string parser. An optional `None` field is omitted. A required `None` field serializes as the first configured sentinel, so multiple accepted sentinel spellings canonicalize to the first list entry.

`none-if` is supported on inline struct properties using the `serde_string` parsers, including `format: uri` strings. It is not supported on parameters, `$ref` siblings, integer-backed `bool`, `integer-range`, `number-range`, or union payloads. It cannot be combined with `treat-error-as-none`, because that extension intentionally hides every inner deserialization error while `none-if` preserves errors for unconfigured values.

## `integer-type`

Satay infers the smallest Rust integer primitive for unformatted `type: integer` schemas that declare both `minimum` and `maximum`. Unformatted integer schemas with a one-sided non-negative lower bound and no `maximum` infer `u64`. An explicit integer format (`int32`, `int64`, `uint32`, `uint64`) fixes the primitive instead, and bounds become validation newtypes. Bounds that remain narrower than the primitive still generate validation newtypes.

```yaml
Direction:
  type: integer
  minimum: 1
  maximum: 2
```

This generates a constrained newtype backed by `u8`, because `1..=2` fits in `u8` while still needing validation for the exact allowed range.

Use `x-satay.integer-type` to opt out of inference or pick a specific Rust integer primitive:

```yaml
Direction:
  type: integer
  minimum: 1
  maximum: 2
  x-satay:
    integer-type: i32
```

Supported values are `auto`, `u8`, `u16`, `u32`, `u64`, `i8`, `i16`, `i32`, and `i64`. `auto` is the default.

## `enum-variants`

Use `x-satay.enum-variants` on string enums when the wire values are terse codes but the Rust variants should be descriptive. Map each wire value to the desired Rust variant name. `Other` is reserved for generated open-enum fallback semantics and cannot be used as an explicit variant name on open enums. Closed enums may use `Other` as a normal explicit variant name.

```yaml
Type:
  type: string
  enum: [SD, DD, BD, ""]
  x-satay:
    enum-variants:
      SD: SingleDecker
      DD: DoubleDecker
      BD: Bendy
      "": Unknown
```

This generates `SingleDecker`, `DoubleDecker`, `Bendy`, and `Unknown` variants with `serde(rename = "...")` attributes where needed. The `Unknown` variant in this example is an ordinary declared variant for the empty string, not a fallback for undeclared wire values.

`enum-variants` is the only type-level `x-satay` option that applies when `enum` or a supported string `const` is present. Satay rejects `parse-as`, `integer-type`, `none-if`, and boolean string-mapping options on enums instead of discarding them. Property-only options such as `ignore`, `identifier`, and `treat-error-as-none` may still be combined with an inline enum object property because they apply to the field boundary, not the enum type.

## `treat-error-as-none`

Use `x-satay.treat-error-as-none` on a struct field to make the generated field type `Option<T>`. When deserialization of the field's value fails, the field resolves to `None` instead of returning an error.

```yaml
BusServiceArrival:
  type: object
  required: [ServiceNo, NextBus]
  properties:
    ServiceNo:
      type: string
    NextBus:
      $ref: "#/components/schemas/BusArrivalTiming"
      x-satay:
        treat-error-as-none: true
```

When `treat-error-as-none` is `true`, the generated Rust field becomes `Option<BusArrivalTiming>` with a custom deserializer that catches any error and returns `None`:

```rust
use satay_runtime::treat_error_as_none;

pub struct BusServiceArrival {
    pub service_no: String,
    #[cfg_attr(
        feature = "serde",
        serde(
            rename = "NextBus",
            deserialize_with = "treat_error_as_none::deserialize",
            serialize_with = "treat_error_as_none::serialize",
            default,
            skip_serializing_if = "Option::is_none"
        )
    )]
    pub next_bus: Option<BusArrivalTiming>,
}
```

This is useful for APIs that return empty or malformed values in nested objects when data is unavailable, rather than omitting the field or returning `null`. The `treat-error-as-none` extension requires the generated crate's `json` feature.

`treat-error-as-none` is valid only directly on object properties. On a property, `false` is equivalent to omitting the key. Outside an object property, the key is rejected by presence even when its value is `false`.

For a referenced field, place `x-satay` directly beside `$ref` as shown above. Satay supports `description`, `x-satay.treat-error-as-none`, `x-satay.ignore`, and `x-satay.identifier` beside a field `$ref`; other `$ref` siblings are rejected instead of being ignored. An `allOf` wrapper is not required or supported for these extensions.
