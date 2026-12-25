//! HTTP operation, parameter, response, security, and tag group lowering.

use std::collections::{BTreeMap, BTreeSet};
use std::mem;

use satay_ir::{
    ApiKeyLocation as IrApiKeyLocation, HttpMethod, Parameter as IrParameter, ParameterLocation,
    ResponseStatus as IrResponseStatus, SecurityRequirement, SecurityScheme as IrSecurityScheme,
    SecuritySchemeKind, Tag,
};
use serde_json::Value;

use crate::error::{Error, ValidationError};
use crate::ident::{
    group_ident, join_camel_words, property_ident, split_camel_words, type_ident, unique_ident,
    unique_ident_case_insensitive, value_ident,
};
use crate::lower::schema::SchemaLowerer;
use crate::model::{
    ApiGroup, BearerSource, Component, CredentialTransport, GroupOperation, Operation, Parameter,
    ParameterDefault, ParsedStringKind, PathSegment, RequestBody, ResponseCase, ResponseProjection,
    ResponseStatus, SecurityScheme, TsType,
};

const RESERVED_MODULE_NAMES: &[&str] =
    &["api", "fetch", "index", "models", "operations", "runtime"];

/// Security scheme kinds the generated client can attach, listed in errors.
const SUPPORTED_SECURITY_SCHEMES: &str =
    "apiKey (header, query, cookie), http (scheme: bearer), oauth2, openIdConnect";

/// Lowers the security schemes the generated client can attach: header, query,
/// and cookie API keys, and bearer tokens (`http` bearer, `oauth2`,
/// `openIdConnect`).
pub(crate) fn lower_security_schemes(schemes: &[IrSecurityScheme]) -> Vec<SecurityScheme> {
    let mut used_fields = BTreeSet::from([
        "baseUrl".to_owned(),
        "authHeaders".to_owned(),
        "authQuery".to_owned(),
        "withBaseUrl".to_owned(),
        "constructor".to_owned(),
    ]);
    let mut used_setters = BTreeSet::from(["withBaseUrl".to_owned(), "constructor".to_owned()]);
    let mut result = vec![];
    for scheme in schemes {
        let transport = match &scheme.kind {
            SecuritySchemeKind::ApiKey {
                wire_name,
                location: IrApiKeyLocation::Header,
            } => CredentialTransport::Header(wire_name.clone()),
            SecuritySchemeKind::ApiKey {
                wire_name,
                location: IrApiKeyLocation::Query,
            } => CredentialTransport::Query(wire_name.clone()),
            SecuritySchemeKind::ApiKey {
                wire_name,
                location: IrApiKeyLocation::Cookie,
            } => CredentialTransport::Cookie(wire_name.clone()),
            // RFC 7235: auth-scheme names are case-insensitive.
            SecuritySchemeKind::Http {
                scheme,
                bearer_format,
            } if scheme.eq_ignore_ascii_case("bearer") => CredentialTransport::Bearer {
                source: BearerSource::Http,
                format: bearer_format.clone(),
            },
            // RFC 6750: OAuth 2.0 / OIDC access tokens travel as bearer tokens.
            SecuritySchemeKind::OAuth2 { .. } => CredentialTransport::Bearer {
                source: BearerSource::OAuth2,
                format: None,
            },
            SecuritySchemeKind::OpenIdConnect { .. } => CredentialTransport::Bearer {
                source: BearerSource::OpenIdConnect,
                format: None,
            },
            SecuritySchemeKind::ApiKey {
                location: IrApiKeyLocation::Unsupported(_),
                ..
            }
            | SecuritySchemeKind::Http { .. }
            | SecuritySchemeKind::MutualTls => continue,
        };
        let ts_name = unique_ident(value_ident(&scheme.name), &mut used_fields);
        let setter_name = unique_ident(format!("with{}", type_ident(&ts_name)), &mut used_setters);
        result.push(SecurityScheme {
            scheme_name: scheme.name.clone(),
            ts_name,
            setter_name,
            transport,
            description: scheme.description.clone(),
        });
    }
    result
}

/// Why one security requirement alternative cannot be satisfied.
enum UnsatisfiableAlternative<'a> {
    /// The scheme is not lowered to a credential option.
    Unsupported(&'a str),
    /// Two required schemes write the same header or cookie, so one would
    /// silently overwrite the other.
    Conflict {
        first: &'a str,
        second: &'a str,
        target: String,
    },
}

