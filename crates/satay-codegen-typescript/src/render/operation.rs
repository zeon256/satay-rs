//! Rendering of per-operation files (`operations/<op>.ts`).

use std::collections::BTreeSet;
use std::fmt::Write;

use satay_ir::{HttpMethod, ParameterLocation};

use crate::ImportExtension;
use crate::model::{
    Operation, Parameter, ParameterDefault, PathSegment, ResponseCase, ResponseStatus, TsType,
};
use crate::render::models::{collect_named_refs, render_ts_type, render_zod_expr_for_operation};
use crate::render::runtime::{ModelHelperFlags, render_model_runtime_helpers};
use crate::render::{relative_specifier, render_jsdoc, ts_prop_access, ts_prop_key, ts_string};

/// Returns whether an operation takes any input (parameters or request body).
pub(crate) fn has_input(op: &Operation) -> bool {
    !op.parameters.is_empty() || op.request_body.is_some()
}

/// Returns whether at least one input field is required.
pub(crate) fn has_required_input(op: &Operation) -> bool {
    op.parameters.iter().any(|p| p.required) || op.request_body.as_ref().is_some_and(|b| b.required)
}

/// Renders one `operations/<op>.ts` module.
pub(crate) fn render_operation_file(
    op: &Operation,
    models_import: Option<&str>,
    ext: ImportExtension,
) -> String {
    let encode_fn_name = format!("encode{}", op.type_prefix);
    let (named_types, named_schemas, mut needs_zod) = collect_operation_refs(op);

    // Render body first to collect all inline Zod codec helpers needed by this operation.
    let mut op_helpers = ModelHelperFlags::default();
    let mut body_out = String::new();

    if has_input(op) {
        body_out.push_str(&render_input_interface(op));
        body_out.push('\n');
    }

    body_out.push_str(&render_response_type(op));
    body_out.push('\n');

    body_out.push_str(&render_encode_function(
        op,
        &encode_fn_name,
        &mut op_helpers,
    ));
    body_out.push('\n');

    body_out.push_str(&render_decode_function(op, &mut op_helpers));
    body_out.push('\n');

    body_out.push_str(&render_action_class(op));

    let helper_code = render_model_runtime_helpers(op_helpers);
    if !helper_code.is_empty() {
        needs_zod = true;
    }

    let mut out = render_operation_imports(
        op,
        &encode_fn_name,
        needs_zod,
        ext,
        models_import,
        &named_schemas,
        &named_types,
    );
    out.push('\n');

    if !helper_code.is_empty() {
        out.push_str(&helper_code);
        out.push('\n');
    }

    out.push_str(&body_out);
    out
}

fn collect_operation_refs(op: &Operation) -> (BTreeSet<String>, BTreeSet<String>, bool) {
    let mut named_types = BTreeSet::new();
    let mut named_schemas = BTreeSet::new();
    let mut needs_zod = false;

    for param in &op.parameters {
        collect_named_refs(&param.ty, &mut named_types);
        if param_uses_schema_encode(&param.ty) {
            collect_named_refs(&param.ty, &mut named_schemas);
            if param_expr_uses_zod(&param.ty) {
                needs_zod = true;
            }
        }
    }
    if let Some(body) = &op.request_body {
        collect_named_refs(&body.ty, &mut named_types);
        collect_named_refs(&body.ty, &mut named_schemas);
        if expr_uses_zod(&body.ty) {
            needs_zod = true;
        }
    }
    for resp in &op.responses {
        if let Some(body) = &resp.body {
            collect_named_refs(body, &mut named_types);
            collect_named_refs(body, &mut named_schemas);
            if expr_uses_zod(body) {
                needs_zod = true;
            }
        }
    }

    (named_types, named_schemas, needs_zod)
}

