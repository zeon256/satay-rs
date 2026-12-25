//! Rendering of Zod v4 schemas and inferred TypeScript types into `models.ts`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use satay_ir::{ArrayConstraints, NumericConstraints, StringConstraints};

use crate::ident;
use crate::model::{
    Api, Component, ComponentKind, DiscriminatedUnionModel, EnumModel, Field, FieldDecodePolicy,
    ObjectModel, ParsedIntegerKind, ParsedStringKind, RangeModel, TsType,
};
use crate::render::runtime::{ModelHelper, ModelHelperFlags, render_model_runtime_helpers};
use crate::render::{
    render_jsdoc, ts_object_prop_key, ts_prop_access, ts_prop_key, ts_string, ts_string_prefer_raw,
};

/// TypeScript type of free-form JSON dictionary values (`additionalProperties: true`).
///
/// Strict lint presets reject `Record<string, unknown>`, so dictionary values use
/// Zod's own JSON type (validated by `z.json()`); bare `{}` schemas stay `unknown`.
const JSON_VALUE_TYPE: &str = "z.core.util.JSONType";

/// Renders the complete `models.ts` file (single-file models output).
pub(crate) fn render_models_file(api: &Api, include_helpers: bool) -> String {
    if api.components.is_empty() {
        return "export {};\n".to_owned();
    }

    let ordered = topological_sort_components(&api.components);
    let transformed_components = compute_wire_transformed_components(&api.components);
    let mut helpers = ModelHelperFlags::default();
    let mut emitted_so_far: BTreeSet<String> = BTreeSet::new();
    let mut body = String::new();

    for comp in &ordered {
        let export_wire = !comp.recursive && transformed_components.contains(&comp.ts_name);
        body.push_str(&render_component(
            comp,
            &emitted_so_far,
            export_wire,
            &mut helpers,
        ));
        body.push('\n');
        emitted_so_far.insert(comp.ts_name.clone());
    }

    let mut out = String::new();
    out.push_str("import { z } from \"zod\";\n\n");
    if include_helpers {
        let helper_code = render_model_runtime_helpers(helpers);
        if !helper_code.is_empty() {
            out.push_str(&helper_code);
            out.push('\n');
        }
    }
    out.push_str(&body);
    out
}

/// Renders a Zod v4 schema expression for any [`TsType`] (also reused by operation files),
/// recording any inline codec helpers needed into `helpers`.
pub(crate) fn render_zod_expr_for_operation(ty: &TsType, helpers: &mut ModelHelperFlags) -> String {
    let empty = BTreeSet::new();
    render_zod_expr(ty, &empty, false, helpers)
}

/// Renders a TypeScript type expression for any [`TsType`] (also reused by operation files).
pub(crate) fn render_ts_type(ty: &TsType) -> String {
    render_ts_type_inner(ty, false)
}

fn render_ts_type_inner(ty: &TsType, optional_undefined: bool) -> String {
    match ty {
        TsType::String(_) => "string".to_owned(),
        TsType::StringConst(s) => ts_string(s),
        TsType::Integer(_) | TsType::Number(_) => "number".to_owned(),
        TsType::Boolean => "boolean".to_owned(),
        TsType::Null => "null".to_owned(),
        TsType::JsonValue => "unknown".to_owned(),
        TsType::Array { item, .. } => {
            format!("Array<{}>", render_ts_type_inner(item, optional_undefined))
        }
        TsType::Map(value) if **value == TsType::JsonValue => {
            format!("Record<string, {JSON_VALUE_TYPE}>")
        }
        TsType::Map(value) => format!(
            "Record<string, {}>",
            render_ts_type_inner(value, optional_undefined)
        ),
        TsType::InlineObject(obj) => render_object_ts_type(obj, optional_undefined),
        TsType::InlineEnum(e) => render_enum_ts_type(e),
        TsType::InlineUnion(branches) => branches
            .iter()
            .map(|b| render_ts_type_inner(b, optional_undefined))
            .collect::<Vec<_>>()
            .join(" | "),
        TsType::InlineDiscriminatedUnion(du) => render_discriminated_union_ts_type(du),
        TsType::ParsedString(kind) => match kind {
            ParsedStringKind::Integer(_) | ParsedStringKind::Number(_) => "number".to_owned(),
            ParsedStringKind::Bool | ParsedStringKind::MappedBool(_) => "boolean".to_owned(),
            ParsedStringKind::Date
            | ParsedStringKind::NaiveDatetime
            | ParsedStringKind::OffsetDatetime
            | ParsedStringKind::UnixTime => "Date".to_owned(),
            ParsedStringKind::Time | ParsedStringKind::Url(_) => "string".to_owned(),
            ParsedStringKind::Coordinates { target_ts_name, .. } => target_ts_name.clone(),
        },
        TsType::ParsedInteger(kind) => match kind {
            ParsedIntegerKind::Bool => "boolean".to_owned(),
            ParsedIntegerKind::UnixTime => "Date".to_owned(),
        },
        TsType::Range(_) => "{ min: number | null; max: number | null }".to_owned(),
        TsType::Named(name) => name.clone(),
        TsType::Nullable(inner) => {
            format!(
                "({} | null)",
                render_ts_type_inner(inner, optional_undefined)
            )
        }
    }
}

