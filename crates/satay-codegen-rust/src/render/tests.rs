use super::*;
use crate::model::{
    ApiGroup, ApiKeyLocation, ApiKeySecurityScheme, Component, ComponentKind, CoordinateCodec,
    CoordinateDelimiter, GroupOperation, HttpMethod, Parameter, ParameterLocation, PathSegment,
    RequestBody, ResponseCase, ResponseStatus, StringCodec,
};
use quote::{ToTokens, quote};
use syn::{Fields, GenericArgument, Item, PathArguments, Type};

#[test]
fn render_file_exposes_struct_ast_without_source_comparison() {
    let api = Api::new(
        String::new(),
        vec![],
        vec![Component {
            rust_name: "Pet".to_owned(),
            description: None,
            kind: ComponentKind::Struct(vec![
                Field {
                    wire_name: "id".to_owned(),
                    identifier_words: None,
                    rust_name: "id".to_owned(),
                    description: None,
                    ty: TypeRef::String,
                    required: true,
                    treat_error_as_none: false,
                    none_if: vec![],
                },
                Field {
                    wire_name: "tag_count".to_owned(),
                    identifier_words: None,
                    rust_name: "tag_count".to_owned(),
                    description: None,
                    ty: TypeRef::Integer(IntegerType::I32),
                    required: false,
                    treat_error_as_none: false,
                    none_if: vec![],
                },
            ]),
        }],
        vec![],
        vec![],
        vec![],
    );

    let file =
        types::render_types_file(&api, ModelFeatures::SerdeAndJson, RuntimeCrate::Runtime).file;
    assert_eq!(file.items.len(), 1);
    let Item::Struct(item) = &file.items[0] else {
        panic!("expected struct item");
    };
    assert_eq!(item.ident, "Pet");
    let Fields::Named(fields) = &item.fields else {
        panic!("expected named fields");
    };
    assert_eq!(fields.named.len(), 2);

    let mut fields = fields.named.iter();
    let id = fields.next().expect("id field");
    assert_eq!(id.ident.as_ref().expect("field ident"), "id");
    assert!(type_path_is(&id.ty, "String"));

    let tag_count = fields.next().expect("tag_count field");
    assert_eq!(tag_count.ident.as_ref().expect("field ident"), "tag_count");
    let Some(inner) = option_inner(&tag_count.ty) else {
        panic!("optional field should render as Option<T>");
    };
    assert!(type_path_is(inner, "i32"));
}

#[test]
fn render_file_exposes_operation_items_without_source_comparison() {
    let api = Api::new(
        String::new(),
        vec![],
        vec![],
        vec![],
        vec![ApiGroup {
            wire_name: Some("pets".to_owned()),
            rust_name: "pets".to_owned(),
            description: None,
            operations: vec![GroupOperation {
                operation_index: 0,
                method_name: "create_pet".to_owned(),
            }],
        }],
        vec![Operation {
            fn_name: "create_pet".to_owned(),
            tags: vec!["pets".to_owned()],
            description: None,
            input_name: "CreatePetInput".to_owned(),
            response_name: "CreatePetResponse".to_owned(),
            method: HttpMethod::Post,
            path: "/pets".to_owned(),
            path_segments: vec![PathSegment::Literal("/pets".to_owned())],
            parameters: vec![],
            request_body: Some(RequestBody {
                field_name: "body".to_owned(),
                description: None,
                content_type: "application/json".to_owned(),
                ty: TypeRef::Named("Pet".to_owned()),
                required: true,
            }),
            responses: vec![ResponseCase {
                status: ResponseStatus::Exact(201),
                variant_name: "Created".to_owned(),
                description: None,
                body: Some(TypeRef::Named("Pet".to_owned())),
                projection: None,
            }],
        }],
    );

    let files = render_api(&api, GenerateOptions::default());
    assert!(files.iter().any(|f| f.relative_path == "mod.rs"));
    assert!(files.iter().any(|f| f.relative_path == "create_pet/mod.rs"));
    assert!(files.iter().any(|f| f.relative_path == "pets.rs"));
    assert!(
        files
            .iter()
            .any(|f| f.relative_path == "create_pet/parts.rs")
    );
    assert!(
        files
            .iter()
            .any(|f| f.relative_path == "create_pet/json.rs")
    );
}