fn render_operation_imports(
    op: &Operation,
    encode_fn_name: &str,
    needs_zod: bool,
    ext: ImportExtension,
    models_import: Option<&str>,
    named_schemas: &BTreeSet<String>,
    named_types: &BTreeSet<String>,
) -> String {
    let mut out = String::new();
    out.push_str("import { Result } from \"better-result\";\n");
    if needs_zod {
        out.push_str("import { z } from \"zod\";\n");
    }

    let mut rt_types = vec![
        "Action",
        "RequestError",
        "RequestParts",
        "ResponseDecodeError",
        "ResponseParts",
    ];
    rt_types.sort_unstable();
    rt_types.dedup();

    let rt_import_items = collect_runtime_value_imports(op)
        .into_iter()
        .map(|name| {
            if name == encode_fn_name {
                format!("{name} as __rt_{name}")
            } else {
                name.to_owned()
            }
        })
        .collect::<Vec<String>>();

    let runtime = relative_specifier("../runtime", ext);
    let _ = writeln!(
        out,
        "import {{ {} }} from {runtime};",
        rt_import_items.join(", ")
    );
    let _ = writeln!(
        out,
        "import type {{ {} }} from {runtime};",
        rt_types.join(", ")
    );

    if let Some(import_path) = models_import {
        if !named_schemas.is_empty() {
            let schema_imports = named_schemas
                .iter()
                .map(|n| format!("{n}Schema"))
                .collect::<Vec<_>>()
                .join(", ");
            let _ = writeln!(
                out,
                "import {{ {schema_imports} }} from {};",
                ts_string(import_path)
            );
        }
        if !named_types.is_empty() {
            let type_imports = named_types.iter().cloned().collect::<Vec<_>>().join(", ");
            let _ = writeln!(
                out,
                "import type {{ {type_imports} }} from {};",
                ts_string(import_path)
            );
        }
    }

    out
}

fn collect_runtime_value_imports(op: &Operation) -> Vec<&'static str> {
    let mut rt_values = vec!["buildUrl", "responseBodyBytes"];

    let has_path_param = op
        .path_segments
        .iter()
        .any(|s| matches!(s, PathSegment::Param { .. }));
    let has_query_param = op
        .parameters
        .iter()
        .any(|p| p.location == ParameterLocation::Query);
    let has_header_param = op
        .parameters
        .iter()
        .any(|p| p.location == ParameterLocation::Header);
    let has_encoded_param = op
        .parameters
        .iter()
        .any(|p| param_uses_schema_encode(&p.ty));
    let has_body = op.request_body.is_some();
    let has_plain_json_response = op
        .responses
        .iter()
        .any(|r| r.body.is_some() && r.projection.is_none());
    let has_projected_response = op
        .responses
        .iter()
        .any(|r| r.body.is_some() && r.projection.is_some());

    if has_path_param {
        rt_values.push("encodePathSegment");
    }
    if has_query_param {
        rt_values.push("appendQueryPair");
    }
    if has_header_param || has_body {
        rt_values.push("setHeader");
    }
    if has_encoded_param {
        rt_values.push("encodeParamValue");
    }
    if has_body {
        rt_values.push("encodeJsonBody");
    }
    if has_plain_json_response {
        rt_values.push("decodeJsonBody");
    }
    if has_projected_response {
        rt_values.push("decodeProjectedJsonBody");
    }

    rt_values.sort_unstable();
    rt_values.dedup();
    rt_values
}

fn render_input_interface(op: &Operation) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "export interface {} {{", op.input_name);
    for param in &op.parameters {
        out.push_str(&render_jsdoc(param.description.as_deref()));
        let opt = if param.required { "" } else { "?" };
        let ty = render_ts_type(&param.ty);
        let _ = writeln!(out, "  {}{opt}: {ty};", ts_prop_key(&param.ts_name));
    }
    if let Some(body) = &op.request_body {
        out.push_str(&render_jsdoc(body.description.as_deref()));
        let opt = if body.required { "" } else { "?" };
        let ty = render_ts_type(&body.ty);
        let _ = writeln!(out, "  {}{opt}: {ty};", ts_prop_key(&body.ts_name));
    }
    out.push_str("}\n");
    out
}