/// Rejects an operation whose effective security has no alternative the
/// generated client can satisfy: every scheme must be lowered, and no two
/// schemes may write the same header or cookie. Missing credential support
/// thus fails generation instead of surfacing at runtime as an
/// unauthenticated request. An empty requirement list or an anonymous
/// alternative passes. The error reports the first alternative's failure.
fn validate_operation_security(
    requirements: &[SecurityRequirement],
    inherited: bool,
    declared: &[IrSecurityScheme],
    lowered: &BTreeMap<&str, &CredentialTransport>,
    operation_context: &str,
) -> Result<(), ValidationError> {
    let mut first_failure = None;
    for alternative in requirements {
        match check_security_alternative(alternative, lowered) {
            Ok(()) => return Ok(()),
            Err(failure) => {
                first_failure.get_or_insert(failure);
            }
        }
    }
    let Some(failure) = first_failure else {
        return Ok(());
    };
    let reason = match failure {
        UnsatisfiableAlternative::Unsupported(name) => {
            let shape = declared
                .iter()
                .find(|scheme| scheme.name == name)
                .map_or_else(
                    || "not declared in components.securitySchemes".to_owned(),
                    |scheme| describe_security_scheme_kind(&scheme.kind),
                );
            format!(
                "security scheme `{name}` ({shape}) is not supported; supported: {SUPPORTED_SECURITY_SCHEMES}"
            )
        }
        UnsatisfiableAlternative::Conflict {
            first,
            second,
            target,
        } => format!(
            "security schemes `{first}` and `{second}` are required together but both set {target}"
        ),
    };
    let context = if inherited {
        format!("security (inherited by {operation_context})")
    } else {
        format!("{operation_context}.security")
    };
    Err(ValidationError::InvalidOperation { context, reason })
}

fn check_security_alternative<'a>(
    alternative: &'a SecurityRequirement,
    lowered: &BTreeMap<&str, &CredentialTransport>,
) -> Result<(), UnsatisfiableAlternative<'a>> {
    // (header name, claiming scheme); header names compare case-insensitively.
    let mut headers = Vec::<(&str, &str)>::new();
    // (cookie name, claiming scheme); cookie names compare case-sensitively.
    let mut cookies = Vec::<(&str, &str)>::new();
    for required in &alternative.schemes {
        let name = required.scheme.as_str();
        let Some(transport) = lowered.get(name) else {
            return Err(UnsatisfiableAlternative::Unsupported(name));
        };
        let header = match transport {
            CredentialTransport::Header(header) => header.as_str(),
            CredentialTransport::Bearer { .. } => "Authorization",
            CredentialTransport::Cookie(cookie) => {
                if let Some(&(_, first)) = cookies.iter().find(|(claimed, _)| claimed == cookie) {
                    return Err(UnsatisfiableAlternative::Conflict {
                        first,
                        second: name,
                        target: format!("the `{cookie}` cookie"),
                    });
                }
                cookies.push((cookie, name));
                // Cookie schemes share one `Cookie` header; only the first claims it.
                if cookies.len() > 1 {
                    continue;
                }
                "Cookie"
            }
            CredentialTransport::Query(_) => continue,
        };
        if let Some(&(claimed, first)) = headers
            .iter()
            .find(|(claimed, _)| claimed.eq_ignore_ascii_case(header))
        {
            return Err(UnsatisfiableAlternative::Conflict {
                first,
                second: name,
                target: format!("the `{claimed}` header"),
            });
        }
        headers.push((header, name));
    }
    Ok(())
}

fn describe_security_scheme_kind(kind: &SecuritySchemeKind) -> String {
    match kind {
        SecuritySchemeKind::ApiKey { location, .. } => {
            let location = match location {
                IrApiKeyLocation::Query => "query",
                IrApiKeyLocation::Header => "header",
                IrApiKeyLocation::Cookie => "cookie",
                IrApiKeyLocation::Unsupported(other) => other,
            };
            format!("type: apiKey, in: {location}")
        }
        SecuritySchemeKind::Http { scheme, .. } => format!("type: http, scheme: {scheme}"),
        SecuritySchemeKind::OAuth2 { .. } => "type: oauth2".to_owned(),
        SecuritySchemeKind::OpenIdConnect { .. } => "type: openIdConnect".to_owned(),
        SecuritySchemeKind::MutualTls => "type: mutualTLS".to_owned(),
    }
}