/// Collects all named component schema identifiers referenced by a [`TsType`].
pub(crate) fn collect_named_refs(ty: &TsType, out: &mut BTreeSet<String>) {
    match ty {
        TsType::Named(name) => {
            out.insert(name.clone());
        }
        TsType::Array { item, .. } | TsType::Map(item) | TsType::Nullable(item) => {
            collect_named_refs(item, out);
        }
        TsType::InlineObject(obj) => {
            for field in &obj.fields {
                collect_named_refs(&field.ty, out);
            }
        }
        TsType::InlineUnion(branches) => {
            for branch in branches {
                collect_named_refs(branch, out);
            }
        }
        TsType::InlineDiscriminatedUnion(du) => {
            for branch in &du.branches {
                out.insert(branch.target_ts_name.clone());
            }
        }
        TsType::ParsedString(ParsedStringKind::Coordinates { target_ts_name, .. }) => {
            out.insert(target_ts_name.clone());
        }
        _ => {}
    }
}

fn render_component(
    comp: &Component,
    emitted: &BTreeSet<String>,
    export_wire: bool,
    helpers: &mut ModelHelperFlags,
) -> String {
    let mut out = render_jsdoc(comp.description.as_deref());
    let name = &comp.ts_name;
    let schema_name = format!("{name}Schema");

    match &comp.kind {
        ComponentKind::Object(obj) => {
            render_object_component(
                &mut out,
                comp,
                obj,
                &schema_name,
                emitted,
                export_wire,
                helpers,
            );
        }
        ComponentKind::Enum(enum_model) => {
            render_enum_component(&mut out, name, &schema_name, enum_model);
        }
        ComponentKind::DiscriminatedUnion(du) => {
            let ts_type = render_discriminated_union_ts_type(du);
            let _ = writeln!(out, "export type {name} = {ts_type};");
            let expr = render_discriminated_union_zod(du, emitted, comp.recursive, helpers);
            let _ = writeln!(out, "export const {schema_name} = /*#__PURE__*/ {expr};");
            if export_wire {
                let _ = writeln!(
                    out,
                    "export type {name}Wire = z.input<typeof {schema_name}>;"
                );
            }
        }
        ComponentKind::Union(branches) => {
            render_union_component(
                &mut out,
                comp,
                branches,
                &schema_name,
                emitted,
                export_wire,
                helpers,
            );
        }
        ComponentKind::Range(range) => {
            helpers.enable(ModelHelper::Range);
            let expr = render_range_zod(range);
            let _ = writeln!(out, "export const {schema_name} = /*#__PURE__*/ {expr};");
            let _ = writeln!(out, "export type {name} = z.output<typeof {schema_name}>;");
            if export_wire {
                let _ = writeln!(
                    out,
                    "export type {name}Wire = z.input<typeof {schema_name}>;"
                );
            }
        }
        ComponentKind::Alias(ty) => {
            render_alias_component(
                &mut out,
                comp,
                ty,
                &schema_name,
                emitted,
                export_wire,
                helpers,
            );
        }
    }

    out
}

