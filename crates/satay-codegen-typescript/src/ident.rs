//! TypeScript identifier normalization and collision avoidance.

use std::collections::BTreeSet;
use std::mem;

use heck::{ToLowerCamelCase, ToUpperCamelCase};

/// JavaScript/TypeScript reserved words that cannot be used as bare variable,
/// function, parameter, or class identifiers.
const RESERVED_WORDS: &[&str] = &[
    "abstract",
    "any",
    "arguments",
    "as",
    "asserts",
    "async",
    "await",
    "bigint",
    "boolean",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "constructor",
    "continue",
    "debugger",
    "declare",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "eval",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "from",
    "function",
    "get",
    "global",
    "if",
    "implements",
    "import",
    "in",
    "infer",
    "instanceof",
    "interface",
    "is",
    "keyof",
    "let",
    "module",
    "namespace",
    "never",
    "new",
    "null",
    "number",
    "object",
    "of",
    "override",
    "package",
    "private",
    "protected",
    "public",
    "readonly",
    "require",
    "return",
    "satisfies",
    "set",
    "static",
    "string",
    "super",
    "switch",
    "symbol",
    "this",
    "throw",
    "true",
    "try",
    "type",
    "typeof",
    "undefined",
    "unique",
    "unknown",
    "var",
    "void",
    "while",
    "with",
    "yield",
];

/// Converts an arbitrary name into a safe `PascalCase` TypeScript type identifier.
pub(crate) fn type_ident(raw: &str) -> String {
    let sanitized = sanitize_raw(raw);
    let mut candidate = sanitized.to_upper_camel_case();
    if candidate.is_empty() {
        "Item".clone_into(&mut candidate);
    }
    if candidate
        .chars()
        .next()
        .is_some_and(|ch| ch.is_ascii_digit())
    {
        candidate.insert(0, 'T');
    }
    if is_reserved_word(&candidate) || is_reserved_type_name(&candidate) {
        candidate.push_str("Model");
    }
    candidate
}

/// Converts an arbitrary name into a safe lowerCamelCase TypeScript identifier
/// suitable for variables, functions, methods, or operation names.
pub(crate) fn value_ident(raw: &str) -> String {
    let sanitized = sanitize_raw(raw);
    let mut candidate = sanitized.to_lower_camel_case();
    if candidate.is_empty() {
        "value".clone_into(&mut candidate);
    }
    if candidate
        .chars()
        .next()
        .is_some_and(|ch| ch.is_ascii_digit())
    {
        candidate.insert(0, '_');
    }
    if is_reserved_word(&candidate) {
        candidate.push('_');
    }
    candidate
}

/// Converts an `OpenAPI` property wire name into an auto-camelCase TypeScript
/// property name.
///
/// Object property names in TypeScript allow keywords (like `type` or `default`)
/// without escaping, so property names only need valid identifier characters
/// and leading-digit protection.
pub(crate) fn property_ident(raw: &str) -> String {
    let sanitized = sanitize_raw(raw);
    let mut candidate = sanitized.to_lower_camel_case();
    if candidate.is_empty() {
        "field".clone_into(&mut candidate);
    }
    if candidate
        .chars()
        .next()
        .is_some_and(|ch| ch.is_ascii_digit())
    {
        candidate.insert(0, '_');
    }
    candidate
}

/// Renders explicit `x-satay.identifier` kebab words into a TypeScript
/// camelCase property name.
pub(crate) fn property_ident_from_words(words: &[String]) -> String {
    let joined = words.join("-");
    property_ident(&joined)
}

/// Converts an `OpenAPI` tag name into a safe lowerCamelCase group property/file name.
pub(crate) fn group_ident(raw: &str) -> String {
    let ident = value_ident(raw);
    if ident.is_empty() {
        "group".to_owned()
    } else {
        ident
    }
}

/// Returns whether a string is a valid unquoted JS/TS identifier (allowing
/// reserved words as property names).
pub(crate) fn is_valid_property_ident(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_' || first == '$') {
        return false;
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '$')
}

/// Allocates a collision-free identifier by appending numeric suffixes if needed.
pub(crate) fn unique_ident(base: String, used: &mut BTreeSet<String>) -> String {
    if used.insert(base.clone()) {
        return base;
    }
    let mut suffix = 2usize;
    loop {
        let candidate = format!("{base}{suffix}");
        if used.insert(candidate.clone()) {
            return candidate;
        }
        suffix += 1;
    }
}

/// Allocates a collision-free identifier treating ASCII case variations as colliding
/// (for generated module filenames on case-insensitive filesystems).
pub(crate) fn unique_ident_case_insensitive(
    base: String,
    used_lower: &mut BTreeSet<String>,
) -> String {
    if used_lower.insert(base.to_ascii_lowercase()) {
        return base;
    }
    let mut suffix = 2usize;
    loop {
        let candidate = format!("{base}{suffix}");
        if used_lower.insert(candidate.to_ascii_lowercase()) {
            return candidate;
        }
        suffix += 1;
    }
}

/// Splits a camelCase identifier into lowercase words for prefix stripping.
pub(crate) fn split_camel_words(ident: &str) -> Vec<String> {
    let mut words = vec![];
    let mut current = String::new();
    for ch in ident.chars() {
        if ch == '_' {
            if !current.is_empty() {
                words.push(mem::take(&mut current));
            }
            continue;
        }
        if ch.is_ascii_uppercase() && !current.is_empty() {
            words.push(mem::take(&mut current));
        }
        current.push(ch.to_ascii_lowercase());
    }
    if !current.is_empty() {
        words.push(current);
    }
    words
}

/// Joins lowercase words into a lowerCamelCase identifier, escaping reserved words.
pub(crate) fn join_camel_words(words: &[String]) -> String {
    let joined = words.join("-");
    value_ident(&joined)
}

fn sanitize_raw(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    out
}

fn is_reserved_word(word: &str) -> bool {
    RESERVED_WORDS.contains(&word)
}

fn is_reserved_type_name(name: &str) -> bool {
    matches!(
        name,
        "Action"
            | "ActionOkBody"
            | "ActionResponse"
            | "Api"
            | "ApiOptions"
            | "Array"
            | "Date"
            | "DecodeError"
            | "EncodeError"
            | "Error"
            | "FetchLike"
            | "Headers"
            | "HttpMethod"
            | "InvalidJsonError"
            | "InvalidUrlError"
            | "JsonValue"
            | "Object"
            | "ProjectionError"
            | "Promise"
            | "Record"
            | "Request"
            | "RequestError"
            | "RequestParts"
            | "Response"
            | "ResponseDecodeError"
            | "ResponseParts"
            | "Result"
            | "SERVER_URL"
            | "SendError"
            | "SendOptions"
            | "String"
            | "TransportError"
            | "Uint8Array"
    )
}