#[test]
fn rust_field_type_wraps_optional_and_treat_error_as_none_fields() {
    assert_eq!(
        rust_field_type(&TypeRef::String, true, false)
            .to_token_stream()
            .to_string(),
        "String"
    );
    assert_eq!(
        rust_field_type(&TypeRef::String, false, false)
            .to_token_stream()
            .to_string(),
        "Option < String >"
    );
    assert_eq!(
        rust_field_type(&TypeRef::String, true, true)
            .to_token_stream()
            .to_string(),
        "Option < String >"
    );
    assert_eq!(
        rust_field_type(&TypeRef::Option(Box::new(TypeRef::String)), true, false)
            .to_token_stream()
            .to_string(),
        "Option < String >"
    );
}

#[test]
fn input_builder_arguments_convert_strings_only() {
    assert_eq!(
        input_builder_arg_type(&TypeRef::String).to_string(),
        "impl Into < String >"
    );
    assert_eq!(
        input_builder_arg_type(&TypeRef::Integer(IntegerType::I32)).to_string(),
        "i32"
    );
    assert_eq!(
        input_builder_value(quote!(value), &TypeRef::String).to_string(),
        "value . into ()"
    );
    assert_eq!(
        input_builder_value(quote!(value), &TypeRef::Integer(IntegerType::I32)).to_string(),
        "value"
    );
}

#[test]
fn request_conversion_mode_matches_body_requirement() {
    assert_eq!(
        request_from_parts_expr(&operation_with_body(None))
            .to_token_stream()
            .to_string(),
        "satay_runtime :: __private :: into_empty_request (parts)"
    );
    assert_eq!(
        request_from_parts_expr(&operation_with_body(Some(true)))
            .to_token_stream()
            .to_string(),
        "satay_runtime :: __private :: into_json_request (parts)"
    );
    assert_eq!(
        request_from_parts_expr(&operation_with_body(Some(false)))
            .to_token_stream()
            .to_string(),
        "satay_runtime :: __private :: into_optional_json_request (parts)"
    );
}

#[test]
fn render_split_without_models_reexports_crate_without_glob() {
    let api = Api::new(
        String::new(),
        vec![],
        vec![],
        vec![],
        vec![],
        vec![operation_with_body(None)],
    );
    let options = SplitOptions::from_base_name("pets").expect("valid package name");
    let output = render_split(&api, &options);

    assert_eq!(output.models.len(), 1);
    assert_eq!(output.models[0].relative_path, "lib.rs");
    let models_file = syn::parse_file(&output.models[0].contents).expect("valid models lib.rs");
    assert!(
        models_file
            .attrs
            .iter()
            .any(|attr| attr.path().is_ident("no_std")),
        "expected #![no_std] in split models root"
    );
    assert_eq!(models_file.items.len(), 1);
    let Item::Mod(runtime_mod) = &models_file.items[0] else {
        panic!("expected runtime module in empty split models crate");
    };
    assert_eq!(runtime_mod.ident, "runtime");

    let client_lib = output
        .client
        .iter()
        .find(|file| file.relative_path == "lib.rs")
        .expect("client lib.rs");
    let client_file = syn::parse_file(&client_lib.contents).expect("valid client lib.rs");
    let uses = client_file
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Use(use_item) => Some(use_item.to_token_stream().to_string()),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(
        uses.iter()
            .any(|item| item.contains("pets_models as types")),
        "expected crate re-export, got {uses:?}"
    );
    assert!(
        !uses.iter().any(|item| item.contains("types :: *")),
        "unexpected glob re-export for empty models crate: {uses:?}"
    );
}