fn render_object_component(
    out: &mut String,
    comp: &Component,
    obj: &ObjectModel,
    schema_name: &str,
    emitted: &BTreeSet<String>,
    export_wire: bool,
    helpers: &mut ModelHelperFlags,
) {
    let name = &comp.ts_name;
    if comp.recursive {
        let _ = write!(
            out,
            "export interface {name} {}\n\n",
            render_object_ts_type(obj, true)
        );
        let expr = render_object_zod(obj, Some(name), emitted, true, helpers);
        let _ = writeln!(
            out,
            "export const {schema_name}: z.ZodType<{name}, unknown> = /*#__PURE__*/ {expr};"
        );
    } else if obj.needs_codec() {
        let _ = writeln!(
            out,
            "export interface {name} {}",
            render_object_ts_type(obj, false)
        );
        let expr = render_object_zod(obj, Some(name), emitted, false, helpers);
        let _ = writeln!(out, "export const {schema_name} = /*#__PURE__*/ {expr};");
        if export_wire {
            let _ = writeln!(
                out,
                "export type {name}Wire = z.input<typeof {schema_name}>;"
            );
        }
    } else {
        let expr = render_object_zod(obj, None, emitted, false, helpers);
        let _ = writeln!(out, "export const {schema_name} = /*#__PURE__*/ {expr};");
        let _ = writeln!(out, "export type {name} = z.output<typeof {schema_name}>;");
        if export_wire {
            let _ = writeln!(
                out,
                "export type {name}Wire = z.input<typeof {schema_name}>;"
            );
        }
    }
}

fn render_enum_component(out: &mut String, name: &str, schema_name: &str, enum_model: &EnumModel) {
    if enum_model.open {
        let ts_union = render_enum_ts_type(enum_model);
        let _ = writeln!(out, "export type {name} = {ts_union};");
        let _ = writeln!(
            out,
            "export const {schema_name} = /*#__PURE__*/ z.codec(z.string(), z.custom<{name}>((v) => typeof v === \"string\"), {{ decode: (s) => s, encode: (s) => s }});"
        );
    } else {
        let expr = render_closed_enum_zod(&enum_model.values);
        let _ = writeln!(out, "export const {schema_name} = /*#__PURE__*/ {expr};");
        let _ = writeln!(out, "export type {name} = z.output<typeof {schema_name}>;");
    }
}

fn render_union_component(
    out: &mut String,
    comp: &Component,
    branches: &[TsType],
    schema_name: &str,
    emitted: &BTreeSet<String>,
    export_wire: bool,
    helpers: &mut ModelHelperFlags,
) {
    let name = &comp.ts_name;
    if comp.recursive {
        let ts_type = branches
            .iter()
            .map(|b| render_ts_type_inner(b, true))
            .collect::<Vec<_>>()
            .join(" | ");
        let _ = writeln!(out, "export type {name} = {ts_type};");
        let expr = render_union_zod(branches, emitted, true, helpers);
        let _ = writeln!(
            out,
            "export const {schema_name}: z.ZodType<{name}, unknown> = /*#__PURE__*/ {expr};"
        );
    } else {
        let expr = render_union_zod(branches, emitted, false, helpers);
        let _ = writeln!(out, "export const {schema_name} = /*#__PURE__*/ {expr};");
        let _ = writeln!(out, "export type {name} = z.output<typeof {schema_name}>;");
        if export_wire {
            let _ = writeln!(
                out,
                "export type {name}Wire = z.input<typeof {schema_name}>;"
            );
        }
    }
}

fn render_alias_component(
    out: &mut String,
    comp: &Component,
    ty: &TsType,
    schema_name: &str,
    emitted: &BTreeSet<String>,
    export_wire: bool,
    helpers: &mut ModelHelperFlags,
) {
    let name = &comp.ts_name;
    if comp.recursive {
        let ts_type = render_ts_type_inner(ty, true);
        let _ = writeln!(out, "export type {name} = {ts_type};");
        let expr = render_zod_expr(ty, emitted, true, helpers);
        let pure_prefix = pure_prefix_for_expr(&expr);
        let _ = writeln!(
            out,
            "export const {schema_name}: z.ZodType<{name}, unknown> = {pure_prefix}{expr};"
        );
    } else {
        let expr = render_zod_expr(ty, emitted, false, helpers);
        let pure_prefix = pure_prefix_for_expr(&expr);
        let _ = writeln!(out, "export const {schema_name} = {pure_prefix}{expr};");
        let _ = writeln!(out, "export type {name} = z.output<typeof {schema_name}>;");
        if export_wire {
            let _ = writeln!(
                out,
                "export type {name}Wire = z.input<typeof {schema_name}>;"
            );
        }
    }
}