fn render_response_type(op: &Operation) -> String {
    let mut variants = vec![];
    for resp in &op.responses {
        let ok_lit = if resp.ok { "true" } else { "false" };
        let body_field = match &resp.body {
            Some(ty) => format!("; body: {}", render_ts_type(ty)),
            None => String::new(),
        };
        let variant = match resp.status {
            ResponseStatus::Exact(code) => {
                format!(
                    "{{ status: {code}; ok: {ok_lit}; statusCode: {code}; headers: Record<string, string>{body_field} }}"
                )
            }
            ResponseStatus::Range(class) => {
                format!(
                    "{{ status: \"{class}xx\"; ok: {ok_lit}; statusCode: number; headers: Record<string, string>{body_field} }}"
                )
            }
        };
        variants.push(variant);
    }

    variants.push(
        "{ status: \"unexpected\"; ok: false; statusCode: number; headers: Record<string, string>; body: Uint8Array }"
            .to_owned(),
    );

    format!(
        "export type {} =\n  | {};\n",
        op.response_name,
        variants.join("\n  | ")
    )
}

fn rt_ref(name: &str, encode_fn_name: &str) -> String {
    if name == encode_fn_name {
        format!("__rt_{name}")
    } else {
        name.to_owned()
    }
}

fn render_encode_function(
    op: &Operation,
    encode_fn_name: &str,
    helpers: &mut ModelHelperFlags,
) -> String {
    let mut out = String::new();
    let input_sig = if !has_input(op) {
        String::new()
    } else if has_required_input(op) {
        format!(", input: {}", op.input_name)
    } else {
        format!(", input: {} = {{}}", op.input_name)
    };

    out.push_str(&render_jsdoc(op.description.as_deref()));
    let _ = writeln!(
        out,
        "export function {encode_fn_name}(baseUrl: string{input_sig}, authHeaders?: Record<string, string>, authQuery?: ReadonlyArray<string>): Result<RequestParts, RequestError> {{"
    );

    // Path construction
    let (path_preamble, path_expr) =
        render_path_expression(&op.path_segments, &op.parameters, encode_fn_name, helpers);
    out.push_str(&path_preamble);
    let _ = writeln!(out, "  const path = {path_expr};");

    // Query pairs
    out.push_str("  const queryPairs = [...(authQuery ?? [])];\n");
    for param in op
        .parameters
        .iter()
        .filter(|p| p.location == ParameterLocation::Query)
    {
        out.push_str(&render_query_param_encoding(param, encode_fn_name, helpers));
    }

    // Headers
    out.push_str("  const headers = { ...authHeaders };\n");
    for param in op
        .parameters
        .iter()
        .filter(|p| p.location == ParameterLocation::Header)
    {
        out.push_str(&render_header_param_encoding(
            param,
            encode_fn_name,
            helpers,
        ));
    }

    out.push_str("  const urlResult = buildUrl(baseUrl, path, queryPairs);\n");
    out.push_str("  if (urlResult.isErr()) {\n    return urlResult;\n  }\n");

    let method_lit = ts_string(http_method_upper(op.method));

    if let Some(body) = &op.request_body {
        let body_read = ts_prop_access("input", &body.ts_name);
        let schema_expr = render_zod_expr_for_operation(&body.ty, helpers);
        let media_lit = ts_string(&body.media_type);
        let encode_json_fn = rt_ref("encodeJsonBody", encode_fn_name);
        if body.required {
            let _ = writeln!(
                out,
                "  const bodyResult = {encode_json_fn}({schema_expr}, {body_read});"
            );
            out.push_str("  if (bodyResult.isErr()) {\n    return bodyResult;\n  }\n");
            let _ = writeln!(
                out,
                "  if (!Object.keys(headers).some((k) => k.toLowerCase() === \"content-type\")) {{\n    setHeader(headers, \"content-type\", {media_lit});\n  }}"
            );
            let _ = writeln!(
                out,
                "  return Result.ok({{ method: {method_lit}, url: urlResult.value, headers, body: bodyResult.value }});"
            );
        } else {
            let _ = writeln!(out, "  if ({body_read} !== undefined) {{");
            let _ = writeln!(
                out,
                "    const bodyResult = {encode_json_fn}({schema_expr}, {body_read});"
            );
            out.push_str("    if (bodyResult.isErr()) {\n      return bodyResult;\n    }\n");
            let _ = writeln!(
                out,
                "    if (!Object.keys(headers).some((k) => k.toLowerCase() === \"content-type\")) {{\n      setHeader(headers, \"content-type\", {media_lit});\n    }}"
            );
            let _ = writeln!(
                out,
                "    return Result.ok({{ method: {method_lit}, url: urlResult.value, headers, body: bodyResult.value }});"
            );
            out.push_str("  }\n");
            let _ = writeln!(
                out,
                "  return Result.ok({{ method: {method_lit}, url: urlResult.value, headers }});"
            );
        }
    } else {
        let _ = writeln!(
            out,
            "  return Result.ok({{ method: {method_lit}, url: urlResult.value, headers }});"
        );
    }

    out.push_str("}\n");
    out
}