/// Lowers all non-skipped HTTP operations across all paths, returning the lowered
/// operations along with the set of all reserved type names (components + operations).
pub(crate) fn lower_operations(
    api: &satay_ir::Api,
    components: &[Component],
    security_schemes: &[SecurityScheme],
    schemas: &mut SchemaLowerer<'_>,
) -> Result<(Vec<Operation>, BTreeSet<String>), Error> {
    let mut used_fn_names_lower = RESERVED_MODULE_NAMES
        .iter()
        .map(|s| s.to_ascii_lowercase())
        .collect::<BTreeSet<String>>();
    let mut used_type_prefixes = BTreeSet::new();
    let mut used_type_names = components
        .iter()
        .flat_map(|c| {
            [
                c.ts_name.clone(),
                format!("{}Schema", c.ts_name),
                format!("{}Wire", c.ts_name),
            ]
        })
        .collect::<BTreeSet<String>>();
    let mut operations = vec![];
    let lowered_security = security_schemes
        .iter()
        .map(|scheme| (scheme.scheme_name.as_str(), &scheme.transport))
        .collect::<BTreeMap<_, _>>();

    for path_item in &api.http().paths {
        for ir_op in &path_item.operations {
            if ir_op.interpretation.skip {
                continue;
            }
            let context = format!("paths.{}.{}", path_item.path, method_label(ir_op.method));
            if let Some(diag) = &ir_op.responses_diagnostic {
                return Err(Error::Frontend(diag.clone()));
            }
            validate_operation_security(
                ir_op.security.as_deref().unwrap_or(&api.http().security),
                ir_op.security.is_none(),
                &api.http().security_schemes,
                &lowered_security,
                &context,
            )?;

            let raw_name = ir_op
                .source_id
                .clone()
                .unwrap_or_else(|| infer_operation_name(ir_op.method, &path_item.path));
            let fn_name =
                unique_ident_case_insensitive(value_ident(&raw_name), &mut used_fn_names_lower);
            let type_prefix = unique_ident(type_ident(&fn_name), &mut used_type_prefixes);
            let input_name = alloc_operation_type_name(
                &type_prefix,
                "Input",
                "OperationInput",
                &mut used_type_names,
            );
            let response_name = alloc_operation_type_name(
                &type_prefix,
                "Response",
                "OperationResponse",
                &mut used_type_names,
            );
            let action_name = alloc_operation_type_name(
                &type_prefix,
                "Action",
                "OperationAction",
                &mut used_type_names,
            );

            let merged_params = merge_parameters(&path_item.parameters, &ir_op.parameters);
            let mut used_input_fields = BTreeSet::new();
            let parameters = lower_operation_parameters(
                &merged_params,
                schemas,
                &mut used_input_fields,
                &context,
            )?;
            let path_segments = parse_path_segments(&path_item.path, &parameters, &context)?;
            let request_body = lower_request_body(
                ir_op.request_body.as_ref(),
                schemas,
                &mut used_input_fields,
                &context,
            )?;
            let responses = lower_responses(&ir_op.responses, schemas, &context)?;

            operations.push(Operation {
                fn_name,
                type_prefix,
                input_name,
                response_name,
                action_name,
                method: ir_op.method,
                path: path_item.path.clone(),
                path_segments,
                description: ir_op.description.clone(),
                tags: ir_op.tags.clone(),
                parameters,
                request_body,
                responses,
            });
        }
    }

    Ok((operations, used_type_names))
}

