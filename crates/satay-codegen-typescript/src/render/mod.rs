//! TypeScript rendering via OXC AST parsing and codegen printing.

mod api;
mod group;
mod literals;
mod models;
mod operation;
mod runtime;

use std::fmt::Write;

use oxc_allocator::Allocator;
use oxc_codegen::{Codegen, CodegenOptions, CommentOptions, LegalComment};
use oxc_parser::Parser;
use oxc_span::SourceType;

use crate::error::Error;
use crate::ident;
use crate::model::Api;
use crate::render::operation::param_uses_schema_encode;
use crate::render::runtime::ClientRuntimeFeatures;
use crate::split::{SplitOptions, SplitOutput};
use crate::{GENERATED_HEADER, GenerateOptions, GeneratedFile};

fn runtime_features(api: &Api) -> ClientRuntimeFeatures {
    let has_projections = api
        .operations
        .iter()
        .any(|op| op.responses.iter().any(|r| r.projection.is_some()));
    let has_request_encoding = api.operations.iter().any(|op| {
        op.request_body.is_some()
            || op
                .parameters
                .iter()
                .any(|p| param_uses_schema_encode(&p.ty))
    });
    ClientRuntimeFeatures {
        has_projections,
        has_request_encoding,
    }
}

/// Renders all TypeScript files into a single directory layout.
pub(crate) fn render_api(
    api: &Api,
    _options: GenerateOptions,
) -> Result<Vec<GeneratedFile>, Error> {
    let mut files = vec![];
    let has_models = !api.components.is_empty();
    let features = runtime_features(api);

    if has_models {
        files.push(GeneratedFile {
            path: "models.ts".to_owned(),
            content: format_ts(&models::render_models_file(api, true))?,
        });
    }

    files.push(GeneratedFile {
        path: "runtime.ts".to_owned(),
        content: format_ts(&runtime::render_client_runtime(features))?,
    });

    files.push(GeneratedFile {
        path: "fetch.ts".to_owned(),
        content: format_ts(&runtime::render_fetch_adapter())?,
    });

    let models_import = if has_models { Some("../models") } else { None };
    for op in &api.operations {
        files.push(GeneratedFile {
            path: format!("operations/{}.ts", op.fn_name),
            content: format_ts(&operation::render_operation_file(
                op,
                models_import,
                "../runtime",
            ))?,
        });
    }

    for grp in &api.groups {
        files.push(GeneratedFile {
            path: format!("groups/{}.ts", grp.ts_name),
            content: format_ts(&group::render_group_file(api, grp))?,
        });
    }

    files.push(GeneratedFile {
        path: "api.ts".to_owned(),
        content: format_ts(&api::render_api_file(api))?,
    });

    files.push(GeneratedFile {
        path: "index.ts".to_owned(),
        content: format_ts(&render_root_index(api, features, has_models, None))?,
    });

    Ok(files)
}

/// Renders separate models and client directories.
pub(crate) fn render_split(api: &Api, options: &SplitOptions) -> Result<SplitOutput, Error> {
    let features = runtime_features(api);
    let models = vec![GeneratedFile {
        path: "index.ts".to_owned(),
        content: format_ts(&models::render_models_file(api, true))?,
    }];

    let mut client = vec![];
    client.push(GeneratedFile {
        path: "runtime.ts".to_owned(),
        content: format_ts(&runtime::render_client_runtime(features))?,
    });
    client.push(GeneratedFile {
        path: "fetch.ts".to_owned(),
        content: format_ts(&runtime::render_fetch_adapter())?,
    });

    let op_models_import = if api.components.is_empty() {
        None
    } else if let Some(rest) = options.models_import.strip_prefix("./") {
        Some(format!("../{rest}"))
    } else if options.models_import == "." {
        Some("..".to_owned())
    } else if options.models_import.starts_with("../") || options.models_import == ".." {
        Some(format!("../{}", options.models_import))
    } else {
        Some(options.models_import.clone())
    };
    for op in &api.operations {
        client.push(GeneratedFile {
            path: format!("operations/{}.ts", op.fn_name),
            content: format_ts(&operation::render_operation_file(
                op,
                op_models_import.as_deref(),
                "../runtime",
            ))?,
        });
    }

    for grp in &api.groups {
        client.push(GeneratedFile {
            path: format!("groups/{}.ts", grp.ts_name),
            content: format_ts(&group::render_group_file(api, grp))?,
        });
    }

    client.push(GeneratedFile {
        path: "api.ts".to_owned(),
        content: format_ts(&api::render_api_file(api))?,
    });

    client.push(GeneratedFile {
        path: "index.ts".to_owned(),
        content: format_ts(&render_root_index(
            api,
            features,
            !api.components.is_empty(),
            Some(&options.models_import),
        ))?,
    });

    Ok(SplitOutput { models, client })
}