fn render_path_expression(
    segments: &[PathSegment],
    parameters: &[Parameter],
    encode_fn_name: &str,
    helpers: &mut ModelHelperFlags,
) -> (String, String) {
    if segments.is_empty() {
        return (String::new(), ts_string("/"));
    }
    let encode_path_fn = rt_ref("encodePathSegment", encode_fn_name);
    let encode_param_fn = rt_ref("encodeParamValue", encode_fn_name);
    let mut preamble = String::new();
    let mut parts = vec![];
    for (idx, seg) in segments.iter().enumerate() {
        match seg {
            PathSegment::Literal(lit) => parts.push(ts_string(lit)),
            PathSegment::Param { wire_name, ts_name } => {
                let read = ts_prop_access("input", ts_name);
                let param = parameters
                    .iter()
                    .find(|p| p.location == ParameterLocation::Path && p.wire_name == *wire_name);
                if let Some(param) = param
                    && param_item_needs_schema_encode(&param.ty)
                {
                    let schema_expr = render_zod_expr_for_operation(&param.ty, helpers);
                    let var = format!("__pathParam{idx}");
                    let _ = writeln!(
                        preamble,
                        "  const {var} = {encode_param_fn}({schema_expr}, {read});\n  if ({var}.isErr()) {{\n    return {var};\n  }}"
                    );
                    parts.push(format!("{encode_path_fn}({var}.value)"));
                } else {
                    parts.push(format!("{encode_path_fn}(String({read}))"));
                }
            }
        }
    }
    (preamble, parts.join(" + "))
}

fn render_query_param_encoding(
    param: &Parameter,
    encode_fn_name: &str,
    helpers: &mut ModelHelperFlags,
) -> String {
    let read = ts_prop_access("input", &param.ts_name);
    let wire = ts_string(&param.wire_name);
    let encode_param_fn = rt_ref("encodeParamValue", encode_fn_name);

    match &param.ty {
        TsType::Array { item, .. } => {
            let item_stmt = if param_item_needs_schema_encode(item) {
                let schema_expr = render_zod_expr_for_operation(item, helpers);
                format!(
                    "const __encoded = {encode_param_fn}({schema_expr}, item);\n    if (__encoded.isErr()) {{\n      return __encoded;\n    }}\n    appendQueryPair(queryPairs, {wire}, __encoded.value);"
                )
            } else {
                format!("appendQueryPair(queryPairs, {wire}, String(item));")
            };
            if param.required {
                format!("  for (const item of {read}) {{\n    {item_stmt}\n  }}\n")
            } else {
                format!(
                    "  if ({read} !== undefined) {{\n    for (const item of {read}) {{\n      {item_stmt}\n    }}\n  }}\n"
                )
            }
        }
        other if param_item_needs_schema_encode(other) => {
            let schema_expr = render_zod_expr_for_operation(other, helpers);
            if param.required {
                format!(
                    "  {{\n    const __encoded = {encode_param_fn}({schema_expr}, {read});\n    if (__encoded.isErr()) {{\n      return __encoded;\n    }}\n    appendQueryPair(queryPairs, {wire}, __encoded.value);\n  }}\n"
                )
            } else if let Some(default) = &param.default {
                let def_wire = render_default_wire(default);
                format!(
                    "  if ({read} !== undefined) {{\n    const __encoded = {encode_param_fn}({schema_expr}, {read});\n    if (__encoded.isErr()) {{\n      return __encoded;\n    }}\n    appendQueryPair(queryPairs, {wire}, __encoded.value);\n  }} else {{\n    appendQueryPair(queryPairs, {wire}, {def_wire});\n  }}\n"
                )
            } else {
                format!(
                    "  if ({read} !== undefined) {{\n    const __encoded = {encode_param_fn}({schema_expr}, {read});\n    if (__encoded.isErr()) {{\n      return __encoded;\n    }}\n    appendQueryPair(queryPairs, {wire}, __encoded.value);\n  }}\n"
                )
            }
        }
        _ => {
            if param.required {
                format!("  appendQueryPair(queryPairs, {wire}, String({read}));\n")
            } else if let Some(default) = &param.default {
                let def_lit = render_default_literal(default);
                format!("  appendQueryPair(queryPairs, {wire}, String({read} ?? {def_lit}));\n")
            } else {
                format!(
                    "  if ({read} !== undefined) {{\n    appendQueryPair(queryPairs, {wire}, String({read}));\n  }}\n"
                )
            }
        }
    }
}

