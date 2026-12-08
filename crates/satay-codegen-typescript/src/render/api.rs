//! Rendering of the root `api.ts` module (`SERVER_URL` and `Api` builder).

use std::fmt::Write;

use crate::model::{Api, ApiKeyLocation};
use crate::render::{render_jsdoc, ts_prop_key, ts_string};

/// Renders `api.ts`.
pub(crate) fn render_api_file(api: &Api) -> String {
    let mut out = String::new();

    render_api_imports(api, &mut out);
    out.push('\n');

    if let Some(url) = &api.server_url {
        let _ = write!(out, "export const SERVER_URL = {};\n\n", ts_string(url));
    }

    render_api_options_interface(api, &mut out);

    // Api class
    out.push_str("export class Api {\n");
    out.push_str("  readonly #baseUrl: string;\n");
    for scheme in &api.security_schemes {
        let _ = writeln!(out, "  readonly #{}: string | undefined;", scheme.ts_name);
    }
    out.push_str("  readonly #authHeaders: Record<string, string> | undefined;\n");
    out.push_str("  readonly #authQuery: readonly string[] | undefined;\n");
    for group in &api.groups {
        let _ = writeln!(
            out,
            "  #group_{}: {} | undefined;",
            group.ts_name, group.class_name
        );
    }
    out.push('\n');

    render_api_constructor(api, &mut out);
    render_api_methods(api, &mut out);

    out.push_str("}\n");
    out
}

fn render_api_imports(api: &Api, out: &mut String) {
    let has_header_auth = api
        .security_schemes
        .iter()
        .any(|s| s.location == ApiKeyLocation::Header);
    let has_query_auth = api
        .security_schemes
        .iter()
        .any(|s| s.location == ApiKeyLocation::Query);

    let mut rt_imports = vec![];
    if has_header_auth {
        rt_imports.push("setHeader");
    }
    if has_query_auth {
        rt_imports.push("appendQueryPair");
    }
    if !rt_imports.is_empty() {
        let _ = writeln!(
            out,
            "import {{ {} }} from \"./runtime\";",
            rt_imports.join(", ")
        );
    }

    for group in &api.groups {
        let _ = writeln!(
            out,
            "import {{ {} }} from {};",
            group.class_name,
            ts_string(&format!("./groups/{}", group.ts_name))
        );
    }
}

fn render_api_options_interface(api: &Api, out: &mut String) {
    out.push_str("export interface ApiOptions {\n");
    if api.server_url.is_some() {
        out.push_str("  baseUrl?: string;\n");
    } else {
        out.push_str("  baseUrl: string;\n");
    }
    for scheme in &api.security_schemes {
        out.push_str(&render_jsdoc(scheme.description.as_deref()));
        let _ = writeln!(
            out,
            "  {}?: string | undefined;",
            ts_prop_key(&scheme.ts_name)
        );
    }
    out.push_str("}\n\n");
}

fn render_api_constructor(api: &Api, out: &mut String) {
    if api.server_url.is_some() {
        out.push_str("  constructor(options: ApiOptions = {}) {\n");
        out.push_str("    this.#baseUrl = options.baseUrl ?? SERVER_URL;\n");
    } else {
        out.push_str("  constructor(options: ApiOptions) {\n");
        out.push_str("    this.#baseUrl = options.baseUrl;\n");
    }
    for scheme in &api.security_schemes {
        let _ = writeln!(
            out,
            "    this.#{} = options.{} && options.{}.length > 0 ? options.{} : undefined;",
            scheme.ts_name, scheme.ts_name, scheme.ts_name, scheme.ts_name
        );
    }

    // Precompute cached auth headers once
    let header_schemes = api
        .security_schemes
        .iter()
        .filter(|s| s.location == ApiKeyLocation::Header)
        .collect::<Vec<_>>();
    if header_schemes.is_empty() {
        out.push_str("    this.#authHeaders = undefined;\n");
    } else {
        out.push_str("    const headers: Record<string, string> = {};\n");
        out.push_str("    let hasHeaders = false;\n");
        for scheme in header_schemes {
            let _ = writeln!(
                out,
                "    if (this.#{} !== undefined) {{\n      setHeader(headers, {}, this.#{});\n      hasHeaders = true;\n    }}",
                scheme.ts_name,
                ts_string(&scheme.wire_name),
                scheme.ts_name
            );
        }
        out.push_str("    this.#authHeaders = hasHeaders ? headers : undefined;\n");
    }

    // Precompute cached auth query once
    let query_schemes = api
        .security_schemes
        .iter()
        .filter(|s| s.location == ApiKeyLocation::Query)
        .collect::<Vec<_>>();
    if query_schemes.is_empty() {
        out.push_str("    this.#authQuery = undefined;\n");
    } else {
        out.push_str("    const queryPairs: string[] = [];\n");
        for scheme in query_schemes {
            let _ = writeln!(
                out,
                "    if (this.#{} !== undefined) {{\n      appendQueryPair(queryPairs, {}, this.#{});\n    }}",
                scheme.ts_name,
                ts_string(&scheme.wire_name),
                scheme.ts_name
            );
        }
        out.push_str("    this.#authQuery = queryPairs.length > 0 ? queryPairs : undefined;\n");
    }
    out.push_str("  }\n\n");
}

fn render_api_methods(api: &Api, out: &mut String) {
    // withBaseUrl (exactOptionalPropertyTypes-safe conditional spreads)
    out.push_str("  withBaseUrl(baseUrl: string): Api {\n");
    out.push_str("    return new Api({\n      baseUrl,\n");
    for scheme in &api.security_schemes {
        let _ = writeln!(
            out,
            "      ...(this.#{} !== undefined ? {{ {}: this.#{} }} : {{}}),",
            scheme.ts_name, scheme.ts_name, scheme.ts_name
        );
    }
    out.push_str("    });\n  }\n");

    // API-key setters (accept string | undefined; empty/undefined clears auth)
    for scheme in &api.security_schemes {
        out.push('\n');
        out.push_str(&render_jsdoc(scheme.description.as_deref()));
        let _ = writeln!(
            out,
            "  {}(value: string | undefined): Api {{\n    return new Api({{\n      baseUrl: this.#baseUrl,",
            scheme.setter_name
        );
        for other in &api.security_schemes {
            if other.ts_name == scheme.ts_name {
                let _ = writeln!(
                    out,
                    "      ...(value !== undefined && value.length > 0 ? {{ {}: value }} : {{}}),",
                    other.ts_name
                );
            } else {
                let _ = writeln!(
                    out,
                    "      ...(this.#{} !== undefined ? {{ {}: this.#{} }} : {{}}),",
                    other.ts_name, other.ts_name, other.ts_name
                );
            }
        }
        out.push_str("    });\n  }\n");
    }

    // Cached group getters
    for group in &api.groups {
        out.push('\n');
        out.push_str(&render_jsdoc(group.description.as_deref()));
        let _ = writeln!(
            out,
            "  get {}(): {} {{\n    return (this.#group_{} ??= new {}(this.#baseUrl, this.#authHeaders, this.#authQuery));\n  }}",
            group.ts_name, group.class_name, group.ts_name, group.class_name
        );
    }
}
