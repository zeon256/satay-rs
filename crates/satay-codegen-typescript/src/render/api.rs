//! Rendering of the root `api.ts` module (`SERVER_URL` and `Api` builder).

use std::borrow::Cow;
use std::fmt::Write;

use crate::ImportExtension;
use crate::model::{Api, BearerSource, CredentialTransport, SecurityScheme};
use crate::render::{relative_specifier, render_jsdoc, ts_prop_key, ts_string};

/// Renders `api.ts`.
pub(crate) fn render_api_file(api: &Api, ext: ImportExtension) -> String {
    let mut out = String::new();

    render_api_imports(api, ext, &mut out);
    out.push('\n');

    if let Some(url) = &api.server_url {
        let _ = write!(out, "export const SERVER_URL = {};\n\n", ts_string(url));
    }

    render_api_options_interface(api, &mut out);

    // Api class. Fields are emitted only when something reads them: the
    // cached auth headers/query only feed group getters, and the base URL
    // also feeds credential setters.
    out.push_str("export class Api {\n");
    if stores_base_url(api) {
        out.push_str("  readonly #baseUrl: string;\n");
    }
    for scheme in &api.security_schemes {
        let _ = writeln!(out, "  readonly #{}: string | undefined;", scheme.ts_name);
    }
    if !api.groups.is_empty() {
        out.push_str("  readonly #authHeaders: Record<string, string> | undefined;\n");
        out.push_str("  readonly #authQuery: ReadonlyArray<string> | undefined;\n");
    }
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

/// Doc-comment text for a credential option and its setter: the scheme description
/// plus, for bearer and cookie credentials, how the value is sent.
fn credential_doc(scheme: &SecurityScheme) -> Option<Cow<'_, str>> {
    let description = scheme.description.as_deref();
    let note = match &scheme.transport {
        CredentialTransport::Header(_) | CredentialTransport::Query(_) => {
            return description.map(Cow::Borrowed);
        }
        CredentialTransport::Bearer { source, format } => {
            let mut note = "Sent as `Authorization: Bearer <token>`; pass the raw token without the `Bearer ` prefix.".to_owned();
            if let Some(format) = format {
                let _ = write!(note, " Token format: {format}.");
            }
            match source {
                BearerSource::Http => {}
                BearerSource::OAuth2 => note.push_str(
                    " The client does not run OAuth 2.0 flows; pass an access token obtained elsewhere.",
                ),
                BearerSource::OpenIdConnect => note.push_str(
                    " The client does not run OpenID Connect discovery or login; pass an access token obtained elsewhere.",
                ),
            }
            note
        }
        CredentialTransport::Cookie(cookie) => format!(
            "Sent verbatim as the `{cookie}` cookie in the `Cookie` header. Browsers drop script-set `Cookie` headers; there, rely on the browser's cookie store (`credentials: \"include\"`) instead. A `Cookie` header passed to `send` replaces this one."
        ),
    };
    Some(Cow::Owned(match description {
        Some(description) if !description.trim().is_empty() => format!("{description}\n\n{note}"),
        _ => note,
    }))
}

/// Whether `Api` reads its base URL after construction (group getters or credential setters).
fn stores_base_url(api: &Api) -> bool {
    !api.groups.is_empty() || !api.security_schemes.is_empty()
}

fn render_api_imports(api: &Api, ext: ImportExtension, out: &mut String) {
    // Credentials are only encoded into cached auth headers/query when group getters use them.
    let has_groups = !api.groups.is_empty();
    let has_header_auth = has_groups
        && api.security_schemes.iter().any(|s| {
            matches!(
                s.transport,
                CredentialTransport::Header(_)
                    | CredentialTransport::Cookie(_)
                    | CredentialTransport::Bearer { .. }
            )
        });
    let has_query_auth = has_groups
        && api
            .security_schemes
            .iter()
            .any(|s| matches!(s.transport, CredentialTransport::Query(_)));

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
            "import {{ {} }} from {};",
            rt_imports.join(", "),
            relative_specifier("./runtime", ext)
        );
    }

    for group in &api.groups {
        let _ = writeln!(
            out,
            "import {{ {} }} from {};",
            group.class_name,
            relative_specifier(&format!("./groups/{}", group.ts_name), ext)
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
        out.push_str(&render_jsdoc(credential_doc(scheme).as_deref()));
        let _ = writeln!(
            out,
            "  {}?: string | undefined;",
            ts_prop_key(&scheme.ts_name)
        );
    }
    out.push_str("}\n\n");
}