fn lower_operation_parameters(
    merged_params: &[&IrParameter],
    schemas: &mut SchemaLowerer<'_>,
    used_input_fields: &mut BTreeSet<String>,
    context: &str,
) -> Result<Vec<Parameter>, Error> {
    let mut parameters = vec![];
    for ir_param in merged_params {
        let param_ctx = format!("{context}.parameters.{}", ir_param.wire_name);
        if ir_param.location == ParameterLocation::Cookie {
            return Err(ValidationError::InvalidOperation {
                context: param_ctx,
                reason: "cookie parameters are not supported".to_owned(),
            }
            .into());
        }
        if ir_param.location == ParameterLocation::Path && !ir_param.required {
            return Err(ValidationError::InvalidOperation {
                context: param_ctx,
                reason: "path parameters must be required".to_owned(),
            }
            .into());
        }
        let mut ty = schemas.lower_schema_use(&ir_param.schema, &param_ctx)?;
        // On optional query/header parameters, fold nullable into optionality.
        if !ir_param.required
            && matches!(
                ir_param.location,
                ParameterLocation::Query | ParameterLocation::Header
            )
            && let TsType::Nullable(inner) = ty
        {
            ty = *inner;
        }
        validate_parameter_type(&ty, ir_param.location, &param_ctx)?;
        let default = lower_parameter_default(
            ir_param.schema.annotations.default.as_ref(),
            &ty,
            ir_param.required,
            ir_param.location,
            &param_ctx,
        )?;
        let ts_name = unique_ident(property_ident(&ir_param.wire_name), used_input_fields);
        parameters.push(Parameter {
            wire_name: ir_param.wire_name.clone(),
            ts_name,
            location: ir_param.location,
            required: ir_param.required,
            description: ir_param.description.clone(),
            ty,
            default,
        });
    }
    Ok(parameters)
}

fn lower_request_body(
    request_body: Option<&satay_ir::RequestBody>,
    schemas: &mut SchemaLowerer<'_>,
    used_input_fields: &mut BTreeSet<String>,
    context: &str,
) -> Result<Option<RequestBody>, Error> {
    let Some(ir_body) = request_body else {
        return Ok(None);
    };
    let json_media = ir_body
        .content
        .iter()
        .find(|m| is_json_media_type(&m.media_type))
        .ok_or_else(|| ValidationError::InvalidOperation {
            context: format!("{context}.requestBody"),
            reason: "requestBody must declare a JSON media type".to_owned(),
        })?;
    let schema = json_media
        .schema
        .as_ref()
        .ok_or_else(|| ValidationError::InvalidOperation {
            context: format!("{context}.requestBody"),
            reason: "JSON requestBody must declare a schema".to_owned(),
        })?;
    let ty = schemas.lower_schema_use(schema, &format!("{context}.requestBody"))?;
    let ts_name = unique_ident("body".to_owned(), used_input_fields);
    Ok(Some(RequestBody {
        ts_name,
        media_type: json_media.media_type.clone(),
        required: ir_body.required,
        description: ir_body.description.clone(),
        ty,
    }))
}

fn lower_responses(
    ir_responses: &[satay_ir::Response],
    schemas: &mut SchemaLowerer<'_>,
    context: &str,
) -> Result<Vec<ResponseCase>, Error> {
    let mut responses = vec![];
    let mut seen_statuses = BTreeSet::new();
    for ir_resp in ir_responses {
        let Some((status, ok)) = lower_response_status(ir_resp, context)? else {
            continue;
        };

        if !seen_statuses.insert(status) {
            let label = match status {
                ResponseStatus::Exact(code) => code.to_string(),
                ResponseStatus::Range(class) => format!("{class}xx"),
            };
            return Err(ValidationError::InvalidOperation {
                context: format!("{context}.responses.{label}"),
                reason: format!("duplicate HTTP response status `{label}`"),
            }
            .into());
        }

        let (body, projection) = lower_response_body(&ir_resp.content, schemas, context)?;
        responses.push(ResponseCase {
            status,
            ok,
            description: ir_resp.description.clone(),
            body,
            projection,
        });
    }
    Ok(responses)
}

fn lower_response_status(
    ir_resp: &satay_ir::Response,
    context: &str,
) -> Result<Option<(ResponseStatus, bool)>, Error> {
    match &ir_resp.status {
        IrResponseStatus::Exact(code) => {
            if !(100..=599).contains(code) {
                return Err(ValidationError::InvalidOperation {
                    context: format!("{context}.responses.{code}"),
                    reason: format!(
                        "HTTP response status `{code}` is out of range (expected 100-599)"
                    ),
                }
                .into());
            }
            Ok(Some((
                ResponseStatus::Exact(*code),
                (200..300).contains(code),
            )))
        }
        IrResponseStatus::Range(class) => {
            if !(1..=5).contains(class) {
                return Err(ValidationError::InvalidOperation {
                    context: format!("{context}.responses.{class}xx"),
                    reason: format!(
                        "HTTP response status range `{class}xx` is out of range (expected 1xx-5xx)"
                    ),
                }
                .into());
            }
            Ok(Some((ResponseStatus::Range(*class), *class == 2)))
        }
        IrResponseStatus::Default => {
            // Bodyless default responses are ignored (covered by `unexpected`);
            // default responses with bodies are not supported yet.
            if ir_resp.content.iter().any(|c| c.media.schema.is_some()) {
                return Err(ValidationError::InvalidOperation {
                    context: format!("{context}.responses.default"),
                    reason: "default responses with bodies are not supported yet".to_owned(),
                }
                .into());
            }
            Ok(None)
        }
        IrResponseStatus::Invalid(raw) => Err(ValidationError::InvalidOperation {
            context: format!("{context}.responses.{raw}"),
            reason: format!("invalid HTTP response status `{raw}`"),
        }
        .into()),
    }
}

