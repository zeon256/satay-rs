//! Rewrites literals in printed TypeScript into the forms strict lint presets
//! require.
//!
//! `oxc_codegen` prints numeric literals in their shortest form (`65535`,
//! `0x7fffffff`) and re-escapes string literals from their value (a backslash
//! becomes `\\`), so the source forms the renderers emit do not survive
//! printing. This pass re-parses the printed code and rewrites:
//!
//! - numeric literals with digit-group separators (`unicorn/numeric-separators-style`);
//! - escaped backslashes in string literals as `\u005C` (`unicorn/prefer-string-raw`),
//!   which, unlike `String.raw`, keeps string literal types.

use oxc_allocator::Allocator;
use oxc_ast::ast::{NumericLiteral, StringLiteral};
use oxc_ast_visit::Visit;
use oxc_parser::Parser;
use oxc_span::{SourceType, Span};

/// Returns `printed` with lint-conforming numeric and string literals.
pub(super) fn normalize_literals(printed: String) -> String {
    if !may_need_rewrite(&printed) {
        return printed;
    }
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, &printed, SourceType::ts()).parse();
    let mut collector = LiteralRewrites {
        source: &printed,
        edits: vec![],
    };
    collector.visit_program(&parsed.program);
    let mut edits = collector.edits;
    if edits.is_empty() {
        return printed;
    }
    edits.sort_unstable_by_key(|(span, _)| span.start);

    let mut out = String::with_capacity(printed.len() + edits.len() * 4);
    let mut cursor = 0;
    for (span, replacement) in edits {
        out.push_str(&printed[cursor..span.start as usize]);
        out.push_str(&replacement);
        cursor = span.end as usize;
    }
    out.push_str(&printed[cursor..]);
    out
}

/// Cheap pre-scan: an escaped backslash, or an alphanumeric run starting with a
/// digit that is long enough to need a separator (`0xfff`, `65535`).
fn may_need_rewrite(code: &str) -> bool {
    if code.contains("\\\\") {
        return true;
    }
    let mut run = 0usize;
    for b in code.bytes() {
        if b.is_ascii_alphanumeric() && (run > 0 || b.is_ascii_digit()) {
            run += 1;
            if run >= 4 {
                return true;
            }
        } else {
            run = 0;
        }
    }
    false
}

struct LiteralRewrites<'s> {
    source: &'s str,
    edits: Vec<(Span, String)>,
}

impl<'a> Visit<'a> for LiteralRewrites<'_> {
    fn visit_numeric_literal(&mut self, it: &NumericLiteral<'a>) {
        let raw = &self.source[it.span.start as usize..it.span.end as usize];
        if let Some(grouped) = group_numeric_literal(raw) {
            self.edits.push((it.span, grouped));
        }
    }

    fn visit_string_literal(&mut self, it: &StringLiteral<'a>) {
        let raw = &self.source[it.span.start as usize..it.span.end as usize];
        if let Some(escaped) = escape_backslashes(raw) {
            self.edits.push((it.span, escaped));
        }
    }
}

/// Adds digit-group separators the way `unicorn/numeric-separators-style`
/// expects by default: hex digits in pairs, binary/octal in fours, and the
/// integer part and exponent of decimals in threes once they reach five digits.
/// Returns `None` when `raw` already conforms.
fn group_numeric_literal(raw: &str) -> Option<String> {
    if raw.contains('_') {
        return None;
    }
    let grouped = match raw.as_bytes() {
        [b'0', radix, rest @ ..]
            if !rest.is_empty() && matches!(radix | 0x20, b'x' | b'b' | b'o') =>
        {
            let group = if radix | 0x20 == b'x' { 2 } else { 4 };
            format!("{}{}", &raw[..2], group_digits(&raw[2..], group, 0))
        }
        _ => {
            let (mantissa, exponent) = raw
                .find(['e', 'E'])
                .map_or((raw, ""), |idx| raw.split_at(idx));
            let (integer, fraction) = mantissa
                .find('.')
                .map_or((mantissa, ""), |idx| mantissa.split_at(idx));
            let mut grouped = group_digits(integer, 3, 5);
            grouped.push_str(fraction);
            if !exponent.is_empty() {
                let digits_start = if exponent[1..].starts_with(['+', '-']) {
                    2
                } else {
                    1
                };
                grouped.push_str(&exponent[..digits_start]);
                grouped.push_str(&group_digits(&exponent[digits_start..], 3, 5));
            }
            grouped
        }
    };
    (grouped != raw).then_some(grouped)
}

/// Splits `digits` into `group`-sized chunks from the right, unless it has
/// fewer than `minimum` digits.
fn group_digits(digits: &str, group: usize, minimum: usize) -> String {
    if digits.len() < minimum || digits.len() <= group {
        return digits.to_owned();
    }
    let mut out = String::with_capacity(digits.len() + digits.len() / group);
    let head = match digits.len() % group {
        0 => group,
        n => n,
    };
    out.push_str(&digits[..head]);
    for chunk in digits.as_bytes()[head..].chunks(group) {
        out.push('_');
        // Numeric literal digits are ASCII, so every chunk is valid UTF-8.
        out.extend(chunk.iter().map(|&b| char::from(b)));
    }
    out
}

/// Rewrites each `\\` escape in a quoted string literal as `\u005C`; other
/// escapes are kept. Returns `None` when there is no escaped backslash.
fn escape_backslashes(raw: &str) -> Option<String> {
    if !raw.contains("\\\\") {
        return None;
    }
    let mut out = String::with_capacity(raw.len() + 8);
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('\\') => out.push_str("\\u005C"),
            Some(next) => {
                out.push('\\');
                out.push(next);
            }
            None => out.push('\\'),
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests;