fn pure_prefix_for_expr(expr: &str) -> &'static str {
    if !ident::is_valid_property_ident(expr) && expr.contains('(') {
        "/*#__PURE__*/ "
    } else {
        ""
    }
}

fn render_object_zod(
    obj: &ObjectModel,
    named_interface: Option<&str>,
    emitted: &BTreeSet<String>,
    allow_lazy: bool,
    helpers: &mut ModelHelperFlags,
) -> String {
    if !obj.needs_codec() {
        let mut fields_str = String::new();
        for field in &obj.fields {
            let doc = render_jsdoc(field.description.as_deref());
            let schema_expr = render_field_zod(field, emitted, allow_lazy, helpers);
            let _ = writeln!(
                fields_str,
                "{doc}{}: {schema_expr},",
                ts_object_prop_key(&field.ts_name)
            );
        }
        return format!("z.object({{\n{fields_str}}})");
    }

    helpers.enable(ModelHelper::IsRecord);
    let mut wire_fields = String::new();
    let mut decode_entries = String::new();
    let mut encode_entries = String::new();

    for field in &obj.fields {
        let schema_expr = render_field_zod(field, emitted, allow_lazy, helpers);
        let _ = writeln!(
            wire_fields,
            "{}: {schema_expr},",
            ts_object_prop_key(&field.wire_name)
        );

        let wire_read = ts_prop_access("w", &field.wire_name);
        let domain_read = ts_prop_access("m", &field.ts_name);
        let domain_key = ts_object_prop_key(&field.ts_name);
        let wire_key = ts_object_prop_key(&field.wire_name);

        if field.required {
            let _ = writeln!(decode_entries, "{domain_key}: {wire_read},");
            let _ = writeln!(encode_entries, "{wire_key}: {domain_read},");
        } else {
            let _ = writeln!(
                decode_entries,
                "...({wire_read} !== undefined ? {{ {domain_key}: {wire_read} }} : null),"
            );
            let _ = writeln!(
                encode_entries,
                "...({domain_read} !== undefined ? {{ {wire_key}: {domain_read} }} : null),"
            );
        }
    }

    let domain_ts_type = match named_interface {
        Some(name) => name.to_owned(),
        None => render_object_ts_type(obj, allow_lazy),
    };
    format!(
        "z.codec(\n  z.object({{\n{wire_fields}  }}),\n  z.custom<{domain_ts_type}>(__isRecord, {{ message: \"Expected object\" }}),\n  {{\n    decode: (w) => ({{\n{decode_entries}    }}),\n    encode: (m) => ({{\n{encode_entries}    }}),\n  }},\n)"
    )
}

fn render_field_zod(
    field: &Field,
    emitted: &BTreeSet<String>,
    allow_lazy: bool,
    helpers: &mut ModelHelperFlags,
) -> String {
    let ty = match (&field.decoding, &field.ty) {
        // `__noneIf` maps `null` itself and needs an inner schema with string input.
        (FieldDecodePolicy::SentinelAsNull(_), TsType::Nullable(inner)) => inner.as_ref(),
        (_, ty) => ty,
    };
    let base = render_zod_expr(ty, emitted, allow_lazy, helpers);
    let with_policy = match &field.decoding {
        FieldDecodePolicy::PropagateError => base,
        FieldDecodePolicy::ErrorAsNull => {
            helpers.enable(ModelHelper::TreatErrorAsNull);
            format!("__treatErrorAsNull({base})")
        }
        FieldDecodePolicy::SentinelAsNull(sentinels) => {
            helpers.enable(ModelHelper::NoneIf);
            let list = sentinels
                .iter()
                .map(|s| ts_string(s))
                .collect::<Vec<_>>()
                .join(", ");
            format!("__noneIf([{list}], {base})")
        }
    };
    if field.required {
        with_policy
    } else {
        format!("{with_policy}.optional()")
    }
}

fn render_object_ts_type(obj: &ObjectModel, optional_undefined: bool) -> String {
    let mut out = String::from("{\n");
    for field in &obj.fields {
        let doc = render_jsdoc(field.description.as_deref());
        out.push_str(&doc);
        let base_ty = render_ts_type_inner(&field.ty, optional_undefined);
        let mut full_ty = match &field.decoding {
            FieldDecodePolicy::PropagateError => base_ty,
            FieldDecodePolicy::ErrorAsNull | FieldDecodePolicy::SentinelAsNull(_) => {
                if matches!(field.ty, TsType::Nullable(_)) {
                    base_ty
                } else {
                    format!("{base_ty} | null")
                }
            }
        };
        let opt = if field.required {
            ""
        } else {
            if optional_undefined {
                full_ty.push_str(" | undefined");
            }
            "?"
        };
        let _ = writeln!(out, "  {}{opt}: {full_ty};", ts_prop_key(&field.ts_name));
    }
    out.push('}');
    out
}

