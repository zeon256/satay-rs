//! Rendering of `OpenAPI` tag group files (`groups/<group>.ts`).

use std::fmt::Write;

use crate::ImportExtension;
use crate::model::{Api, ApiGroup};
use crate::render::operation::{has_input, has_required_input};
use crate::render::{relative_specifier, render_jsdoc};

/// Renders one `groups/<group>.ts` module.
pub(crate) fn render_group_file(api: &Api, group: &ApiGroup, ext: ImportExtension) -> String {
    let mut out = String::new();

    for group_op in &group.operations {
        let op = &api.operations[group_op.operation_index];
        let import_path = relative_specifier(&format!("../operations/{}", op.fn_name), ext);
        let _ = writeln!(out, "import {{ {} }} from {import_path};", op.action_name);
        if has_input(op) {
            let _ = writeln!(
                out,
                "import type {{ {} }} from {import_path};",
                op.input_name
            );
        }
    }

    out.push('\n');
    out.push_str(&render_jsdoc(group.description.as_deref()));
    let _ = writeln!(out, "export class {} {{", group.class_name);
    out.push_str("  readonly #baseUrl: string;\n");
    out.push_str("  readonly #authHeaders: Record<string, string> | undefined;\n");
    out.push_str("  readonly #authQuery: ReadonlyArray<string> | undefined;\n\n");
    out.push_str(
        "  constructor(baseUrl: string, authHeaders?: Record<string, string>, authQuery?: ReadonlyArray<string>) {\n",
    );
    out.push_str("    this.#baseUrl = baseUrl;\n");
    out.push_str("    this.#authHeaders = authHeaders;\n");
    out.push_str("    this.#authQuery = authQuery;\n");
    out.push_str("  }\n");

    for group_op in &group.operations {
        let op = &api.operations[group_op.operation_index];
        out.push('\n');
        out.push_str(&render_jsdoc(op.description.as_deref()));
        if !has_input(op) {
            let _ = writeln!(
                out,
                "  {}(): {} {{\n    return new {}(this.#baseUrl, this.#authHeaders, this.#authQuery);\n  }}",
                group_op.method_name, op.action_name, op.action_name
            );
        } else if has_required_input(op) {
            let _ = writeln!(
                out,
                "  {}(input: {}): {} {{\n    return new {}(this.#baseUrl, input, this.#authHeaders, this.#authQuery);\n  }}",
                group_op.method_name, op.input_name, op.action_name, op.action_name
            );
        } else {
            let _ = writeln!(
                out,
                "  {}(input: {} = {{}}): {} {{\n    return new {}(this.#baseUrl, input, this.#authHeaders, this.#authQuery);\n  }}",
                group_op.method_name, op.input_name, op.action_name, op.action_name
            );
        }
    }

    out.push_str("}\n");
    out
}
