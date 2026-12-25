#![allow(clippy::too_many_lines)]

use std::fs;
use std::path::Path;

use satay_ir::{
    AdditionalProperties, CompositionKind, HttpMethod, ParameterLocation, ResponseStatus,
    StringInterpretation, StringScalar, TypeExpr,
};

use crate::{
    GENERATED_HEADER, GenerateOptions, GeneratedFile, ImportExtension, SplitOptions, generate,
    generate_split,
};

fn generate_from_yaml(yaml: &str) -> Vec<GeneratedFile> {
    let api = satay_codegen::normalize(yaml).expect("normalize spec");
    generate(&api, GenerateOptions::default()).expect("generate TypeScript")
}

fn find_file<'a>(files: &'a [GeneratedFile], path: &str) -> &'a str {
    files.iter().find(|f| f.path == path).map_or_else(
        || {
            let paths = files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>();
            panic!("missing file `{path}`; generated: {paths:?}")
        },
        |f| f.content.as_str(),
    )
}

#[test]
fn generates_auto_camelcase_codec_and_dual_discriminant_responses() {
    let spec = r##"
openapi: 3.1.0
info:
  title: Bus API
  version: 1.0.0
servers:
  - url: https://api.example.test
components:
  securitySchemes:
    ApiKeyAuth:
      type: apiKey
      in: header
      name: AccountKey
  schemas:
    BusStop:
      type: object
      required: [BusStopCode, Description, Latitude]
      properties:
        BusStopCode:
          type: string
          minLength: 5
          maxLength: 5
        Description:
          type: string
          x-satay:
            identifier: desc
        Latitude:
          type: string
          x-satay:
            parse-as: f64
        OptionalNote:
          type: string
paths:
  /bus-stops/{code}:
    get:
      operationId: getBusStop
      tags: [Bus]
      parameters:
        - name: code
          in: path
          required: true
          schema:
            type: string
        - name: include_meta
          in: query
          required: false
          schema:
            type: boolean
      responses:
        "200":
          description: Found
          content:
            application/json:
              schema:
                $ref: "#/components/schemas/BusStop"
        "404":
          description: Not found
"##;

    let files = generate_from_yaml(spec);

    let models = find_file(&files, "models.ts");
    assert!(models.starts_with(GENERATED_HEADER));
    assert!(models.contains("export interface BusStop {"));
    assert!(models.contains("export const BusStopSchema = /*#__PURE__*/ z.codec("));
    assert!(models.contains("busStopCode: string;"));
    assert!(models.contains("desc: string;"));
    assert!(models.contains("latitude: number;"));
    assert!(models.contains("optionalNote?: string;"));
    assert!(models.contains("z.custom<BusStop>(__isRecord"));
    assert!(models.contains("export type BusStopWire = z.input<typeof BusStopSchema>;"));
    assert!(!models.contains("better-result"));

    let op = find_file(&files, "operations/getBusStop.ts");
    assert!(op.contains("status: 200;"));
    assert!(op.contains("ok: true;"));
    assert!(op.contains("statusCode: 200;"));
    assert!(op.contains("headers: Record<string, string>;"));
    assert!(op.contains("body: BusStop;"));
    assert!(op.contains("status: 404;"));
    assert!(op.contains("ok: false;"));
    assert!(op.contains("status: \"unexpected\";"));
    assert!(op.contains("export class GetBusStopAction implements Action<GetBusStopResponse>"));

    let api = find_file(&files, "api.ts");
    assert!(api.contains("export const SERVER_URL = \"https://api.example.test\";"));
    assert!(api.contains("withApiKeyAuth(value: string | undefined): Api"));
    assert!(api.contains("get bus(): BusApi"));

    let group = find_file(&files, "groups/bus.ts");
    assert!(group.contains("export class BusApi"));
    assert!(group.contains("getBusStop(input: GetBusStopInput): GetBusStopAction"));

    let fetch_adapter = find_file(&files, "fetch.ts");
    assert!(fetch_adapter.contains("export async function send<TResponse>"));
    assert!(fetch_adapter.contains("export function createSender("));
    assert!(fetch_adapter.contains("{@link send}"));
    assert!(
        fetch_adapter
            .contains("export class TransportError extends TaggedError(\"TransportError\")")
    );

    // Runtime prunes ProjectionError when no x-satay.output is used
    let runtime = find_file(&files, "runtime.ts");
    assert!(!runtime.contains("ProjectionError"));
    assert!(runtime.contains("new URL(url)"));

    // Root index omits internal runtime helpers
    let index = find_file(&files, "index.ts");
    assert!(!index.contains("appendQueryPair"));
    assert!(!index.contains("export * from \"./runtime\""));
}

#[test]
fn generates_open_string_enums_and_flat_discriminated_unions() {
    let spec = r##"
openapi: 3.1.0
info:
  title: Unions
  version: 1.0.0
components:
  schemas:
    Status:
      anyOf:
        - type: string
          enum: [active, paused]
        - type: string
    ClickPayload:
      type: object
      required: [x, y]
      properties:
        x:
          type: number
        y:
          type: number
    ScrollPayload:
      type: object
      required: [delta]
      properties:
        delta:
          type: number
    Event:
      oneOf:
        - $ref: "#/components/schemas/ClickPayload"
        - $ref: "#/components/schemas/ScrollPayload"
      discriminator:
        propertyName: event_type
        mapping:
          click: "#/components/schemas/ClickPayload"
          scroll: "#/components/schemas/ScrollPayload"
paths: {}
"##;

    let files = generate_from_yaml(spec);
    let models = find_file(&files, "models.ts");
    assert!(
        models.contains("export type Status = \"active\" | \"paused\" | (string & {});"),
        "models:\n{models}"
    );
    assert!(
        models.contains("eventType: \"click\""),
        "expected flat camelCase discriminator tag; models:\n{models}"
    );
    assert!(
        models.contains("eventType: \"scroll\""),
        "models:\n{models}"
    );
}

#[test]
fn generates_recursive_schemas_and_allof_inline_objects() {
    let spec = r##"
openapi: 3.1.0
info:
  title: Recursive
  version: 1.0.0
components:
  schemas:
    Node:
      type: object
      required: [label, meta]
      properties:
        label:
          type: string
        meta:
          allOf:
            - type: object
              required: [created_at]
              properties:
                created_at:
                  type: string
                  x-satay:
                    parse-as: offset-datetime
        children:
          type: array
          items:
            $ref: "#/components/schemas/Node"
paths: {}
"##;

    let files = generate_from_yaml(spec);
    let models = find_file(&files, "models.ts");
    assert!(
        models.contains("export interface Node"),
        "models:\n{models}"
    );
    assert!(
        models.contains("z.lazy(() => NodeSchema)"),
        "models:\n{models}"
    );
    assert!(models.contains("createdAt: Date;"), "models:\n{models}");
}