fn render_enum_ts_type(enum_model: &EnumModel) -> String {
    let literals = enum_model
        .values
        .iter()
        .map(|v| ts_string(v))
        .collect::<Vec<_>>()
        .join(" | ");
    if enum_model.open {
        format!("{literals} | (string & {{}})")
    } else {
        literals
    }
}

fn render_closed_enum_zod(values: &[String]) -> String {
    if values.len() == 1 {
        return format!("z.literal({})", ts_string(&values[0]));
    }
    let items = values
        .iter()
        .map(|v| ts_string(v))
        .collect::<Vec<_>>()
        .join(", ");
    format!("z.enum([{items}])")
}

fn render_discriminated_union_ts_type(du: &DiscriminatedUnionModel) -> String {
    du.branches
        .iter()
        .map(|branch| {
            if branch.embedded {
                branch.target_ts_name.clone()
            } else {
                format!(
                    "({{ {}: {} }} & {})",
                    ts_prop_key(&du.ts_property),
                    ts_string(&branch.tag_value),
                    branch.target_ts_name
                )
            }
        })
        .collect::<Vec<_>>()
        .join(" | ")
}

fn render_discriminated_union_zod(
    du: &DiscriminatedUnionModel,
    emitted: &BTreeSet<String>,
    allow_lazy: bool,
    helpers: &mut ModelHelperFlags,
) -> String {
    helpers.enable(ModelHelper::IsRecord);
    helpers.enable(ModelHelper::WithTag);
    // A `switch` on the domain tag narrows `value` to the case's branch only when
    // every branch types the tag as its literal; a `string`- or enum-typed
    // embedded tag stays in every case, so those unions encode untyped.
    let typed_encode = du.branches.iter().all(|branch| branch.literal_tag);
    if !typed_encode {
        helpers.enable(ModelHelper::EncodeBranch);
    }
    let domain_type = render_discriminated_union_ts_type(du);
    let wire_prop = ts_string(&du.wire_property);
    let ts_prop_key_str = ts_object_prop_key(&du.ts_property);
    let ts_prop_read = ts_prop_access("value", &du.ts_property);
    let unexpected_message = format!("unexpected discriminator value for {}", du.wire_property);
    let unexpected_value_prefix = ts_string(&format!("{unexpected_message}: "));
    let unexpected_message = ts_string(&unexpected_message);

    let mut decode_cases = String::new();
    let mut encode_cases = String::new();

    for branch in &du.branches {
        let tag = ts_string(&branch.tag_value);
        let schema_ref = if allow_lazy && !emitted.contains(&branch.target_ts_name) {
            format!("z.lazy(() => {}Schema)", branch.target_ts_name)
        } else {
            format!("{}Schema", branch.target_ts_name)
        };
        // Non-embedded branches do not carry the tag, so decoding adds the domain tag.
        let decoded = if branch.embedded {
            "parsed.data".to_owned()
        } else {
            format!("{{ {ts_prop_key_str}: {tag} as const, ...parsed.data }}")
        };

        let _ = write!(
            decode_cases,
            r#"case {tag}: {{
  const parsed = {schema_ref}.safeParse(raw);
  if (!parsed.success) {{
    for (const issue of parsed.error.issues) {{
      ctx.issues.push({{ code: "custom", message: issue.message, path: issue.path, input: raw }});
    }}
    return z.NEVER;
  }}
  return {decoded};
}}
"#
        );
        let encode_call = if typed_encode {
            format!("{schema_ref}.safeEncode(value)")
        } else {
            format!("__encodeBranch({schema_ref}, value)")
        };
        let _ = write!(
            encode_cases,
            r#"case {tag}: {{
  const encoded = {encode_call};
  if (!encoded.success) {{
    for (const issue of encoded.error.issues) {{
      ctx.issues.push({{ code: "custom", message: issue.message, path: issue.path, input: value }});
    }}
    return z.NEVER;
  }}
  return __withTag(encoded.data, {wire_prop}, {tag});
}}
"#
        );
    }

    format!(
        r#"z.codec(
  z.record(z.string(), z.unknown()),
  z.custom<{domain_type}>(__isRecord, {{ message: "Expected object" }}),
  {{
    decode: (raw, ctx) => {{
      const tag = raw[{wire_prop}];
      switch (tag) {{
        {decode_cases}
        default:
          ctx.issues.push({{
            code: "custom",
            message: {unexpected_value_prefix} + String(tag),
            input: raw,
          }});
          return z.NEVER;
      }}
    }},
    encode: (value, ctx) => {{
      switch ({ts_prop_read}) {{
        {encode_cases}
        default:
          ctx.issues.push({{
            code: "custom",
            message: {unexpected_message},
            input: value,
          }});
          return z.NEVER;
      }}
    }},
  }},
)"#
    )
}

