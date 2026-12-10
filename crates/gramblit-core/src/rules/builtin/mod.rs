//! Checks written in Rust and named by `builtin = "…"` (see `docs/rules.md` § builtin).
//! Adding one is a new file here plus a line in `REGISTRY`.

mod oxford_comma;
mod sentence_length;
mod spelling;

use std::ops::Range;

use super::pattern::Tokens;

/// A builtin check. Its rule's message and suggestions come from the rule file as usual.
pub(crate) struct Builtin {
    pub(crate) name: &'static str,
    /// Placeholders the check fills in, besides the rule's params.
    pub(crate) names: &'static [&'static str],
    /// Validates the rule's params when the rule loads.
    pub(crate) check_params: fn(&toml::Table) -> Result<(), String>,
    /// Finds problems in one sentence. `prose` is the text the tokens' ranges index.
    pub(crate) run: fn(&Tokens, &str, &toml::Table) -> Vec<Hit>,
}

impl std::fmt::Debug for Builtin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Builtin({})", self.name)
    }
}

/// One problem a builtin found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Hit {
    /// The token range to report.
    pub(crate) tokens: Range<usize>,
    pub(crate) names: Vec<(String, String)>,
    /// Literal replacements for the reported span.
    pub(crate) suggestions: Vec<String>,
}

const REGISTRY: &[Builtin] = &[
    sentence_length::BUILTIN,
    oxford_comma::BUILTIN,
    spelling::BUILTIN,
];

pub(crate) fn find(name: &str) -> Option<&'static Builtin> {
    REGISTRY.iter().find(|b| b.name == name)
}

/// Reads a required integer param that is at least 1.
fn positive_int(params: &toml::Table, key: &str) -> Result<usize, String> {
    match params.get(key).and_then(toml::Value::as_integer) {
        Some(n) if n >= 1 => Ok(n as usize),
        _ => Err(format!("params.{key} must be an integer of at least 1")),
    }
}

/// Reads a required string param that must be one of `allowed`.
fn one_of<'a>(params: &'a toml::Table, key: &str, allowed: &[&str]) -> Result<&'a str, String> {
    match params.get(key).and_then(toml::Value::as_str) {
        Some(v) if allowed.contains(&v) => Ok(v),
        _ => Err(format!(
            "params.{key} must be one of: {}",
            allowed.join(", ")
        )),
    }
}