#[test]
fn generates_inline_objects_from_hand_built_ir() {
    let mut builder = satay_ir::ApiBuilder::new();
    let id = builder.reserve_definition();
    let inner_obj = TypeExpr::Object(satay_ir::ObjectSchema {
        properties: vec![satay_ir::Property {
            wire_name: "nested_value".to_owned(),
            required: true,
            value: satay_ir::SchemaUse::new(TypeExpr::String(satay_ir::StringSchema::default())),
            policy: satay_ir::PropertyPolicy::default(),
        }],
        additional_properties: AdditionalProperties::Unspecified,
    });
    builder
        .define(
            id,
            satay_ir::Definition {
                source_name: "Wrapper".to_owned(),
                schema: satay_ir::SchemaUse::new(TypeExpr::Object(satay_ir::ObjectSchema {
                    properties: vec![satay_ir::Property {
                        wire_name: "meta".to_owned(),
                        required: true,
                        value: satay_ir::SchemaUse::new(inner_obj),
                        policy: satay_ir::PropertyPolicy::default(),
                    }],
                    additional_properties: AdditionalProperties::Unspecified,
                })),
            },
        )
        .expect("define Wrapper");
    let api = builder.finish().expect("finish IR");
    let files = generate(&api, GenerateOptions::default()).expect("generate TS");
    let models = find_file(&files, "models.ts");
    assert!(models.contains("nestedValue: string;"), "models:\n{models}");
}

#[test]
fn generates_split_models_and_client() {
    let spec = r##"
openapi: 3.1.0
info:
  title: Split Test
  version: 1.0.0
servers:
  - url: https://example.test
components:
  schemas:
    Pet:
      type: object
      required: [id, name]
      properties:
        id:
          type: integer
        name:
          type: string
paths:
  /pets:
    get:
      operationId: listPets
      responses:
        "200":
          description: OK
          content:
            application/json:
              schema:
                type: array
                items:
                  $ref: "#/components/schemas/Pet"
"##;

    let api = satay_codegen::normalize(spec).expect("normalize");
    let split = generate_split(&api, &SplitOptions::new("@acme/pets-models").unwrap())
        .expect("generate split");

    let models_index = find_file(&split.models, "index.ts");
    assert!(models_index.contains("export const PetSchema = /*#__PURE__*/ z.object("));
    assert!(!models_index.contains("better-result"));

    let op = find_file(&split.client, "operations/listPets.ts");
    assert!(op.contains("from \"@acme/pets-models\""));
    assert!(op.contains("from \"better-result\""));

    let client_index = find_file(&split.client, "index.ts");
    assert!(client_index.contains("export * from \"@acme/pets-models\";"));
}

#[test]
fn avoids_operation_response_name_collision_with_component_schema() {
    let spec = r##"
openapi: 3.1.0
info:
  title: Collision Test
  version: 1.0.0
components:
  schemas:
    PsiResponse:
      type: object
      required: [code]
      properties:
        code:
          type: integer
paths:
  /psi:
    get:
      operationId: psi
      responses:
        "200":
          description: OK
          content:
            application/json:
              schema:
                $ref: "#/components/schemas/PsiResponse"
"##;

    let files = generate_from_yaml(spec);
    let op = find_file(&files, "operations/psi.ts");
    assert!(
        op.contains("export type PsiOperationResponse ="),
        "expected fallback operation response name, got:\n{op}"
    );
    assert!(
        op.contains("implements Action<PsiOperationResponse>"),
        "expected Action to use PsiOperationResponse, got:\n{op}"
    );
}