fn render_union_zod(
    branches: &[TsType],
    emitted: &BTreeSet<String>,
    allow_lazy: bool,
    helpers: &mut ModelHelperFlags,
) -> String {
    let items = branches
        .iter()
        .map(|b| render_zod_expr(b, emitted, allow_lazy, helpers))
        .collect::<Vec<_>>()
        .join(", ");
    format!("z.union([{items}])")
}

fn render_zod_expr(
    ty: &TsType,
    emitted: &BTreeSet<String>,
    allow_lazy: bool,
    helpers: &mut ModelHelperFlags,
) -> String {
    match ty {
        TsType::String(c) => render_string_zod("z.string()", c),
        TsType::StringConst(s) => format!("z.literal({})", ts_string(s)),
        TsType::Integer(c) => render_numeric_zod("z.number().int()", c),
        TsType::Number(c) => render_numeric_zod("z.number()", c),
        TsType::Boolean => "z.boolean()".to_owned(),
        TsType::Null => "z.null()".to_owned(),
        TsType::JsonValue => "z.unknown()".to_owned(),
        TsType::Array { item, constraints } => {
            let inner = render_zod_expr(item, emitted, allow_lazy, helpers);
            render_array_zod(&inner, constraints)
        }
        TsType::Map(value) if **value == TsType::JsonValue => {
            "z.record(z.string(), z.json())".to_owned()
        }
        TsType::Map(value) => {
            let inner = render_zod_expr(value, emitted, allow_lazy, helpers);
            format!("z.record(z.string(), {inner})")
        }
        TsType::InlineObject(obj) => render_object_zod(obj, None, emitted, allow_lazy, helpers),
        TsType::InlineEnum(e) => {
            if e.open {
                let ts = render_enum_ts_type(e);
                format!(
                    "z.codec(z.string(), z.custom<{ts}>((v) => typeof v === \"string\"), {{ decode: (s) => s, encode: (s) => s }})"
                )
            } else {
                render_closed_enum_zod(&e.values)
            }
        }
        TsType::InlineUnion(branches) => render_union_zod(branches, emitted, allow_lazy, helpers),
        TsType::InlineDiscriminatedUnion(du) => {
            render_discriminated_union_zod(du, emitted, allow_lazy, helpers)
        }
        TsType::ParsedString(kind) => render_parsed_string_zod(kind, emitted, allow_lazy, helpers),
        TsType::ParsedInteger(kind) => match kind {
            ParsedIntegerKind::Bool => {
                helpers.enable(ModelHelper::IntToBool);
                "__intToBool".to_owned()
            }
            ParsedIntegerKind::UnixTime => {
                helpers.enable(ModelHelper::UnixTimeNumber);
                "__unixTimeNumberToDate".to_owned()
            }
        },
        TsType::Range(range) => {
            helpers.enable(ModelHelper::Range);
            render_range_zod(range)
        }
        TsType::Named(name) => {
            if allow_lazy && !emitted.contains(name) {
                format!("z.lazy(() => {name}Schema)")
            } else {
                format!("{name}Schema")
            }
        }
        TsType::Nullable(inner) => {
            let expr = render_zod_expr(inner, emitted, allow_lazy, helpers);
            format!("{expr}.nullable()")
        }
    }
}

fn render_string_zod(base: &str, c: &StringConstraints) -> String {
    let mut expr = base.to_owned();
    if let Some(min) = c.min_length {
        let _ = write!(expr, ".min({min})");
    }
    if let Some(max) = c.max_length {
        let _ = write!(expr, ".max({max})");
    }
    if let Some(pattern) = &c.pattern {
        let _ = write!(
            expr,
            ".regex(new RegExp({}))",
            ts_string_prefer_raw(pattern)
        );
    }
    expr
}