fn lower_response_body(
    media_types: &[satay_ir::ResponseMediaType],
    schemas: &mut SchemaLowerer<'_>,
    context: &str,
) -> Result<(Option<TsType>, Option<ResponseProjection>), Error> {
    let Some(entry) = media_types
        .iter()
        .find(|m| is_json_media_type(&m.media.media_type))
    else {
        return Ok((None, None));
    };
    if let Some(proj) = &entry.projection {
        let ty =
            schemas.lower_schema_use(&proj.output, &format!("{context}.responses.projected"))?;
        Ok((
            Some(ty),
            Some(ResponseProjection {
                unwrap_field: proj.selector.unwrap_field.clone(),
                unwrap_required: proj.unwrap_required,
                map_field: proj.selector.map_field.clone(),
                map_required: proj.map_required,
            }),
        ))
    } else if let Some(schema) = &entry.media.schema {
        let ty = schemas.lower_schema_use(schema, &format!("{context}.responses.body"))?;
        Ok((Some(ty), None))
    } else {
        Ok((None, None))
    }
}

/// Groups operations by `OpenAPI` tags in deterministic root-tag + encounter order.
pub(crate) fn lower_groups(
    tags: &[Tag],
    security_schemes: &[SecurityScheme],
    operations: &[Operation],
    used_type_names: &mut BTreeSet<String>,
) -> Vec<ApiGroup> {
    let used_tags = operations
        .iter()
        .flat_map(|op| op.tags.iter().map(String::as_str))
        .collect::<BTreeSet<&str>>();

    let mut ordered_tags = vec![];
    let mut seen = BTreeSet::new();
    for tag in tags {
        if used_tags.contains(tag.name.as_str()) && seen.insert(tag.name.clone()) {
            ordered_tags.push((tag.name.clone(), tag.description.clone()));
        }
    }
    for op in operations {
        for tag in &op.tags {
            if seen.insert(tag.clone()) {
                ordered_tags.push((tag.clone(), None));
            }
        }
    }

    let mut used_accessors_lower = RESERVED_MODULE_NAMES
        .iter()
        .map(|s| s.to_ascii_lowercase())
        .collect::<BTreeSet<String>>();
    for reserved in [
        "baseUrl",
        "authHeaders",
        "authQuery",
        "withBaseUrl",
        "constructor",
    ] {
        used_accessors_lower.insert(reserved.to_ascii_lowercase());
    }
    for scheme in security_schemes {
        used_accessors_lower.insert(scheme.ts_name.to_ascii_lowercase());
        used_accessors_lower.insert(scheme.setter_name.to_ascii_lowercase());
    }

    used_type_names.insert("Api".to_owned());
    let mut groups = vec![];

    for (tag_name, description) in ordered_tags {
        let base_name = group_ident(&tag_name);
        let ts_name = unique_ident_case_insensitive(base_name.clone(), &mut used_accessors_lower);
        let class_name = unique_ident(format!("{}Api", type_ident(&ts_name)), used_type_names);
        groups.push(build_group(
            Some(tag_name),
            ts_name,
            class_name,
            description,
            Some(&base_name),
            operations,
        ));
    }

    if operations.iter().any(|op| op.tags.is_empty()) {
        let ts_name =
            unique_ident_case_insensitive("untagged".to_owned(), &mut used_accessors_lower);
        let class_name = unique_ident("UntaggedApi".to_owned(), used_type_names);
        groups.push(build_group(
            None,
            ts_name,
            class_name,
            Some("Operations without an OpenAPI tag.".to_owned()),
            None,
            operations,
        ));
    }

    groups
}