fn render_root_index(
    api: &Api,
    features: ClientRuntimeFeatures,
    has_models: bool,
    split_models_import: Option<&str>,
) -> String {
    let mut out = String::new();

    // Public runtime exports only (keeps internal encoding/URL helpers out of root autocomplete).
    let mut rt_values = vec!["DecodeError", "InvalidJsonError", "InvalidUrlError"];
    if features.has_request_encoding {
        rt_values.push("EncodeError");
    }
    if features.has_projections {
        rt_values.push("ProjectionError");
    }
    rt_values.sort_unstable();
    let _ = writeln!(
        out,
        "export {{ {} }} from \"./runtime\";",
        rt_values.join(", ")
    );
    out.push_str(
        "export type { Action, ActionOkBody, ActionResponse, HttpMethod, RequestError, RequestParts, ResponseDecodeError, ResponseParts } from \"./runtime\";\n",
    );

    out.push_str("export * from \"./fetch\";\n");
    out.push_str("export * from \"./api\";\n");
    if has_models {
        let import_path = split_models_import.unwrap_or("./models");
        let _ = writeln!(out, "export * from {};", ts_string(import_path));
    }
    for grp in &api.groups {
        let _ = writeln!(
            out,
            "export {{ {} }} from {};",
            grp.class_name,
            ts_string(&format!("./groups/{}", grp.ts_name))
        );
    }
    for op in &api.operations {
        let mut op_types = vec![op.response_name.clone()];
        if operation::has_input(op) {
            op_types.push(op.input_name.clone());
        }
        op_types.sort();
        let path = ts_string(&format!("./operations/{}", op.fn_name));
        let _ = writeln!(out, "export {{ {} }} from {path};", op.action_name);
        let _ = writeln!(
            out,
            "export type {{ {} }} from {path};",
            op_types.join(", ")
        );
    }
    out
}

/// Validates generated TypeScript with `oxc_parser` and prints canonical code
/// via `oxc_codegen`, preserving `JSDoc` comments and prepending the generated header.
pub(crate) fn format_ts(raw: &str) -> Result<String, Error> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, raw, SourceType::ts()).parse();
    if parsed.fatal_error || !parsed.diagnostics.is_empty() {
        return Err(Error::Internal {
            message: format!(
                "generated invalid TypeScript (fatal_error={}): {:?}",
                parsed.fatal_error, parsed.diagnostics
            ),
        });
    }

    let options = CodegenOptions {
        comments: CommentOptions {
            normal: true,
            jsdoc: true,
            annotation: true,
            legal: LegalComment::Inline,
        },
        ..CodegenOptions::default()
    };

    let printed = Codegen::new()
        .with_options(options)
        .build(&parsed.program)
        .code;
    let printed = literals::normalize_literals(printed);

    Ok(format!("{GENERATED_HEADER}\n{printed}"))
}

/// Escapes a Rust string as a double-quoted TypeScript string literal.
pub(crate) fn ts_string(value: &str) -> String {
    serde_json::to_string(value).expect("string serialization never fails")
}

/// Escapes a Rust string as a TypeScript string expression, preferring a
/// `String.raw` template when the value contains backslashes and can be
/// written verbatim (no backtick, `${`, control character, or trailing odd
/// backslash), so regex sources read without doubled escapes.
pub(crate) fn ts_string_prefer_raw(value: &str) -> String {
    let trailing_backslashes = value.chars().rev().take_while(|&c| c == '\\').count();
    let raw_safe = value.contains('\\')
        && !value.contains('`')
        && !value.contains("${")
        && !value.chars().any(char::is_control)
        && !value.contains(['\u{2028}', '\u{2029}'])
        && trailing_backslashes % 2 == 0;
    if raw_safe {
        format!("String.raw`{value}`")
    } else {
        ts_string(value)
    }
}

/// Formats an interface/type property key, quoting it if it is `__proto__` or
/// not a valid JS identifier.
pub(crate) fn ts_prop_key(name: &str) -> String {
    if name != "__proto__" && ident::is_valid_property_ident(name) {
        name.to_owned()
    } else {
        ts_string(name)
    }
}

/// Formats a JS object literal property key, using computed `["__proto__"]` to
/// avoid Annex B prototype mutation.
pub(crate) fn ts_object_prop_key(name: &str) -> String {
    if name == "__proto__" {
        "[\"__proto__\"]".to_owned()
    } else {
        ts_prop_key(name)
    }
}

/// Formats property access on an expression (`obj.prop` or `obj["prop"]`).
pub(crate) fn ts_prop_access(obj: &str, prop: &str) -> String {
    if prop != "__proto__" && ident::is_valid_property_ident(prop) {
        format!("{obj}.{prop}")
    } else {
        format!("{obj}[{}]", ts_string(prop))
    }
}

/// Formats an optional `OpenAPI` description as a `JSDoc` comment block.
pub(crate) fn render_jsdoc(description: Option<&str>) -> String {
    let Some(desc) = description else {
        return String::new();
    };
    let trimmed = desc.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let escaped = trimmed.replace("*/", "*\\/");
    let raw_lines = escaped.lines().collect::<Vec<&str>>();
    let mut lines: Vec<&str> = Vec::with_capacity(raw_lines.len());
    for (idx, line) in raw_lines.iter().enumerate() {
        let is_blank = line.trim().is_empty();
        if is_blank {
            let prev_bullet = lines.last().is_some_and(|l| {
                l.trim_start().starts_with("- ") || l.trim_start().starts_with("* ")
            });
            let next_bullet = raw_lines.get(idx + 1).is_some_and(|l| {
                l.trim_start().starts_with("- ") || l.trim_start().starts_with("* ")
            });
            if prev_bullet && next_bullet {
                continue;
            }
        }
        lines.push(line);
    }
    if lines.len() == 1 {
        format!("/** {} */\n", lines[0])
    } else {
        let mut out = String::from("/**\n");
        for line in lines {
            if line.trim().is_empty() {
                out.push_str(" *\n");
            } else {
                let _ = writeln!(out, " * {line}");
            }
        }
        out.push_str(" */\n");
        out
    }
}

#[cfg(test)]
mod tests;