#[test]
fn render_split_propagates_json_value_requirements() {
    let mut operation = operation_with_body(None);
    operation.responses.push(ResponseCase {
        status: ResponseStatus::Exact(200),
        variant_name: "Ok".to_owned(),
        description: None,
        body: Some(TypeRef::JsonValue),
        projection: None,
    });
    let op_only = Api::new(
        String::new(),
        vec![],
        vec![],
        vec![],
        vec![],
        vec![operation],
    );
    let options = SplitOptions::from_base_name("events").expect("valid package name");
    let op_output = render_split(&op_only, &options);

    assert!(!op_output.model_requirements.json_value);
    assert!(op_output.client_requirements.json_value);

    let model_only = Api::new(
        String::new(),
        vec![],
        vec![Component {
            rust_name: "Payload".to_owned(),
            description: None,
            kind: ComponentKind::Struct(vec![Field {
                wire_name: "extra".to_owned(),
                identifier_words: None,
                rust_name: "extra".to_owned(),
                description: None,
                ty: TypeRef::JsonValue,
                required: true,
                treat_error_as_none: false,
                none_if: vec![],
            }]),
        }],
        vec![],
        vec![],
        vec![operation_with_body(None)],
    );
    let model_output = render_split(&model_only, &options);
    assert!(model_output.model_requirements.json_value);
    assert!(model_output.client_requirements.json_value);
}

#[test]
fn render_split_tracks_lossy_coordinates_as_treat_error_as_none() {
    let point_kind = ComponentKind::Struct(vec![
        Field {
            wire_name: "lat".to_owned(),
            identifier_words: None,
            rust_name: "lat".to_owned(),
            description: None,
            ty: TypeRef::F64,
            required: true,
            treat_error_as_none: false,
            none_if: vec![],
        },
        Field {
            wire_name: "lng".to_owned(),
            identifier_words: None,
            rust_name: "lng".to_owned(),
            description: None,
            ty: TypeRef::F64,
            required: true,
            treat_error_as_none: false,
            none_if: vec![],
        },
    ]);
    let codec = CoordinateCodec::from_parts(
        "Point".to_owned(),
        [0, 1],
        CoordinateDelimiter::new(",".to_owned()).expect("nonempty delimiter"),
        &point_kind,
    );
    let api = Api::new(
        String::new(),
        vec![],
        vec![
            Component {
                rust_name: "Point".to_owned(),
                description: None,
                kind: point_kind,
            },
            Component {
                rust_name: "Place".to_owned(),
                description: None,
                kind: ComponentKind::Struct(vec![Field {
                    wire_name: "location".to_owned(),
                    identifier_words: None,
                    rust_name: "location".to_owned(),
                    description: None,
                    ty: TypeRef::Coordinates(codec),
                    required: false,
                    treat_error_as_none: true,
                    none_if: vec![],
                }]),
            },
        ],
        vec![],
        vec![],
        vec![],
    );
    let options = SplitOptions::from_base_name("places").expect("valid package name");
    let output = render_split(&api, &options);

    assert!(output.model_requirements.treat_error_as_none);
    assert!(!output.model_requirements.json_value);
    assert!(!output.client_requirements.json_value);
    assert!(
        !output.models[0].contents.contains("satay_runtime"),
        "split models should not reference satay_runtime:\n{}",
        output.models[0].contents
    );
    assert!(
        output.models[0]
            .contents
            .contains("satay_model::__private::serde_string::pair"),
        "split models should import from satay_model:\n{}",
        output.models[0].contents
    );
}