fn render_header_param_encoding(
    param: &Parameter,
    encode_fn_name: &str,
    helpers: &mut ModelHelperFlags,
) -> String {
    let read = ts_prop_access("input", &param.ts_name);
    let wire = ts_string(&param.wire_name);
    let encode_param_fn = rt_ref("encodeParamValue", encode_fn_name);

    match &param.ty {
        TsType::Array { item, .. } => {
            let body = if param_item_needs_schema_encode(item) {
                let schema_expr = render_zod_expr_for_operation(item, helpers);
                format!(
                    "const __parts: Array<string> = [];\n    for (const item of {read}) {{\n      const __encoded = {encode_param_fn}({schema_expr}, item);\n      if (__encoded.isErr()) {{\n        return __encoded;\n      }}\n      __parts.push(__encoded.value);\n    }}\n    setHeader(headers, {wire}, __parts.join(\",\"));"
                )
            } else {
                format!("setHeader(headers, {wire}, {read}.map(String).join(\",\"));")
            };
            if param.required {
                format!("  {{\n    {body}\n  }}\n")
            } else {
                format!("  if ({read} !== undefined) {{\n    {body}\n  }}\n")
            }
        }
        other if param_item_needs_schema_encode(other) => {
            let schema_expr = render_zod_expr_for_operation(other, helpers);
            if param.required {
                format!(
                    "  {{\n    const __encoded = {encode_param_fn}({schema_expr}, {read});\n    if (__encoded.isErr()) {{\n      return __encoded;\n    }}\n    setHeader(headers, {wire}, __encoded.value);\n  }}\n"
                )
            } else if let Some(default) = &param.default {
                let def_wire = render_default_wire(default);
                format!(
                    "  if ({read} !== undefined) {{\n    const __encoded = {encode_param_fn}({schema_expr}, {read});\n    if (__encoded.isErr()) {{\n      return __encoded;\n    }}\n    setHeader(headers, {wire}, __encoded.value);\n  }} else {{\n    setHeader(headers, {wire}, {def_wire});\n  }}\n"
                )
            } else {
                format!(
                    "  if ({read} !== undefined) {{\n    const __encoded = {encode_param_fn}({schema_expr}, {read});\n    if (__encoded.isErr()) {{\n      return __encoded;\n    }}\n    setHeader(headers, {wire}, __encoded.value);\n  }}\n"
                )
            }
        }
        _ => {
            if param.required {
                format!("  setHeader(headers, {wire}, String({read}));\n")
            } else if let Some(default) = &param.default {
                let def_lit = render_default_literal(default);
                format!("  setHeader(headers, {wire}, String({read} ?? {def_lit}));\n")
            } else {
                format!(
                    "  if ({read} !== undefined) {{\n    setHeader(headers, {wire}, String({read}));\n  }}\n"
                )
            }
        }
    }
}