fn build_group(
    wire_name: Option<String>,
    ts_name: String,
    class_name: String,
    description: Option<String>,
    group_base_name: Option<&str>,
    operations: &[Operation],
) -> ApiGroup {
    let mut used_methods = BTreeSet::from(["constructor".to_owned()]);
    let ops = operations
        .iter()
        .enumerate()
        .filter(|(_, op)| match &wire_name {
            Some(tag) => op.tags.contains(tag),
            None => op.tags.is_empty(),
        })
        .map(|(operation_index, op)| {
            let candidate = group_base_name
                .and_then(|group| strip_group_from_operation(&op.fn_name, group))
                .unwrap_or_else(|| op.fn_name.clone());
            GroupOperation {
                operation_index,
                method_name: unique_ident(candidate, &mut used_methods),
            }
        })
        .collect();

    ApiGroup {
        wire_name,
        ts_name,
        class_name,
        description,
        operations: ops,
    }
}

fn strip_group_from_operation(op_fn: &str, group: &str) -> Option<String> {
    let op_words = split_camel_words(op_fn);
    let group_words = split_camel_words(group);
    if group_words.is_empty() || group_words.len() >= op_words.len() {
        return None;
    }
    if op_words.starts_with(&group_words) {
        let rest = &op_words[group_words.len()..];
        if !rest.is_empty() {
            return Some(join_camel_words(rest));
        }
    }
    None
}

fn merge_parameters<'a>(
    path_params: &'a [IrParameter],
    op_params: &'a [IrParameter],
) -> Vec<&'a IrParameter> {
    let mut merged = path_params.iter().collect::<Vec<&'a IrParameter>>();
    for param in op_params {
        if let Some(existing) = merged
            .iter_mut()
            .find(|p| p.location == param.location && p.wire_name == param.wire_name)
        {
            *existing = param;
        } else {
            merged.push(param);
        }
    }
    merged
}

fn parse_path_segments(
    path: &str,
    parameters: &[Parameter],
    context: &str,
) -> Result<Vec<PathSegment>, ValidationError> {
    let mut segments = vec![];
    let mut literal = String::new();
    let mut chars = path.chars().peekable();
    let mut used_path_params = BTreeSet::new();

    while let Some(ch) = chars.next() {
        if ch == '{' {
            if !literal.is_empty() {
                segments.push(PathSegment::Literal(mem::take(&mut literal)));
            }
            let mut param_name = String::new();
            let mut closed = false;
            for next in chars.by_ref() {
                if next == '}' {
                    closed = true;
                    break;
                }
                param_name.push(next);
            }
            if !closed || param_name.is_empty() {
                return Err(ValidationError::InvalidOperation {
                    context: context.to_owned(),
                    reason: format!("invalid path parameter placeholder in `{path}`"),
                });
            }
            let param = parameters
                .iter()
                .find(|p| p.location == ParameterLocation::Path && p.wire_name == param_name)
                .ok_or_else(|| ValidationError::InvalidOperation {
                    context: context.to_owned(),
                    reason: format!(
                        "path placeholder `{{{param_name}}}` has no matching path parameter"
                    ),
                })?;
            used_path_params.insert(param.wire_name.clone());
            segments.push(PathSegment::Param {
                wire_name: param.wire_name.clone(),
                ts_name: param.ts_name.clone(),
            });
        } else {
            literal.push(ch);
        }
    }

    if !literal.is_empty() {
        segments.push(PathSegment::Literal(literal));
    }

    for param in parameters
        .iter()
        .filter(|p| p.location == ParameterLocation::Path)
    {
        if !used_path_params.contains(&param.wire_name) {
            return Err(ValidationError::InvalidOperation {
                context: context.to_owned(),
                reason: format!(
                    "path parameter `{}` is not referenced in path template `{path}`",
                    param.wire_name
                ),
            });
        }
    }

    Ok(segments)
}