fn render_numeric_zod(base: &str, c: &NumericConstraints) -> String {
    let mut expr = base.to_owned();
    if let Some(min) = &c.minimum {
        if min.exclusive {
            let _ = write!(expr, ".gt({})", min.value);
        } else {
            let _ = write!(expr, ".min({})", min.value);
        }
    }
    if let Some(max) = &c.maximum {
        if max.exclusive {
            let _ = write!(expr, ".lt({})", max.value);
        } else {
            let _ = write!(expr, ".max({})", max.value);
        }
    }
    expr
}

fn render_array_zod(item_expr: &str, c: &ArrayConstraints) -> String {
    let mut expr = format!("z.array({item_expr})");
    if let Some(min) = c.min_items {
        let _ = write!(expr, ".min({min})");
    }
    if let Some(max) = c.max_items {
        let _ = write!(expr, ".max({max})");
    }
    expr
}

fn render_parsed_string_zod(
    kind: &ParsedStringKind,
    emitted: &BTreeSet<String>,
    allow_lazy: bool,
    helpers: &mut ModelHelperFlags,
) -> String {
    match kind {
        ParsedStringKind::Integer(_) => {
            helpers.enable(ModelHelper::StringToInt);
            "__stringToInt".to_owned()
        }
        ParsedStringKind::Number(_) => {
            helpers.enable(ModelHelper::StringToNumber);
            "__stringToNumber".to_owned()
        }
        ParsedStringKind::Bool => {
            helpers.enable(ModelHelper::StringToBool);
            "__stringToBool".to_owned()
        }
        ParsedStringKind::MappedBool(mapping) => {
            helpers.enable(ModelHelper::MappedBool);
            let trues = mapping
                .true_values()
                .iter()
                .map(|v| ts_string(v))
                .collect::<Vec<_>>()
                .join(", ");
            let falses = mapping
                .false_values()
                .iter()
                .map(|v| ts_string(v))
                .collect::<Vec<_>>()
                .join(", ");
            match mapping.unknown_as() {
                Some(b) => format!("__mappedBool([{trues}], [{falses}], {b})"),
                None => format!("__mappedBool([{trues}], [{falses}])"),
            }
        }
        ParsedStringKind::Date => {
            helpers.enable(ModelHelper::IsoDate);
            "__isoDateToDate".to_owned()
        }
        ParsedStringKind::NaiveDatetime => {
            helpers.enable(ModelHelper::IsoNaiveDatetime);
            "__isoNaiveDatetimeToDate".to_owned()
        }
        ParsedStringKind::OffsetDatetime => {
            helpers.enable(ModelHelper::IsoOffsetDatetime);
            "__isoOffsetDatetimeToDate".to_owned()
        }
        ParsedStringKind::Time => "z.iso.time()".to_owned(),
        ParsedStringKind::Url(c) => render_string_zod("z.url()", c),
        ParsedStringKind::UnixTime => {
            helpers.enable(ModelHelper::StringToInt);
            helpers.enable(ModelHelper::UnixTimeString);
            "__unixTimeStringToDate".to_owned()
        }
        ParsedStringKind::Coordinates {
            target_ts_name,
            wire_fields,
            ts_fields,
            delimiter,
        } => {
            helpers.enable(ModelHelper::Coordinates);
            // IR targets may reference their user (YAML specs cannot), so a recursive
            // target that is not emitted yet is referenced lazily.
            let target_schema = if allow_lazy && !emitted.contains(target_ts_name) {
                format!("z.lazy(() => {target_ts_name}Schema)")
            } else {
                format!("{target_ts_name}Schema")
            };
            format!(
                "__coordinatesCodec({target_schema}, {}, {}, (v) => [{}, {}], {})",
                ts_string(&wire_fields[0]),
                ts_string(&wire_fields[1]),
                ts_prop_access("v", &ts_fields[0]),
                ts_prop_access("v", &ts_fields[1]),
                ts_string(delimiter)
            )
        }
    }
}

fn render_range_zod(range: &RangeModel) -> String {
    let base = if range.integer {
        "z.number().int()"
    } else {
        "z.number()"
    };
    let bound_schema = render_numeric_zod(base, &range.bounds);
    format!("__rangeCodec({bound_schema}, {})", range.integer)
}