/// Returns whether a scalar parameter (or array item) must be encoded via `encodeParamValue`.
pub(crate) fn param_item_needs_schema_encode(ty: &TsType) -> bool {
    match ty {
        TsType::Named(_)
        | TsType::ParsedString(_)
        | TsType::ParsedInteger(_)
        | TsType::Range(_) => true,
        TsType::InlineUnion(branches) => branches.iter().any(param_item_needs_schema_encode),
        _ => false,
    }
}

/// Returns whether a parameter uses `encodeParamValue` (either directly or per array item).
pub(crate) fn param_uses_schema_encode(ty: &TsType) -> bool {
    match ty {
        TsType::Array { item, .. } => param_item_needs_schema_encode(item),
        other => param_item_needs_schema_encode(other),
    }
}

fn param_expr_uses_zod(ty: &TsType) -> bool {
    match ty {
        TsType::Array { item, .. } => expr_uses_zod(item),
        other => expr_uses_zod(other),
    }
}

fn render_default_literal(default: &ParameterDefault) -> String {
    match default {
        ParameterDefault::String(s) => ts_string(s),
        ParameterDefault::Number(n) => n.to_string(),
        ParameterDefault::Bool(b) => b.to_string(),
    }
}

/// Renders a parameter default as a wire-string expression.
fn render_default_wire(default: &ParameterDefault) -> String {
    match default {
        ParameterDefault::String(s) => ts_string(s),
        ParameterDefault::Number(n) => format!("String({n})"),
        ParameterDefault::Bool(b) => ts_string(&b.to_string()),
    }
}

fn render_decode_function(op: &Operation, helpers: &mut ModelHelperFlags) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "export function decode{}Response(response: ResponseParts): Result<{}, ResponseDecodeError> {{",
        op.type_prefix, op.response_name
    );

    // Exact status codes take precedence over range classes.
    let exacts = op
        .responses
        .iter()
        .filter(|r| matches!(r.status, ResponseStatus::Exact(_)))
        .collect::<Vec<&ResponseCase>>();
    let ranges = op
        .responses
        .iter()
        .filter(|r| matches!(r.status, ResponseStatus::Range(_)))
        .collect::<Vec<&ResponseCase>>();

    if !exacts.is_empty() {
        out.push_str("  switch (response.status) {\n");
        for resp in exacts {
            let ResponseStatus::Exact(code) = resp.status else {
                unreachable!()
            };
            let ok_lit = if resp.ok { "true" } else { "false" };
            let _ = writeln!(out, "    case {code}: {{");
            out.push_str(&render_decode_branch_body(
                resp,
                &format!(
                    "status: {code}, ok: {ok_lit}, statusCode: {code}, headers: response.headers"
                ),
                helpers,
            ));
            out.push_str("    }\n");
        }
        out.push_str("  }\n");
    }

    for resp in ranges {
        let ResponseStatus::Range(class) = resp.status else {
            unreachable!()
        };
        let lo = u16::from(class) * 100;
        let hi = lo + 99;
        let ok_lit = if resp.ok { "true" } else { "false" };
        let _ = writeln!(
            out,
            "  if (response.status >= {lo} && response.status <= {hi}) {{"
        );
        out.push_str(&render_decode_branch_body(
            resp,
            &format!("status: \"{class}xx\", ok: {ok_lit}, statusCode: response.status, headers: response.headers"),
            helpers,
        ));
        out.push_str("  }\n");
    }

    out.push_str(
        "  return Result.ok({\n    status: \"unexpected\",\n    ok: false,\n    statusCode: response.status,\n    headers: response.headers,\n    body: responseBodyBytes(response.body),\n  });\n",
    );
    out.push_str("}\n");
    out
}