fn lower_parameter_default(
    default: Option<&Value>,
    ty: &TsType,
    required: bool,
    location: ParameterLocation,
    context: &str,
) -> Result<Option<ParameterDefault>, ValidationError> {
    let Some(value) = default else {
        return Ok(None);
    };
    if required || location == ParameterLocation::Path {
        return Ok(None);
    }
    match (value, ty) {
        (
            Value::String(s),
            TsType::String(_)
            | TsType::StringConst(_)
            | TsType::InlineEnum(_)
            | TsType::ParsedString(ParsedStringKind::Url(_))
            | TsType::Named(_),
        ) => Ok(Some(ParameterDefault::String(s.clone()))),
        (Value::Number(n), TsType::Integer(_) | TsType::Number(_) | TsType::Named(_)) => {
            let num = n
                .as_f64()
                .ok_or_else(|| ValidationError::InvalidOperation {
                    context: context.to_owned(),
                    reason: format!("numeric default `{n}` is not representable as f64"),
                })?;
            Ok(Some(ParameterDefault::Number(num)))
        }
        (Value::Bool(b), TsType::Boolean | TsType::Named(_)) => {
            Ok(Some(ParameterDefault::Bool(*b)))
        }
        _ => Ok(None),
    }
}

fn validate_parameter_type(
    ty: &TsType,
    location: ParameterLocation,
    context: &str,
) -> Result<(), ValidationError> {
    if location == ParameterLocation::Path {
        if matches!(ty, TsType::Array { .. } | TsType::Nullable(_)) {
            return Err(ValidationError::InvalidOperation {
                context: context.to_owned(),
                reason: "path parameters cannot be arrays or nullable".to_owned(),
            });
        }
        if !is_supported_param_scalar(ty) {
            return Err(ValidationError::InvalidOperation {
                context: context.to_owned(),
                reason: "path parameter must be a scalar or named schema".to_owned(),
            });
        }
        return Ok(());
    }

    match ty {
        TsType::Array { item, .. } => {
            if !is_supported_param_scalar(item) {
                return Err(ValidationError::InvalidOperation {
                    context: context.to_owned(),
                    reason: "array parameter items must be scalars or named schemas".to_owned(),
                });
            }
            Ok(())
        }
        other if is_supported_param_scalar(other) => Ok(()),
        _ => Err(ValidationError::InvalidOperation {
            context: context.to_owned(),
            reason: "parameter must be a scalar, named schema, or array of scalars".to_owned(),
        }),
    }
}

fn is_supported_param_scalar(ty: &TsType) -> bool {
    match ty {
        TsType::String(_)
        | TsType::StringConst(_)
        | TsType::Integer(_)
        | TsType::Number(_)
        | TsType::Boolean
        | TsType::InlineEnum(_)
        | TsType::ParsedString(_)
        | TsType::ParsedInteger(_)
        | TsType::Range(_)
        | TsType::Named(_) => true,
        TsType::InlineUnion(branches) => branches.iter().all(|b| {
            matches!(
                b,
                TsType::String(_)
                    | TsType::StringConst(_)
                    | TsType::Integer(_)
                    | TsType::Number(_)
                    | TsType::Boolean
                    | TsType::InlineEnum(_)
                    | TsType::ParsedString(ParsedStringKind::Url(_))
            )
        }),
        TsType::Null
        | TsType::JsonValue
        | TsType::Array { .. }
        | TsType::Map(_)
        | TsType::InlineObject(_)
        | TsType::InlineDiscriminatedUnion(_)
        | TsType::Nullable(_) => false,
    }
}

fn is_json_media_type(media_type: &str) -> bool {
    let base = media_type.split(';').next().unwrap_or("").trim();
    if base.eq_ignore_ascii_case("application/json") {
        return true;
    }
    let lower = base.to_ascii_lowercase();
    lower.starts_with("application/") && lower.ends_with("+json")
}

fn alloc_operation_type_name(
    prefix: &str,
    primary_suffix: &str,
    fallback_suffix: &str,
    used: &mut BTreeSet<String>,
) -> String {
    let primary = format!("{prefix}{primary_suffix}");
    if used.insert(primary.clone()) {
        return primary;
    }
    let fallback = format!("{prefix}{fallback_suffix}");
    unique_ident(fallback, used)
}

fn infer_operation_name(method: HttpMethod, path: &str) -> String {
    format!("{}_{}", method_label(method), path)
}

pub(crate) fn method_label(method: HttpMethod) -> &'static str {
    match method {
        HttpMethod::Get => "get",
        HttpMethod::Post => "post",
        HttpMethod::Put => "put",
        HttpMethod::Patch => "patch",
        HttpMethod::Delete => "delete",
        HttpMethod::Head => "head",
        HttpMethod::Options => "options",
        HttpMethod::Trace => "trace",
    }
}