/// Topologically orders components so non-cyclic dependencies are declared
/// before their dependents, preserving declaration order when unconstrained.
fn topological_sort_components(components: &[Component]) -> Vec<&Component> {
    let by_name = components
        .iter()
        .enumerate()
        .map(|(idx, c)| (c.ts_name.as_str(), idx))
        .collect::<BTreeMap<&str, usize>>();

    let mut visited = vec![false; components.len()];
    let mut order = Vec::with_capacity(components.len());

    for idx in 0..components.len() {
        visit_component_deps(idx, components, &by_name, &mut visited, &mut order);
    }

    order.into_iter().map(|idx| &components[idx]).collect()
}

fn visit_component_deps(
    idx: usize,
    components: &[Component],
    by_name: &BTreeMap<&str, usize>,
    visited: &mut [bool],
    order: &mut Vec<usize>,
) {
    if visited[idx] {
        return;
    }
    visited[idx] = true;

    let mut deps = BTreeSet::new();
    collect_component_deps(&components[idx].kind, &mut deps);
    for dep_name in deps {
        if let Some(&dep_idx) = by_name.get(dep_name.as_str())
            && !visited[dep_idx]
        {
            visit_component_deps(dep_idx, components, by_name, visited, order);
        }
    }

    order.push(idx);
}

fn collect_component_deps(kind: &ComponentKind, out: &mut BTreeSet<String>) {
    match kind {
        ComponentKind::Object(obj) => {
            for field in &obj.fields {
                collect_named_refs(&field.ty, out);
            }
        }
        ComponentKind::DiscriminatedUnion(du) => {
            for branch in &du.branches {
                out.insert(branch.target_ts_name.clone());
            }
        }
        ComponentKind::Union(branches) => {
            for branch in branches {
                collect_named_refs(branch, out);
            }
        }
        ComponentKind::Alias(ty) => collect_named_refs(ty, out),
        ComponentKind::Enum(_) | ComponentKind::Range(_) => {}
    }
}

/// Computes the set of component names whose wire representation (`z.input`)
/// differs from their domain representation (`z.output`), including transitively
/// through referenced components.
fn compute_wire_transformed_components(components: &[Component]) -> BTreeSet<String> {
    let mut transformed = BTreeSet::new();
    loop {
        let before = transformed.len();
        for comp in components {
            if transformed.contains(&comp.ts_name) {
                continue;
            }
            let has_transform = match &comp.kind {
                ComponentKind::Object(obj) => object_has_wire_transform(obj, &transformed),
                ComponentKind::DiscriminatedUnion(_) | ComponentKind::Range(_) => true,
                ComponentKind::Enum(_) => false,
                ComponentKind::Union(branches) => branches
                    .iter()
                    .any(|b| ts_type_has_wire_transform(b, &transformed)),
                ComponentKind::Alias(ty) => ts_type_has_wire_transform(ty, &transformed),
            };
            if has_transform {
                transformed.insert(comp.ts_name.clone());
            }
        }
        if transformed.len() == before {
            break;
        }
    }
    transformed
}

fn object_has_wire_transform(obj: &ObjectModel, transformed: &BTreeSet<String>) -> bool {
    obj.needs_codec()
        || obj.fields.iter().any(|field| {
            !matches!(field.decoding, FieldDecodePolicy::PropagateError)
                || ts_type_has_wire_transform(&field.ty, transformed)
        })
}

fn ts_type_has_wire_transform(ty: &TsType, transformed: &BTreeSet<String>) -> bool {
    match ty {
        TsType::ParsedString(ParsedStringKind::Time | ParsedStringKind::Url(_)) => false,
        TsType::ParsedString(_)
        | TsType::ParsedInteger(_)
        | TsType::Range(_)
        | TsType::InlineDiscriminatedUnion(_) => true,
        TsType::Named(name) => transformed.contains(name),
        TsType::Array { item, .. } | TsType::Map(item) | TsType::Nullable(item) => {
            ts_type_has_wire_transform(item, transformed)
        }
        TsType::InlineObject(obj) => object_has_wire_transform(obj, transformed),
        TsType::InlineUnion(branches) => branches
            .iter()
            .any(|b| ts_type_has_wire_transform(b, transformed)),
        _ => false,
    }
}