#[test]
fn render_split_propagates_model_url_to_client_and_uses_satay_model() {
    let url_ty = TypeRef::ParsedString(StringCodec::Standard(ParseAs::Url));
    let model_only = Api::new(
        String::new(),
        vec![],
        vec![Component {
            rust_name: "Link".to_owned(),
            description: None,
            kind: ComponentKind::Struct(vec![Field {
                wire_name: "href".to_owned(),
                identifier_words: None,
                rust_name: "href".to_owned(),
                description: None,
                ty: url_ty.clone(),
                required: true,
                treat_error_as_none: false,
                none_if: vec![],
            }]),
        }],
        vec![],
        vec![],
        vec![operation_with_body(None)],
    );
    let options = SplitOptions::from_base_name("links").expect("valid package name");
    let model_output = render_split(&model_only, &options);

    assert!(model_output.model_requirements.url);
    assert!(model_output.client_requirements.url);
    assert!(
        model_output.models[0].contents.contains("satay_model::Url"),
        "split models should reference satay_model::Url:\n{}",
        model_output.models[0].contents
    );
    assert!(
        !model_output.models[0].contents.contains("satay_runtime"),
        "split models should not reference satay_runtime:\n{}",
        model_output.models[0].contents
    );
    let single = render_api(&model_only, GenerateOptions::default());
    let single_types = single
        .iter()
        .find(|file| file.relative_path == "types.rs")
        .expect("single-crate types.rs");
    assert!(
        single_types.contents.contains("satay_runtime::Url"),
        "single-crate types.rs should keep satay_runtime::Url:\n{}",
        single_types.contents
    );

    let mut operation = operation_with_body(None);
    operation.parameters.push(Parameter {
        wire_name: "target".to_owned(),
        rust_name: "target".to_owned(),
        description: None,
        location: ParameterLocation::Query,
        ty: url_ty,
        required: true,
        default: None,
    });
    let op_only = Api::new(
        String::new(),
        vec![],
        vec![],
        vec![],
        vec![],
        vec![operation],
    );
    let op_output = render_split(&op_only, &options);
    assert!(!op_output.model_requirements.url);
    assert!(op_output.client_requirements.url);
}

#[test]
fn render_split_does_not_add_serde_bounds_to_encode_named_parts_fn() {
    let operation = Operation {
        fn_name: "encode_payload".to_owned(),
        tags: vec![],
        description: None,
        input_name: "EncodePayloadInput".to_owned(),
        response_name: "EncodePayloadResponse".to_owned(),
        method: HttpMethod::Get,
        path: "/encode/{payload}".to_owned(),
        path_segments: vec![
            PathSegment::Literal("/encode/".to_owned()),
            PathSegment::Parameter("payload".to_owned()),
        ],
        parameters: vec![Parameter {
            wire_name: "payload".to_owned(),
            rust_name: "payload".to_owned(),
            description: None,
            location: ParameterLocation::Path,
            ty: TypeRef::String,
            required: true,
            default: None,
        }],
        request_body: None,
        responses: vec![],
    };
    let api = Api::new(
        String::new(),
        vec![],
        vec![],
        vec![],
        vec![],
        vec![operation],
    );
    let options = SplitOptions::from_base_name("codec").expect("valid package name");
    let output = render_split(&api, &options);

    let parts = output
        .client
        .iter()
        .find(|file| file.relative_path == "encode_payload/parts.rs")
        .expect("encode_payload/parts.rs");
    assert!(
        !parts.contents.contains("serde::") && !parts.contents.contains("use serde"),
        "parts.rs should not reference serde:\n{}",
        parts.contents
    );
}

#[test]
fn query_only_api_key_allows_infallible_apply() {
    let api = Api::new(
        String::new(),
        vec![ApiKeySecurityScheme {
            location: ApiKeyLocation::Query,
            wire_name: "api_key".to_owned(),
            rust_name: "api_key".to_owned(),
        }],
        vec![],
        vec![],
        vec![],
        vec![operation_with_body(None)],
    );
    let files = render_api(&api, GenerateOptions::default());
    let api_file = files
        .iter()
        .find(|file| file.relative_path == "api.rs")
        .expect("api.rs");
    assert!(
        api_file.contents.contains("clippy::unnecessary_wraps"),
        "query-only API key apply should allow unnecessary_wraps:\n{}",
        api_file.contents
    );
}