#[test]
fn generates_all_workspace_fixtures_cleanly() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir.parent().unwrap().parent().unwrap();
    // Same set `tests/typescript/generate.sh` lints: every fixture plus the example spec.
    let mut fixtures = fs::read_dir(repo_root.join("tests/fixtures"))
        .expect("read tests/fixtures")
        .map(|entry| entry.expect("fixture entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "yaml"))
        .collect::<Vec<_>>();
    fixtures.sort();
    fixtures.push(repo_root.join("examples/openapi.yaml"));

    for path in fixtures {
        let rel = path.display();
        let yaml = fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let files = generate_from_yaml(&yaml);
        assert!(
            !files.is_empty(),
            "expected generated files for fixture {rel}"
        );
    }
}

#[test]
fn emits_inline_helpers_inside_operation_files() {
    // Use hand-built IR to exercise inline object requestBody + inline codec/range responseBody
    // directly inside an operation file (not backed by named component schemas).
    let mut builder = satay_ir::ApiBuilder::new();

    let req_obj = satay_ir::SchemaUse::new(TypeExpr::Object(satay_ir::ObjectSchema {
        properties: vec![
            satay_ir::Property {
                wire_name: "metric_count".to_owned(),
                required: true,
                value: satay_ir::SchemaUse::new(TypeExpr::String(satay_ir::StringSchema {
                    interpretation: StringInterpretation::Scalar(StringScalar::I32),
                    ..satay_ir::StringSchema::default()
                })),
                policy: satay_ir::PropertyPolicy::default(),
            },
            satay_ir::Property {
                wire_name: "score_range".to_owned(),
                required: true,
                value: satay_ir::SchemaUse::new(TypeExpr::String(satay_ir::StringSchema {
                    interpretation: StringInterpretation::IntegerRange {
                        representation: None,
                        bounds: satay_ir::NumericConstraints::default(),
                    },
                    ..satay_ir::StringSchema::default()
                })),
                policy: satay_ir::PropertyPolicy::default(),
            },
        ],
        additional_properties: AdditionalProperties::Unspecified,
    }));

    let resp_schema = satay_ir::SchemaUse::new(TypeExpr::String(satay_ir::StringSchema {
        interpretation: StringInterpretation::Scalar(StringScalar::NaiveDatetime),
        ..satay_ir::StringSchema::default()
    }));

    builder.set_http(satay_ir::HttpApi {
        paths: vec![satay_ir::PathItem {
            path: "/metrics".to_owned(),
            parameters: vec![],
            operations: vec![satay_ir::Operation {
                responses_diagnostic: None,
                source_id: Some("recordMetric".to_owned()),
                method: HttpMethod::Post,
                description: None,
                tags: vec![],
                parameters: vec![],
                request_body: Some(satay_ir::RequestBody {
                    description: None,
                    required: true,
                    content: vec![satay_ir::MediaType {
                        media_type: "application/json".to_owned(),
                        schema: Some(req_obj),
                        source: None,
                    }],
                    source: None,
                }),
                responses: vec![satay_ir::Response {
                    status: ResponseStatus::Exact(200),
                    description: None,
                    content: vec![satay_ir::ResponseMediaType {
                        media: satay_ir::MediaType {
                            media_type: "application/json".to_owned(),
                            schema: Some(resp_schema),
                            source: None,
                        },
                        projection: None,
                    }],
                    source: None,
                }],
                servers: None,
                security: None,
                interpretation: satay_ir::OperationInterpretation::default(),
                source: None,
            }],
            servers: None,
            source: None,
        }],
        ..satay_ir::HttpApi::default()
    });

    let api = builder.finish().expect("finish IR");
    let files = generate(&api, GenerateOptions::default()).expect("generate TS");
    let op = find_file(&files, "operations/recordMetric.ts");
    assert!(op.contains("import { z } from \"zod\";"), "op:\n{op}");
    assert!(op.contains("const __isRecord ="), "op:\n{op}");
    assert!(op.contains("const __stringToInt ="), "op:\n{op}");
    assert!(op.contains("function __rangeCodec("), "op:\n{op}");
    assert!(op.contains("const __isoNaiveDatetimeToDate ="), "op:\n{op}");
}

#[test]
fn encodes_inline_codec_parameters_and_header_arrays() {
    let spec = r#"
openapi: 3.1.0
info:
  title: Param Codecs
  version: 1.0.0
paths:
  /items/{item_id}:
    get:
      operationId: searchItems
      parameters:
        - name: item_id
          in: path
          required: true
          schema:
            type: string
            x-satay:
              parse-as: i32
        - name: window
          in: query
          required: false
          schema:
            type: string
            minimum: -10
            maximum: 100
            x-satay:
              parse-as: integer-range
              integer-type: i32
        - name: dates
          in: query
          required: false
          schema:
            type: array
            items:
              type: string
              x-satay:
                parse-as: date
        - name: X-Tags
          in: header
          required: false
          schema:
            type: array
            items:
              type: string
        - name: X-Dates
          in: header
          required: true
          schema:
            type: array
            items:
              type: string
              x-satay:
                parse-as: date
      responses:
        "200":
          description: OK
  /codec-only/{id}:
    get:
      operationId: codecOnly
      parameters:
        - name: id
          in: path
          required: true
          schema:
            type: string
            x-satay:
              parse-as: i32
      responses:
        "200":
          description: OK
"#;

    let files = generate_from_yaml(spec);
    let runtime = find_file(&files, "runtime.ts");
    assert!(
        runtime.contains("export class EncodeError"),
        "expected EncodeError in runtime for codec-only params:\n{runtime}"
    );
    assert!(
        runtime.contains("export function encodeParamValue"),
        "runtime:\n{runtime}"
    );

    let op = find_file(&files, "operations/searchItems.ts");
    assert!(op.contains("import { z } from \"zod\";"), "op:\n{op}");
    assert!(
        op.contains("encodeParamValue(__stringToInt, input.itemId)"),
        "op:\n{op}"
    );
    assert!(
        op.contains(
            "encodeParamValue(__rangeCodec(z.number().int().min(-10).max(100), true), input.window)"
        ),
        "op:\n{op}"
    );
    assert!(
        op.contains("encodeParamValue(__isoDateToDate, item)"),
        "op:\n{op}"
    );
    assert!(
        op.contains("input.xTags.map(String).join(\",\")"),
        "expected comma-joined plain header array:\n{op}"
    );
    assert!(
        op.contains("setHeader(headers, \"X-Dates\", __parts.join(\",\"))"),
        "expected comma-joined encoded header array:\n{op}"
    );

    let codec_only = find_file(&files, "operations/codecOnly.ts");
    assert!(
        codec_only.contains("encodeParamValue"),
        "codec_only:\n{codec_only}"
    );

    // Rejects object query parameter (constructed via IR)
    let mut builder = satay_ir::ApiBuilder::new();
    builder.set_http(satay_ir::HttpApi {
        paths: vec![satay_ir::PathItem {
            path: "/bad".to_owned(),
            parameters: vec![],
            operations: vec![satay_ir::Operation {
                responses_diagnostic: None,
                source_id: Some("badParam".to_owned()),
                method: HttpMethod::Get,
                description: None,
                tags: vec![],
                parameters: vec![satay_ir::Parameter {
                    wire_name: "filter".to_owned(),
                    location: ParameterLocation::Query,
                    required: false,
                    description: None,
                    schema: satay_ir::SchemaUse::new(TypeExpr::Object(satay_ir::ObjectSchema {
                        properties: vec![satay_ir::Property {
                            wire_name: "a".to_owned(),
                            required: false,
                            value: satay_ir::SchemaUse::new(TypeExpr::String(
                                satay_ir::StringSchema::default(),
                            )),
                            policy: satay_ir::PropertyPolicy::default(),
                        }],
                        additional_properties: AdditionalProperties::Unspecified,
                    })),
                    style: None,
                    explode: None,
                    allow_reserved: None,
                    allow_empty_value: None,
                    source: None,
                }],
                request_body: None,
                responses: vec![satay_ir::Response {
                    status: ResponseStatus::Exact(200),
                    description: None,
                    content: vec![],
                    source: None,
                }],
                servers: None,
                security: None,
                interpretation: satay_ir::OperationInterpretation::default(),
                source: None,
            }],
            servers: None,
            source: None,
        }],
        ..satay_ir::HttpApi::default()
    });
    let bad_param_api = builder.finish().expect("finish IR");
    assert!(
        generate(&bad_param_api, GenerateOptions::default()).is_err(),
        "expected object query parameter to be rejected"
    );

    // Rejects optional path parameter (constructed via IR)
    let mut builder = satay_ir::ApiBuilder::new();
    builder.set_http(satay_ir::HttpApi {
        paths: vec![satay_ir::PathItem {
            path: "/items/{id}".to_owned(),
            parameters: vec![],
            operations: vec![satay_ir::Operation {
                responses_diagnostic: None,
                source_id: Some("optPath".to_owned()),
                method: HttpMethod::Get,
                description: None,
                tags: vec![],
                parameters: vec![satay_ir::Parameter {
                    wire_name: "id".to_owned(),
                    location: ParameterLocation::Path,
                    required: false,
                    description: None,
                    schema: satay_ir::SchemaUse::new(TypeExpr::String(
                        satay_ir::StringSchema::default(),
                    )),
                    style: None,
                    explode: None,
                    allow_reserved: None,
                    allow_empty_value: None,
                    source: None,
                }],
                request_body: None,
                responses: vec![satay_ir::Response {
                    status: ResponseStatus::Exact(200),
                    description: None,
                    content: vec![],
                    source: None,
                }],
                servers: None,
                security: None,
                interpretation: satay_ir::OperationInterpretation::default(),
                source: None,
            }],
            servers: None,
            source: None,
        }],
        ..satay_ir::HttpApi::default()
    });
    let opt_path_api = builder.finish().expect("finish IR");
    assert!(
        generate(&opt_path_api, GenerateOptions::default()).is_err(),
        "expected optional path parameter to be rejected"
    );
}

#[test]
fn uri_format_strings_validate_as_urls() {
    let spec = r##"
openapi: 3.1.0
info:
  title: URLs
  version: 1.0.0
components:
  schemas:
    Link:
      type: string
      format: uri
    Image:
      type: object
      required: [link, sizes]
      properties:
        link:
          type: string
          format: uri
        nullable_link:
          type: [string, "null"]
          format: uri
        short_link:
          type: string
          format: uri
          minLength: 10
          maxLength: 64
          pattern: "^https:"
        sentinel_link:
          type: string
          format: uri
          x-satay:
            none-if: ["", "-"]
        nullable_sentinel:
          type: [string, "null"]
          format: uri
          x-satay:
            none-if: [""]
        relative:
          type: string
          format: uri-reference
        sizes:
          type: array
          items:
            type: string
            format: uri
    Envelope:
      type: object
      required: [value]
      properties:
        value:
          type: array
          items:
            $ref: "#/components/schemas/Image"
paths:
  /links/{target}:
    get:
      operationId: listLinks
      x-satay:
        output:
          unwrap-field: value
          map-field: link
      parameters:
        - name: target
          in: path
          required: true
          schema:
            type: string
            format: uri
        - name: callback
          in: query
          schema:
            type: string
            format: uri
            default: https://default.test/cb
        - name: mirrors
          in: query
          schema:
            type: array
            items:
              type: string
              format: uri
        - name: source
          in: query
          schema:
            anyOf:
              - type: integer
              - type: string
                format: uri
        - name: X-Origin
          in: header
          required: true
          schema:
            type: string
            format: uri
      responses:
        "200":
          description: OK
          content:
            application/json:
              schema:
                $ref: "#/components/schemas/Envelope"
  /resolve:
    post:
      operationId: resolveLink
      requestBody:
        required: true
        content:
          application/json:
            schema:
              type: array
              items:
                type: string
                format: uri
      responses:
        "200":
          description: OK
          content:
            application/json:
              schema:
                type: string
                format: uri
"##;
    let files = generate_from_yaml(spec);
    let models = find_file(&files, "models.ts");
    for expected in [
        "export const LinkSchema = /*#__PURE__*/ z.url();",
        "link: z.url(),",
        "nullable_link: z.url().nullable().optional(),",
        "z.url().min(10).max(64).regex(",
        "sentinel_link: __noneIf([\"\", \"-\"], z.url()).optional(),",
        "nullable_sentinel: __noneIf([\"\"], z.url()).optional(),",
        "relative: z.string().optional(),",
        "sizes: z.array(z.url())",
        "link: string;",
    ] {
        assert!(
            models.contains(expected),
            "missing `{expected}` in:\n{models}"
        );
    }
    assert!(
        !models.contains("LinkWire"),
        "URLs keep their wire type:\n{models}"
    );

    let op = find_file(&files, "operations/listLinks.ts");
    for expected in [
        "encodeParamValue(z.url(), input.target)",
        "encodeParamValue(z.url(), input.callback)",
        "appendQueryPair(queryPairs, \"callback\", \"https://default.test/cb\")",
        "encodeParamValue(z.url(), item)",
        "encodeParamValue(z.union([z.number().int(), z.url()]), input.source)",
        "encodeParamValue(z.url(), input.xOrigin)",
        "decodeProjectedJsonBody(response, z.array(z.url()), \"value\", true, \"link\", true)",
    ] {
        assert!(op.contains(expected), "missing `{expected}` in:\n{op}");
    }

    let inline = find_file(&files, "operations/resolveLink.ts");
    for expected in [
        "encodeJsonBody(z.array(z.url()), input.body)",
        "decodeJsonBody(response, z.url())",
    ] {
        assert!(
            inline.contains(expected),
            "missing `{expected}` in:\n{inline}"
        );
    }
}

#[test]
fn supports_allof_discriminated_unions_safe_encode_and_escapes_wire_property() {
    // 1. Hand-built IR for allOf branches with plain `type: string` embedded discriminator + explicit mapping
    let mut builder = satay_ir::ApiBuilder::new();
    let base_id = builder.add_definition(satay_ir::Definition {
        source_name: "BaseEvent".to_owned(),
        schema: satay_ir::SchemaUse::new(TypeExpr::Object(satay_ir::ObjectSchema {
            properties: vec![satay_ir::Property {
                wire_name: "kind".to_owned(),
                required: true,
                value: satay_ir::SchemaUse::new(
                    TypeExpr::String(satay_ir::StringSchema::default()),
                ),
                policy: satay_ir::PropertyPolicy::default(),
            }],
            additional_properties: AdditionalProperties::Unspecified,
        })),
    });
    let click_id = builder.add_definition(satay_ir::Definition {
        source_name: "ClickEvent".to_owned(),
        schema: satay_ir::SchemaUse::new(TypeExpr::Composition(satay_ir::CompositionSchema {
            kind: CompositionKind::AllOf,
            branches: vec![
                satay_ir::SchemaUse::new(TypeExpr::Ref(base_id)),
                satay_ir::SchemaUse::new(TypeExpr::Object(satay_ir::ObjectSchema {
                    properties: vec![satay_ir::Property {
                        wire_name: "x".to_owned(),
                        required: true,
                        value: satay_ir::SchemaUse::new(TypeExpr::Number(
                            satay_ir::NumberSchema::default(),
                        )),
                        policy: satay_ir::PropertyPolicy::default(),
                    }],
                    additional_properties: AdditionalProperties::Unspecified,
                })),
            ],
            discriminator: None,
        })),
    });
    let scroll_id = builder.add_definition(satay_ir::Definition {
        source_name: "ScrollEvent".to_owned(),
        schema: satay_ir::SchemaUse::new(TypeExpr::Composition(satay_ir::CompositionSchema {
            kind: CompositionKind::AllOf,
            branches: vec![
                satay_ir::SchemaUse::new(TypeExpr::Ref(base_id)),
                satay_ir::SchemaUse::new(TypeExpr::Object(satay_ir::ObjectSchema {
                    properties: vec![satay_ir::Property {
                        wire_name: "delta".to_owned(),
                        required: true,
                        value: satay_ir::SchemaUse::new(TypeExpr::Number(
                            satay_ir::NumberSchema::default(),
                        )),
                        policy: satay_ir::PropertyPolicy::default(),
                    }],
                    additional_properties: AdditionalProperties::Unspecified,
                })),
            ],
            discriminator: None,
        })),
    });
    builder.add_definition(satay_ir::Definition {
        source_name: "EmbeddedAllOfUnion".to_owned(),
        schema: satay_ir::SchemaUse::new(TypeExpr::Composition(satay_ir::CompositionSchema {
            kind: CompositionKind::OneOf,
            branches: vec![
                satay_ir::SchemaUse::new(TypeExpr::Ref(click_id)),
                satay_ir::SchemaUse::new(TypeExpr::Ref(scroll_id)),
            ],
            discriminator: Some(satay_ir::Discriminator {
                property_name: "kind".to_owned(),
                mappings: vec![
                    satay_ir::DiscriminatorMapping {
                        wire_value: "click".to_owned(),
                        target: click_id,
                        source: None,
                    },
                    satay_ir::DiscriminatorMapping {
                        wire_value: "scroll".to_owned(),
                        target: scroll_id,
                        source: None,
                    },
                ],
            }),
        })),
    });
    let allof_api = builder.finish().expect("finish IR");
    let allof_files = generate(&allof_api, GenerateOptions::default()).expect("generate TS");
    let allof_models = find_file(&allof_files, "models.ts");
    assert!(
        allof_models.contains("export type EmbeddedAllOfUnion = ClickEvent | ScrollEvent;"),
        "models:\n{allof_models}"
    );
    // The embedded tag is a plain `string`, so `switch` cannot narrow `value`
    // to one branch and encoding goes through the untyped helper.
    assert!(
        allof_models.contains("__encodeBranch(ClickEventSchema, value)"),
        "models:\n{allof_models}"
    );
    assert!(
        allof_models.contains("return __withTag(encoded.data, \"kind\", \"click\");"),
        "models:\n{allof_models}"
    );
    assert!(
        !allof_models.contains(" as never"),
        "models:\n{allof_models}"
    );

    // 2. Non-embedded union with malicious wire_property containing backtick and `${...}`
    let spec = r##"
openapi: 3.1.0
info:
  title: Discriminators
  version: 1.0.0
components:
  schemas:
    PlainA:
      type: object
      required: [a]
      properties:
        a:
          type: string
    PlainB:
      type: object
      required: [b]
      properties:
        b:
          type: number
    TrickyTagUnion:
      oneOf:
        - $ref: "#/components/schemas/PlainA"
        - $ref: "#/components/schemas/PlainB"
      discriminator:
        propertyName: "tag`with${inject}"
        mapping:
          a: "#/components/schemas/PlainA"
          b: "#/components/schemas/PlainB"
paths: {}
"##;

    let files = generate_from_yaml(spec);
    let models = find_file(&files, "models.ts");
    // Non-embedded branches carry a literal domain tag, so each case narrows
    // `value` and encodes through the typed branch schema.
    assert!(
        models.contains("const encoded = PlainASchema.safeEncode(value);"),
        "models:\n{models}"
    );
    assert!(!models.contains("__encodeBranch"), "models:\n{models}");
    assert!(!models.contains(" as never"), "models:\n{models}");
    assert!(models.contains("default:"), "models:\n{models}");
    assert!(
        models.contains("\"tag`with${inject}\""),
        "expected quoted wire property:\n{models}"
    );
    // Decoding adds the domain tag to the branch payload; encoding writes the
    // wire tag over the encoded branch payload.
    assert!(
        models.contains("return {\n\t\t\t\t\ttagWithInject: \"a\" as const,\n\t\t\t\t\t...parsed.data\n\t\t\t\t};"),
        "expected domain tag added before the decoded payload:\n{models}"
    );
    assert!(
        models.contains("return __withTag(encoded.data, \"tag`with${inject}\", \"a\");"),
        "expected wire tag written onto encoded payload:\n{models}"
    );

    // 3. Rejects conflicting embedded ts_property across branches
    let conflicting_ts_prop = r##"
openapi: 3.1.0
info:
  title: Conflicting
  version: 1.0.0
components:
  schemas:
    BranchA:
      type: object
      required: [event_type]
      properties:
        event_type:
          type: string
          const: a
          x-satay:
            identifier: kind
    BranchB:
      type: object
      required: [event_type]
      properties:
        event_type:
          type: string
          const: b
    BadUnion:
      oneOf:
        - $ref: "#/components/schemas/BranchA"
        - $ref: "#/components/schemas/BranchB"
      discriminator:
        propertyName: event_type
paths: {}
"##;
    let api = satay_codegen::normalize(conflicting_ts_prop).expect("normalize");
    assert!(
        generate(&api, GenerateOptions::default()).is_err(),
        "expected conflicting embedded discriminator ts_property to error"
    );

    // 4. Rejects non-embedded branch with colliding ts_property
    let colliding_non_embedded = r##"
openapi: 3.1.0
info:
  title: Colliding
  version: 1.0.0
components:
  schemas:
    Payload:
      type: object
      required: [eventType]
      properties:
        eventType:
          type: number
    BadUnion:
      oneOf:
        - $ref: "#/components/schemas/Payload"
      discriminator:
        propertyName: event_type
        mapping:
          click: "#/components/schemas/Payload"
paths: {}
"##;
    let api = satay_codegen::normalize(colliding_non_embedded).expect("normalize");
    assert!(
        generate(&api, GenerateOptions::default()).is_err(),
        "expected non-embedded branch colliding ts_property to error"
    );

    // 5. Rejects non-object discriminator branch (via IR)
    let mut builder = satay_ir::ApiBuilder::new();
    let str_id = builder.add_definition(satay_ir::Definition {
        source_name: "JustString".to_owned(),
        schema: satay_ir::SchemaUse::new(TypeExpr::String(satay_ir::StringSchema::default())),
    });
    builder.add_definition(satay_ir::Definition {
        source_name: "BadUnion".to_owned(),
        schema: satay_ir::SchemaUse::new(TypeExpr::Composition(satay_ir::CompositionSchema {
            kind: CompositionKind::OneOf,
            branches: vec![satay_ir::SchemaUse::new(TypeExpr::Ref(str_id))],
            discriminator: Some(satay_ir::Discriminator {
                property_name: "kind".to_owned(),
                mappings: vec![],
            }),
        })),
    });
    let non_obj_api = builder.finish().expect("finish IR");
    assert!(
        generate(&non_obj_api, GenerateOptions::default()).is_err(),
        "expected non-object discriminator branch to error"
    );

    // 6. Rejects empty discriminated union (via IR)
    let mut builder = satay_ir::ApiBuilder::new();
    builder.add_definition(satay_ir::Definition {
        source_name: "EmptyUnion".to_owned(),
        schema: satay_ir::SchemaUse::new(TypeExpr::Composition(satay_ir::CompositionSchema {
            kind: CompositionKind::OneOf,
            branches: vec![],
            discriminator: Some(satay_ir::Discriminator {
                property_name: "kind".to_owned(),
                mappings: vec![],
            }),
        })),
    });
    let empty_du_api = builder.finish().expect("finish IR");
    assert!(
        generate(&empty_du_api, GenerateOptions::default()).is_err(),
        "expected empty discriminated union to error"
    );
}

#[test]
fn runtime_codecs_and_fetch_adapter_edge_cases() {
    let spec = r##"
openapi: 3.1.0
info:
  title: Runtime Codecs
  version: 1.0.0
components:
  schemas:
    BaseCoords:
      type: object
      required: [lat]
      properties:
        lat:
          type: number
    FullCoords:
      allOf:
        - $ref: "#/components/schemas/BaseCoords"
        - type: object
          required: [lon]
          properties:
            lon:
              type: number
    Holder:
      type: object
      required: [temp_range, naive_ts, location, sentinel_num, lenient_num]
      properties:
        temp_range:
          type: string
          minimum: -50
          maximum: 50
          x-satay:
            parse-as: integer-range
            integer-type: i32
        naive_ts:
          type: string
          x-satay:
            parse-as: naive-datetime
        location:
          type: string
          x-satay:
            parse-as: coordinates
            target:
              $ref: "#/components/schemas/FullCoords"
            fields: [lat, lon]
            delimiter: ","
        sentinel_num:
          type: string
          x-satay:
            parse-as: i32
            none-if: ["", "-"]
        lenient_num:
          type: string
          x-satay:
            parse-as: i32
            treat-error-as-none: true
paths: {}
"##;

    let files = generate_from_yaml(spec);
    let models = find_file(&files, "models.ts");
    assert!(
        models.contains(
            "function __rangeCodec(boundSchema: z.ZodType<number, number>, integer: boolean)"
        ),
        "models:\n{models}"
    );
    assert!(
        models.contains("min <= max"),
        "expected min <= max check in __rangeCodec:\n{models}"
    );
    assert!(
        models.contains("__rangeCodec(z.number().int().min(-50).max(50), true)"),
        "expected range bounds passed to __rangeCodec:\n{models}"
    );
    assert!(
        models.contains("value.endsWith(\"Z\") ? value : `${value}Z`"),
        "models:\n{models}"
    );
    assert!(
        models.contains("function __coordinatesCodec<T extends object>"),
        "models:\n{models}"
    );
    assert!(
        models.contains("rawA.length === 0 || rawB.length === 0"),
        "models:\n{models}"
    );
    assert!(
        models.contains(
            "__coordinatesCodec(FullCoordsSchema, \"lat\", \"lon\", (v) => [v.lat, v.lon], \",\")"
        ),
        "expected typed domain accessor for coordinate encoding:\n{models}"
    );
    assert!(
        models.contains("__noneIf([\"\", \"-\"], __stringToInt)"),
        "models:\n{models}"
    );

    let fetch_ts = find_file(&files, "fetch.ts");
    assert!(
        fetch_ts.contains("options.fetch ? options.fetch(url, init) : globalThis.fetch(url, init)"),
        "fetch.ts:\n{fetch_ts}"
    );
    assert!(
        !fetch_ts.contains("options.fetch ?? globalThis.fetch"),
        "fetch.ts must not assign detached globalThis.fetch:\n{fetch_ts}"
    );
}

#[test]
fn recursive_coordinates_uses_z_lazy_and_exact_optional_recursive_interface() {
    let mut builder = satay_ir::ApiBuilder::new();
    let loc_id = builder.reserve_definition();
    let coords = satay_ir::CoordinatesInterpretation::new(
        loc_id,
        ["lat".to_owned(), "lon".to_owned()],
        ",".to_owned(),
    )
    .expect("valid coordinates interpretation");
    builder
        .define(
            loc_id,
            satay_ir::Definition {
                source_name: "Location".to_owned(),
                schema: satay_ir::SchemaUse::new(TypeExpr::Object(satay_ir::ObjectSchema {
                    properties: vec![
                        satay_ir::Property {
                            wire_name: "lat".to_owned(),
                            required: true,
                            value: satay_ir::SchemaUse::new(TypeExpr::Number(
                                satay_ir::NumberSchema::default(),
                            )),
                            policy: satay_ir::PropertyPolicy::default(),
                        },
                        satay_ir::Property {
                            wire_name: "lon".to_owned(),
                            required: true,
                            value: satay_ir::SchemaUse::new(TypeExpr::Number(
                                satay_ir::NumberSchema::default(),
                            )),
                            policy: satay_ir::PropertyPolicy::default(),
                        },
                        satay_ir::Property {
                            wire_name: "parent_coord".to_owned(),
                            required: false,
                            value: satay_ir::SchemaUse::new(TypeExpr::String(
                                satay_ir::StringSchema {
                                    interpretation: StringInterpretation::Coordinates(coords),
                                    ..satay_ir::StringSchema::default()
                                },
                            )),
                            policy: satay_ir::PropertyPolicy::default(),
                        },
                    ],
                    additional_properties: AdditionalProperties::Unspecified,
                })),
            },
        )
        .expect("define Location");

    let api = builder.finish().expect("finish IR");
    let files = generate(&api, GenerateOptions::default()).expect("generate TS");
    let models = find_file(&files, "models.ts");
    assert!(
        models.contains("__coordinatesCodec(z.lazy(() => LocationSchema)"),
        "expected z.lazy in recursive __coordinatesCodec:\n{models}"
    );
    assert!(
        models.contains("parentCoord?: Location | undefined;"),
        "expected `?: T | undefined` on recursive interface optional property:\n{models}"
    );
}

#[test]
fn avoids_identifier_and_filename_collisions() {
    let spec = r##"
openapi: 3.1.0
info:
  title: Collisions
  version: 1.0.0
servers:
  - url: https://example.test
components:
  securitySchemes:
    authHeaders:
      type: apiKey
      in: header
      name: X-Auth-Headers
    authQuery:
      type: apiKey
      in: query
      name: auth_query
    withBaseUrl:
      type: apiKey
      in: header
      name: X-Base-Url
    date:
      type: apiKey
      in: header
      name: X-Date
    date_model:
      type: apiKey
      in: header
      name: X-Date-Model
  schemas:
    ApiOptions:
      type: object
      required: [x]
      properties:
        x:
          type: string
    HttpMethod:
      type: string
      enum: [GET, POST]
    PetsApi:
      type: object
      required: [id]
      properties:
        id:
          type: integer
paths:
  /ctor:
    get:
      operationId: constructor
      tags: [constructor]
      responses:
        "200":
          description: OK
  /pets-ctor:
    get:
      operationId: petsConstructor
      tags: [Pets]
      parameters:
        - name: limit
          in: query
          required: false
          schema:
            type: integer
      responses:
        "200":
          description: OK
  /json-body:
    post:
      operationId: jsonBody
      tags: [Pets]
      requestBody:
        required: true
        content:
          application/json:
            schema:
              $ref: "#/components/schemas/PetsApi"
      responses:
        "200":
          description: OK
  /a-upper:
    get:
      operationId: getA
      responses:
        "200":
          description: OK
  /a-lower:
    get:
      operationId: geta
      responses:
        "200":
          description: OK
"##;

    let files = generate_from_yaml(spec);

    // Reserved type names avoided
    let models = find_file(&files, "models.ts");
    assert!(
        models.contains("export const ApiOptionsModelSchema"),
        "models:\n{models}"
    );
    assert!(
        models.contains("export const HttpMethodModelSchema"),
        "models:\n{models}"
    );

    // Group class PetsApi2 avoids colliding with component PetsApi
    let index = find_file(&files, "index.ts");
    assert!(
        index.contains("export { PetsApi2 } from \"./groups/pets\";"),
        "index:\n{index}"
    );

    // Api class avoids constructor getter, authHeaders/authQuery/withBaseUrl fields, duplicate setters
    let api_ts = find_file(&files, "api.ts");
    assert!(!api_ts.contains("get constructor()"), "api.ts:\n{api_ts}");
    assert!(api_ts.contains("get constructor_()"), "api.ts:\n{api_ts}");
    assert!(api_ts.contains("withDateModel("), "api.ts:\n{api_ts}");
    assert!(api_ts.contains("withDateModel2("), "api.ts:\n{api_ts}");
    assert!(api_ts.contains("#authHeaders2"), "api.ts:\n{api_ts}");
    assert!(api_ts.contains("#authQuery2"), "api.ts:\n{api_ts}");

    // Group method after prefix stripping never becomes `constructor`
    let pets_group = find_file(&files, "groups/pets.ts");
    assert!(
        pets_group.contains("constructor_("),
        "groups/pets.ts:\n{pets_group}"
    );
    assert!(
        !pets_group.contains("\n\tconstructor(input"),
        "group method must not be named constructor:\n{pets_group}"
    );

    // Operation with optional-only input gets default `= {}` in Action constructor
    let pets_ctor = find_file(&files, "operations/petsConstructor.ts");
    assert!(
        pets_ctor.contains("constructor(baseUrl: string, input: PetsConstructorInput = {}"),
        "expected default `= {{}}` on Action constructor:\n{pets_ctor}"
    );

    // Operation `jsonBody` aliases colliding `encodeJsonBody` runtime import
    let json_body_op = find_file(&files, "operations/jsonBody.ts");
    assert!(
        json_body_op.contains("encodeJsonBody as __rt_encodeJsonBody"),
        "expected aliased runtime import:\n{json_body_op}"
    );
    assert!(
        json_body_op.contains("export function encodeJsonBody("),
        "op:\n{json_body_op}"
    );
    assert!(
        json_body_op.contains("__rt_encodeJsonBody(PetsApiSchema, input.body)"),
        "op:\n{json_body_op}"
    );

    // Case-insensitive filename deduplication
    assert!(files.iter().any(|f| f.path == "operations/getA.ts"));
    assert!(files.iter().any(|f| f.path == "operations/geta2.ts"));
    assert!(!files.iter().any(|f| f.path == "operations/geta.ts"));
}

#[test]
fn lowering_hygiene_and_split_edge_cases() {
    let spec = r##"
openapi: 3.1.0
info:
  title: Hygiene
  version: 1.0.0
components:
  schemas:
    DupEnum:
      type: string
      enum: [b, a, b, c, a]
    BaseAlias:
      type: string
    BareRefAlias:
      allOf:
        - $ref: "#/components/schemas/BaseAlias"
    DateAlias:
      type: string
      x-satay:
        parse-as: date
    MappedBoolAlias:
      type: string
      x-satay:
        parse-as: bool
        true-values: ["Y"]
        false-values: ["N"]
    UnixOrEnum:
      anyOf:
        - type: string
          enum: [now]
        - type: string
          format: unixtime
    ProtoObj:
      type: object
      required: [__proto__, normal]
      properties:
        __proto__:
          type: string
        normal:
          type: string
paths:
  /upper-media:
    post:
      operationId: upperMedia
      requestBody:
        required: true
        content:
          APPLICATION/VND.TEST+JSON:
            schema:
              $ref: "#/components/schemas/BaseAlias"
      responses:
        "200":
          description: OK
          content:
            APPLICATION/JSON; charset=utf-8:
              schema:
                $ref: "#/components/schemas/BaseAlias"
"##;

    let files = generate_from_yaml(spec);
    let models = find_file(&files, "models.ts");
    // Enum deduplicated preserving declaration order
    assert!(
        models.contains("z.enum([\n\t\"b\",\n\t\"a\",\n\t\"c\"\n])")
            || models.contains("z.enum([\"b\", \"a\", \"c\"])"),
        "expected deduped enum in declaration order:\n{models}"
    );
    // Consistent /*#__PURE__*/ placement on Alias
    assert!(
        models.contains("export const BareRefAliasSchema = BaseAliasSchema;"),
        "bare ref alias must not have /*#__PURE__*/:\n{models}"
    );
    assert!(
        models.contains("export const DateAliasSchema = __isoDateToDate;"),
        "bare helper alias must not have /*#__PURE__*/:\n{models}"
    );
    assert!(
        models.contains("export const MappedBoolAliasSchema = /*#__PURE__*/ __mappedBool("),
        "call helper alias should have /*#__PURE__*/:\n{models}"
    );
    // format: unixtime in anyOf is NOT misclassified as open string enum
    assert!(
        models.contains("__unixTimeStringToDate"),
        "expected unixtime union branch, not open string enum:\n{models}"
    );
    // __proto__ wire key uses computed property in object literal
    assert!(
        models.contains("[\"__proto__\"]:"),
        "expected computed [\"__proto__\"] key:\n{models}"
    );

    // Split with `./models` normalizes to `../models` in operations
    let api = satay_codegen::normalize(spec).expect("normalize");
    let split =
        generate_split(&api, &SplitOptions::new("./models").unwrap()).expect("generate split");
    let op = find_file(&split.client, "operations/upperMedia.ts");
    assert!(
        op.contains("from \"../models\""),
        "expected normalized ../models import, got:\n{op}"
    );
    assert!(
        !op.contains(".././models"),
        "must not contain unnormalized .././models:\n{op}"
    );

    // Split with empty components emits `export {};` without unused zod import
    let empty_spec = r#"
openapi: 3.1.0
info:
  title: Empty
  version: 1.0.0
paths:
  /ping:
    get:
      operationId: ping
      responses:
        "204":
          description: No Content
"#;
    let empty_api = satay_codegen::normalize(empty_spec).expect("normalize");
    let empty_split = generate_split(&empty_api, &SplitOptions::new("../models").unwrap())
        .expect("generate empty split");
    let empty_models = find_file(&empty_split.models, "index.ts");
    assert!(
        empty_models.contains("export {};"),
        "models:\n{empty_models}"
    );
    assert!(!empty_models.contains("zod"), "models:\n{empty_models}");

    // Rejects duplicate response statuses (constructed directly via IR)
    let mut builder = satay_ir::ApiBuilder::new();
    builder.set_http(satay_ir::HttpApi {
        paths: vec![satay_ir::PathItem {
            path: "/dup".to_owned(),
            parameters: vec![],
            operations: vec![satay_ir::Operation {
                responses_diagnostic: None,
                source_id: Some("dup".to_owned()),
                method: HttpMethod::Get,
                description: None,
                tags: vec![],
                parameters: vec![],
                request_body: None,
                responses: vec![
                    satay_ir::Response {
                        status: ResponseStatus::Exact(200),
                        description: None,
                        content: vec![],
                        source: None,
                    },
                    satay_ir::Response {
                        status: ResponseStatus::Exact(200),
                        description: None,
                        content: vec![],
                        source: None,
                    },
                ],
                servers: None,
                security: None,
                interpretation: satay_ir::OperationInterpretation::default(),
                source: None,
            }],
            servers: None,
            source: None,
        }],
        ..satay_ir::HttpApi::default()
    });
    let dup_api = builder.finish().expect("finish IR");
    assert!(
        generate(&dup_api, GenerateOptions::default()).is_err(),
        "expected duplicate response status to be rejected"
    );

    // Rejects out-of-range status range (e.g. 9xx)
    let mut builder = satay_ir::ApiBuilder::new();
    builder.set_http(satay_ir::HttpApi {
        paths: vec![satay_ir::PathItem {
            path: "/bad-range".to_owned(),
            parameters: vec![],
            operations: vec![satay_ir::Operation {
                responses_diagnostic: None,
                source_id: Some("badRange".to_owned()),
                method: HttpMethod::Get,
                description: None,
                tags: vec![],
                parameters: vec![],
                request_body: None,
                responses: vec![satay_ir::Response {
                    status: ResponseStatus::Range(9),
                    description: None,
                    content: vec![],
                    source: None,
                }],
                servers: None,
                security: None,
                interpretation: satay_ir::OperationInterpretation::default(),
                source: None,
            }],
            servers: None,
            source: None,
        }],
        ..satay_ir::HttpApi::default()
    });
    let bad_range_api = builder.finish().expect("finish IR");
    assert!(
        generate(&bad_range_api, GenerateOptions::default()).is_err(),
        "expected out-of-range status 9xx to be rejected"
    );
}

#[test]
fn bearer_oauth2_and_openid_connect_send_authorization_bearer() {
    let spec = r#"
openapi: 3.1.0
info: { title: repro, version: 1.0.0 }
servers:
  - url: https://api.northflank.com
security:
  - bearer: []
paths:
  /v1/teams:
    get:
      operationId: listTeams
      responses:
        "204": { description: ok }
components:
  securitySchemes:
    bearer:
      type: http
      scheme: Bearer
      bearerFormat: JWT
      description: Northflank API token.
    oauth:
      type: oauth2
      flows:
        clientCredentials:
          tokenUrl: https://auth.example.test/token
          scopes: {}
    oidc:
      type: openIdConnect
      openIdConnectUrl: https://auth.example.test/.well-known/openid-configuration
"#;

    let files = generate_from_yaml(spec);
    let api_ts = find_file(&files, "api.ts");
    for name in ["bearer", "oauth", "oidc"] {
        assert!(
            api_ts.contains(&format!("{name}?: string | undefined;")),
            "missing `{name}` option:\n{api_ts}"
        );
        assert!(
            api_ts.contains(&format!(
                "setHeader(headers, \"Authorization\", `Bearer ${{this.#{name}}}`);"
            )),
            "`{name}` must send an Authorization bearer header:\n{api_ts}"
        );
    }
    for expected in [
        "import { setHeader } from \"./runtime\";",
        "withBearer(value: string | undefined): Api",
        "Northflank API token.",
        "pass the raw token without the `Bearer ` prefix. Token format: JWT.",
        "The client does not run OAuth 2.0 flows",
        "The client does not run OpenID Connect discovery or login",
    ] {
        assert!(api_ts.contains(expected), "missing {expected:?}:\n{api_ts}");
    }
}

#[test]
fn cookie_api_keys_join_into_one_cookie_header() {
    let spec = r#"
openapi: 3.1.0
info: { title: cookies, version: 1.0.0 }
servers:
  - url: https://api.example.test
security:
  - session: []
    prefs: []
paths:
  /me:
    get:
      operationId: getMe
      responses:
        "204": { description: ok }
components:
  securitySchemes:
    session: { type: apiKey, in: cookie, name: SESSION_ID }
    key: { type: apiKey, in: header, name: X-Key }
    prefs: { type: apiKey, in: cookie, name: prefs }
"#;

    let files = generate_from_yaml(spec);
    let api_ts = find_file(&files, "api.ts");
    for expected in [
        "session?: string | undefined;",
        "prefs?: string | undefined;",
        "withSession(value: string | undefined): Api",
        "cookies.push(\"SESSION_ID=\" + this.#session);",
        "cookies.push(\"prefs=\" + this.#prefs);",
        "setHeader(headers, \"X-Key\", this.#key);",
        "setHeader(headers, \"Cookie\", cookies.join(\"; \"));",
        "Sent verbatim as the `SESSION_ID` cookie in the `Cookie` header.",
        "Browsers drop script-set `Cookie` headers",
    ] {
        assert!(api_ts.contains(expected), "missing {expected:?}:\n{api_ts}");
    }
    // Cookies are combined after all other credential headers are written.
    let joined = api_ts.find("cookies.join").expect("cookie join");
    assert!(
        api_ts.find("cookies.push(\"prefs=\"").expect("prefs push") < joined,
        "api.ts:\n{api_ts}"
    );
}

#[test]
fn rejects_operations_whose_security_cannot_be_sent() {
    fn spec(root_security: &str, operation_extra: &str) -> String {
        format!(
            r#"
openapi: 3.1.0
info: {{ title: auth, version: 1.0.0 }}
servers:
  - url: https://api.example.test
security: {root_security}
paths:
  /v1/teams:
    get:
      operationId: listTeams
{operation_extra}
      responses:
        "204": {{ description: ok }}
components:
  securitySchemes:
    key: {{ type: apiKey, in: header, name: X-Key }}
    authKey: {{ type: apiKey, in: header, name: authorization }}
    cookieHeader: {{ type: apiKey, in: header, name: Cookie }}
    basic: {{ type: http, scheme: basic }}
    bearer: {{ type: http, scheme: bearer }}
    oauth: {{ type: oauth2, flows: {{ clientCredentials: {{ tokenUrl: https://auth.example.test/token, scopes: {{}} }} }} }}
    session: {{ type: apiKey, in: cookie, name: session }}
    session2: {{ type: apiKey, in: cookie, name: session }}
    prefs: {{ type: apiKey, in: cookie, name: prefs }}
    cert: {{ type: mutualTLS }}
"#
        )
    }
    fn generate_err(yaml: &str) -> String {
        let api = satay_codegen::normalize(yaml).expect("normalize spec");
        generate(&api, GenerateOptions::default())
            .expect_err("expected unsendable security to be rejected")
            .to_string()
    }
    const SUPPORTED: &str =
        "supported: apiKey (header, query, cookie), http (scheme: bearer), oauth2, openIdConnect";
    const INHERITED: &str =
        "security (inherited by paths./v1/teams.get) has invalid operation definition";

    for (security, reason) in [
        (
            "[{basic: []}]",
            format!("security scheme `basic` (type: http, scheme: basic) is not supported; {SUPPORTED}"),
        ),
        (
            "[{cert: []}]",
            format!("security scheme `cert` (type: mutualTLS) is not supported; {SUPPORTED}"),
        ),
        (
            "[{missing: []}]",
            format!("security scheme `missing` (not declared in components.securitySchemes) is not supported; {SUPPORTED}"),
        ),
        // AND with a supported scheme is still unsatisfiable.
        (
            "[{key: [], basic: []}]",
            format!("security scheme `basic` (type: http, scheme: basic) is not supported; {SUPPORTED}"),
        ),
        // Every OR alternative unsatisfiable: the first one is reported.
        (
            "[{cert: []}, {basic: []}]",
            format!("security scheme `cert` (type: mutualTLS) is not supported; {SUPPORTED}"),
        ),
        // Required together but writing the same header (case-insensitive) or cookie.
        (
            "[{authKey: [], bearer: []}]",
            "security schemes `authKey` and `bearer` are required together but both set the `authorization` header".to_owned(),
        ),
        (
            "[{bearer: [], oauth: []}]",
            "security schemes `bearer` and `oauth` are required together but both set the `Authorization` header".to_owned(),
        ),
        (
            "[{session: [], session2: []}]",
            "security schemes `session` and `session2` are required together but both set the `session` cookie".to_owned(),
        ),
        (
            "[{cookieHeader: [], session: []}]",
            "security schemes `cookieHeader` and `session` are required together but both set the `Cookie` header".to_owned(),
        ),
    ] {
        assert_eq!(
            generate_err(&spec(security, "")),
            format!("{INHERITED}: {reason}"),
            "security: {security}"
        );
    }

    // Operation-level security overrides the root list and is reported at the operation.
    assert_eq!(
        generate_err(&spec("[]", "      security: [{basic: []}]")),
        format!(
            "paths./v1/teams.get.security has invalid operation definition: security scheme `basic` (type: http, scheme: basic) is not supported; {SUPPORTED}"
        )
    );

    for (security, operation_extra) in [
        // Unreferenced unsupported schemes are ignored.
        ("[]", ""),
        ("[{key: []}]", ""),
        ("[{session: []}]", ""),
        ("[{oauth: []}]", ""),
        // Different headers and distinct cookies combine.
        ("[{key: [], bearer: []}]", ""),
        ("[{session: [], prefs: []}]", ""),
        // A satisfiable OR alternative satisfies the requirement.
        ("[{basic: []}, {key: []}]", ""),
        ("[{basic: []}, {oauth: []}]", ""),
        ("[{bearer: [], oauth: []}, {key: []}]", ""),
        // An anonymous alternative makes authentication optional.
        ("[{}]", ""),
        ("[{basic: []}, {}]", ""),
        // Operation-level overrides replace the root list.
        ("[{basic: []}]", "      security: []"),
        ("[{basic: []}]", "      security: [{key: []}]"),
        // Skipped operations are not generated.
        ("[{basic: []}]", "      x-satay: { skip: true }"),
    ] {
        let yaml = spec(security, operation_extra);
        let api = satay_codegen::normalize(&yaml).expect("normalize spec");
        if let Err(error) = generate(&api, GenerateOptions::default()) {
            panic!("security {security} / {operation_extra:?} must generate: {error}");
        }
    }
}

#[test]
fn import_extension_applies_to_every_relative_specifier() {
    let spec = r##"
openapi: 3.1.0
info: { title: ext, version: 1.0.0 }
servers:
  - url: https://api.example.test
security:
  - key: []
components:
  securitySchemes:
    key:
      type: apiKey
      in: header
      name: X-Key
  schemas:
    Pet:
      type: object
      required: [id]
      properties:
        id: { type: integer }
paths:
  /pets/{id}:
    get:
      operationId: getPet
      tags: [Pets]
      parameters:
        - { name: id, in: path, required: true, schema: { type: integer } }
      responses:
        "200":
          description: ok
          content:
            application/json:
              schema: { $ref: "#/components/schemas/Pet" }
"##;
    let api = satay_codegen::normalize(spec).expect("normalize");

    for import_extension in [ImportExtension::Ts, ImportExtension::Js] {
        let files = generate(&api, GenerateOptions { import_extension }).expect("generate");
        let mut split_options = SplitOptions::new("@acme/models").unwrap();
        split_options.import_extension = import_extension;
        let split = generate_split(&api, &split_options).expect("generate split");

        let ending = format!("{}\";", import_extension.suffix());
        for file in files.iter().chain(&split.client) {
            for line in file.content.lines().filter(|l| l.contains(" from \".")) {
                assert!(line.ends_with(&ending), "`{}`: {line}", file.path);
            }
        }
    }
}