fn render_decode_branch_body(
    resp: &ResponseCase,
    status_fields: &str,
    helpers: &mut ModelHelperFlags,
) -> String {
    let Some(body_ty) = &resp.body else {
        return format!("      return Result.ok({{ {status_fields} }});\n");
    };
    let schema_expr = render_zod_expr_for_operation(body_ty, helpers);
    if let Some(proj) = &resp.projection {
        let unwrap_lit = ts_string(&proj.unwrap_field);
        let map_arg = match &proj.map_field {
            Some(f) => format!(", {}, {}", ts_string(f), proj.map_required.unwrap_or(false)),
            None => String::new(),
        };
        format!(
            "      const decoded = decodeProjectedJsonBody(response, {schema_expr}, {unwrap_lit}, {}{map_arg});\n      if (decoded.isErr()) {{\n        return decoded;\n      }}\n      return Result.ok({{ {status_fields}, body: decoded.value }});\n",
            proj.unwrap_required
        )
    } else {
        format!(
            "      const decoded = decodeJsonBody(response, {schema_expr});\n      if (decoded.isErr()) {{\n        return decoded;\n      }}\n      return Result.ok({{ {status_fields}, body: decoded.value }});\n"
        )
    }
}

fn render_action_class(op: &Operation) -> String {
    let prefix = &op.type_prefix;
    let action_name = &op.action_name;
    let input_name = &op.input_name;
    let response_name = &op.response_name;
    let has_in = has_input(op);
    let mut out = String::new();
    out.push_str(&render_jsdoc(op.description.as_deref()));
    let _ = writeln!(
        out,
        "export class {action_name} implements Action<{response_name}> {{"
    );
    out.push_str("  readonly #baseUrl: string;\n");
    if has_in {
        let _ = writeln!(out, "  readonly #input: {input_name};");
    }
    out.push_str("  readonly #authHeaders: Record<string, string> | undefined;\n");
    out.push_str("  readonly #authQuery: ReadonlyArray<string> | undefined;\n\n");

    if has_in {
        let input_param = if has_required_input(op) {
            format!("input: {input_name}")
        } else {
            format!("input: {input_name} = {{}}")
        };
        let _ = writeln!(
            out,
            "  constructor(baseUrl: string, {input_param}, authHeaders?: Record<string, string>, authQuery?: ReadonlyArray<string>) {{"
        );
        out.push_str("    this.#baseUrl = baseUrl;\n");
        out.push_str("    this.#input = input;\n");
        out.push_str("    this.#authHeaders = authHeaders;\n");
        out.push_str("    this.#authQuery = authQuery;\n");
        out.push_str("  }\n\n");
        let _ = write!(
            out,
            "  request(): Result<RequestParts, RequestError> {{\n    return encode{prefix}(this.#baseUrl, this.#input, this.#authHeaders, this.#authQuery);\n  }}\n\n"
        );
    } else {
        out.push_str(
            "  constructor(baseUrl: string, authHeaders?: Record<string, string>, authQuery?: ReadonlyArray<string>) {\n",
        );
        out.push_str("    this.#baseUrl = baseUrl;\n");
        out.push_str("    this.#authHeaders = authHeaders;\n");
        out.push_str("    this.#authQuery = authQuery;\n");
        out.push_str("  }\n\n");
        let _ = write!(
            out,
            "  request(): Result<RequestParts, RequestError> {{\n    return encode{prefix}(this.#baseUrl, this.#authHeaders, this.#authQuery);\n  }}\n\n"
        );
    }

    let _ = writeln!(
        out,
        "  decode(response: ResponseParts): Result<{response_name}, ResponseDecodeError> {{\n    return decode{prefix}Response(response);\n  }}"
    );
    out.push_str("}\n");
    out
}

fn expr_uses_zod(ty: &TsType) -> bool {
    match ty {
        TsType::Named(_) => false,
        TsType::Nullable(inner) => expr_uses_zod(inner),
        _ => true,
    }
}

fn http_method_upper(method: HttpMethod) -> &'static str {
    match method {
        HttpMethod::Get => "GET",
        HttpMethod::Post => "POST",
        HttpMethod::Put => "PUT",
        HttpMethod::Patch => "PATCH",
        HttpMethod::Delete => "DELETE",
        HttpMethod::Head => "HEAD",
        HttpMethod::Options => "OPTIONS",
        HttpMethod::Trace => "TRACE",
    }
}
