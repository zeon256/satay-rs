use core::fmt;

use regex::Regex;
use regex_automata::util::lazy::Lazy;

/// Lazily compiled regular expression for validating constrained strings.
///
/// Works in `#![no_std]` + `alloc` targets without requiring `std::sync::LazyLock`.
pub struct Pattern(Lazy<Regex, fn() -> Regex>);

impl Pattern {
    /// Creates a lazily compiled pattern from a constructor function.
    #[must_use]
    pub const fn new(init: fn() -> Regex) -> Self {
        Self(Lazy::new(init))
    }

    /// Returns `true` if `text` matches this pattern.
    #[must_use]
    pub fn is_match(&self, text: &str) -> bool {
        self.0.is_match(text)
    }
}

impl fmt::Debug for Pattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Pattern").field(&self.0).finish()
    }
}

/// Compiles a validated `OpenAPI` regular expression pattern for [`Pattern`].
///
/// # Panics
///
/// Panics if `pattern` is not a valid Rust regular expression. Generated code
/// validates patterns at codegen time so valid generated patterns never panic.
#[must_use]
pub fn compile_pattern(pattern: &str) -> Regex {
    Regex::new(pattern)
        .unwrap_or_else(|error| panic!("invalid generated pattern `{pattern}`: {error}"))
}