#[test]
fn storage_generics_rewrite_only_local_type_paths_and_group_apis() {
    use crate::model::{Enum, EnumFallback, EnumVariant};

    let api = Api::new(
        String::new(),
        vec![],
        vec![
            Component {
                rust_name: "Error".to_owned(),
                description: None,
                kind: ComponentKind::Struct(vec![Field {
                    wire_name: "message".to_owned(),
                    identifier_words: None,
                    rust_name: "message".to_owned(),
                    description: None,
                    ty: TypeRef::String,
                    required: true,
                    treat_error_as_none: false,
                    none_if: vec![],
                }]),
            },
            Component {
                rust_name: "Result".to_owned(),
                description: None,
                kind: ComponentKind::Struct(vec![Field {
                    wire_name: "value".to_owned(),
                    identifier_words: None,
                    rust_name: "value".to_owned(),
                    description: None,
                    ty: TypeRef::String,
                    required: true,
                    treat_error_as_none: false,
                    none_if: vec![],
                }]),
            },
            Component {
                rust_name: "Kind".to_owned(),
                description: None,
                kind: ComponentKind::Enum(Enum {
                    variants: vec![EnumVariant {
                        wire_name: "a".to_owned(),
                        rust_name: "A".to_owned(),
                    }],
                    fallback: EnumFallback::OtherString,
                }),
            },
        ],
        vec![],
        vec![ApiGroup {
            wire_name: Some("core".to_owned()),
            rust_name: "core".to_owned(),
            description: None,
            operations: vec![GroupOperation {
                operation_index: 0,
                method_name: "create_pet".to_owned(),
            }],
        }],
        vec![operation_with_body(None)],
    );

    let files = render_api(&api, GenerateOptions::default());
    let types = files
        .iter()
        .find(|file| file.relative_path == "types.rs")
        .expect("types.rs");
    assert!(
        !types.contents.contains("D::Error<S>") && !types.contents.contains("fmt::Result<S>"),
        "associated and module-qualified types must not receive <S>:\n{}",
        types.contents
    );

    let api_rs = files
        .iter()
        .find(|file| file.relative_path == "api.rs")
        .expect("api.rs");
    assert!(
        !api_rs.contents.contains("satay_runtime::Error<S>"),
        "external satay_runtime::Error must not receive <S>:\n{}",
        api_rs.contents
    );
    assert!(
        api_rs.contents.contains("core::Api<'_, S>"),
        "local group named `core` must still receive <S>:\n{}",
        api_rs.contents
    );
}

fn operation_with_body(required: Option<bool>) -> Operation {
    Operation {
        fn_name: "create_pet".to_owned(),
        tags: vec![],
        description: None,
        input_name: "CreatePetInput".to_owned(),
        response_name: "CreatePetResponse".to_owned(),
        method: HttpMethod::Post,
        path: "/pets".to_owned(),
        path_segments: vec![PathSegment::Literal("/pets".to_owned())],
        parameters: vec![],
        request_body: required.map(|required| RequestBody {
            field_name: "body".to_owned(),
            description: None,
            content_type: "application/json".to_owned(),
            ty: TypeRef::Named("Pet".to_owned()),
            required,
        }),
        responses: vec![],
    }
}

fn type_path_is(ty: &syn::Type, expected: &str) -> bool {
    let Type::Path(path) = ty else {
        return false;
    };
    path.path.is_ident(expected)
}

fn option_inner(ty: &syn::Type) -> Option<&syn::Type> {
    let Type::Path(path) = ty else {
        return None;
    };
    let segment = path.path.segments.first()?;
    if segment.ident != "Option" {
        return None;
    }
    let PathArguments::AngleBracketed(arguments) = &segment.arguments else {
        return None;
    };
    let GenericArgument::Type(inner) = arguments.args.first()? else {
        return None;
    };
    Some(inner)
}
