//! `sentence-length`: sentences with more than `max_words` words.

use super::{Builtin, Hit, positive_int};
use crate::rules::pattern::Tokens;
use crate::text::token::TokenKind;

pub(super) const BUILTIN: Builtin = Builtin {
    name: "sentence-length",
    names: &["count"],
    check_params: |p| positive_int(p, "max_words").map(|_| ()),
    run,
};

/// Words and numbers count; punctuation and opaque tokens don't.
fn run(toks: &Tokens, _prose: &str, params: &toml::Table) -> Vec<Hit> {
    let Ok(max) = positive_int(params, "max_words") else {
        return Vec::new();
    };
    let count = toks
        .items
        .iter()
        .filter(|t| matches!(t.kind, TokenKind::Word | TokenKind::Number { .. }))
        .count();
    if count <= max || toks.items.is_empty() {
        return Vec::new();
    }
    vec![Hit {
        tokens: 0..toks.items.len(),
        names: vec![("count".into(), count.to_string())],
        suggestions: Vec::new(),
    }]
}