fn render_api_constructor(api: &Api, out: &mut String) {
    let options = if stores_base_url(api) {
        "options"
    } else {
        "_options"
    };
    let default = if api.server_url.is_some() {
        " = {}"
    } else {
        ""
    };
    let _ = writeln!(out, "  constructor({options}: ApiOptions{default}) {{");
    if stores_base_url(api) {
        if api.server_url.is_some() {
            out.push_str("    this.#baseUrl = options.baseUrl ?? SERVER_URL;\n");
        } else {
            out.push_str("    this.#baseUrl = options.baseUrl;\n");
        }
    }
    for scheme in &api.security_schemes {
        let _ = writeln!(
            out,
            "    this.#{} = options.{} && options.{}.length > 0 ? options.{} : undefined;",
            scheme.ts_name, scheme.ts_name, scheme.ts_name, scheme.ts_name
        );
    }
    if api.groups.is_empty() {
        out.push_str("  }\n\n");
        return;
    }

    // Precompute cached auth headers once, in declaration order (later
    // schemes targeting the same header win). Cookie credentials are joined
    // into one `Cookie` header set after the other headers.
    let has_header_schemes = api
        .security_schemes
        .iter()
        .any(|s| !matches!(s.transport, CredentialTransport::Query(_)));
    if has_header_schemes {
        out.push_str("    const headers: Record<string, string> = {};\n");
        out.push_str("    let hasHeaders = false;\n");
        let has_cookies = api
            .security_schemes
            .iter()
            .any(|s| matches!(s.transport, CredentialTransport::Cookie(_)));
        if has_cookies {
            out.push_str("    const cookies: Array<string> = [];\n");
        }
        for scheme in &api.security_schemes {
            let field = &scheme.ts_name;
            let action = match &scheme.transport {
                CredentialTransport::Query(_) => continue,
                CredentialTransport::Header(header) => format!(
                    "setHeader(headers, {}, this.#{field});\n      hasHeaders = true;",
                    ts_string(header)
                ),
                CredentialTransport::Bearer { .. } => format!(
                    "setHeader(headers, \"Authorization\", `Bearer ${{this.#{field}}}`);\n      hasHeaders = true;"
                ),
                CredentialTransport::Cookie(cookie) => format!(
                    "cookies.push({} + this.#{field});",
                    ts_string(&format!("{cookie}="))
                ),
            };
            let _ = writeln!(
                out,
                "    if (this.#{field} !== undefined) {{\n      {action}\n    }}"
            );
        }
        if has_cookies {
            out.push_str("    if (cookies.length > 0) {\n      setHeader(headers, \"Cookie\", cookies.join(\"; \"));\n      hasHeaders = true;\n    }\n");
        }
        out.push_str("    this.#authHeaders = hasHeaders ? headers : undefined;\n");
    } else {
        out.push_str("    this.#authHeaders = undefined;\n");
    }

    // Precompute cached auth query once
    let mut query_schemes = api
        .security_schemes
        .iter()
        .filter_map(|s| match &s.transport {
            CredentialTransport::Query(wire_name) => Some((s, wire_name)),
            CredentialTransport::Header(_)
            | CredentialTransport::Cookie(_)
            | CredentialTransport::Bearer { .. } => None,
        })
        .peekable();
    if query_schemes.peek().is_none() {
        out.push_str("    this.#authQuery = undefined;\n");
    } else {
        out.push_str("    const queryPairs: Array<string> = [];\n");
        for (scheme, wire_name) in query_schemes {
            let _ = writeln!(
                out,
                "    if (this.#{} !== undefined) {{\n      appendQueryPair(queryPairs, {}, this.#{});\n    }}",
                scheme.ts_name,
                ts_string(wire_name),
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
            "      ...(this.#{} !== undefined ? {{ {}: this.#{} }} : null),",
            scheme.ts_name, scheme.ts_name, scheme.ts_name
        );
    }
    out.push_str("    });\n  }\n");

    // Credential setters (accept string | undefined; empty/undefined clears auth)
    for scheme in &api.security_schemes {
        out.push('\n');
        out.push_str(&render_jsdoc(credential_doc(scheme).as_deref()));
        let _ = writeln!(
            out,
            "  {}(value: string | undefined): Api {{\n    return new Api({{\n      baseUrl: this.#baseUrl,",
            scheme.setter_name
        );
        for other in &api.security_schemes {
            if other.ts_name == scheme.ts_name {
                let _ = writeln!(
                    out,
                    "      ...(value !== undefined && value.length > 0 ? {{ {}: value }} : null),",
                    other.ts_name
                );
            } else {
                let _ = writeln!(
                    out,
                    "      ...(this.#{} !== undefined ? {{ {}: this.#{} }} : null),",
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
