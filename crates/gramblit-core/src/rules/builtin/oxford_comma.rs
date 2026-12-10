//! `oxford-comma`: in a list of three or more items, the comma before the final "and"/"or".

use super::{Builtin, Hit, one_of};
use crate::rules::pattern::{TokenView, Tokens};
use crate::text::token::TokenKind;

pub(super) const BUILTIN: Builtin = Builtin {
    name: "oxford-comma",
    names: &["conj"],
    check_params: |p| one_of(p, "prefer", PREFER).map(|_| ()),
    run,
};

const PREFER: &[&str] = &["always", "never"];

/// Longest list item, in words.
const MAX_ITEM: usize = 3;

/// Finds `A, B and C` (when `prefer = "always"`) or `A, B, and C` (when `"never"`).
/// The reported span runs from the last word before the conjunction to the conjunction.
fn run(toks: &Tokens, prose: &str, params: &toml::Table) -> Vec<Hit> {
    let Ok(prefer) = one_of(params, "prefer", PREFER) else {
        return Vec::new();
    };
    let t = &toks.items;
    let mut hits = Vec::new();
    for k in 1..t.len().saturating_sub(1) {
        if !matches!(t[k].lower.as_str(), "and" | "or") || !is_word(&t[k + 1]) {
            continue;
        }
        let serial = t[k - 1].text == ",";
        let item_end = if serial { k - 1 } else { k };
        let start = item_start(t, item_end);
        // Before the item before the conjunction: a comma, and another item before that.
        let has_list = start < item_end
            && start >= 2
            && t[start - 1].text == ","
            && item_start(t, start - 1) < start - 1;
        if !has_list {
            continue;
        }
        let last = &t[item_end - 1];
        let conj = &t[k];
        let suggestion = match (prefer, serial) {
            ("always", false) => format!(
                "{},{}",
                &prose[last.range.clone()],
                &prose[last.range.end..conj.range.end]
            ),
            ("never", true) => format!(
                "{}{}",
                &prose[last.range.clone()],
                &prose[t[k - 1].range.end..conj.range.end]
            ),
            _ => continue,
        };
        hits.push(Hit {
            tokens: item_end - 1..k + 1,
            names: vec![("conj".into(), conj.text.clone())],
            suggestions: vec![suggestion],
        });
    }
    hits
}

fn is_word(t: &TokenView) -> bool {
    matches!(t.kind, TokenKind::Word | TokenKind::Number { .. })
}

/// Start of the run of up to `MAX_ITEM` words ending just before `end`.
fn item_start(t: &[TokenView], end: usize) -> usize {
    let mut i = end;
    while i > 0 && end - i < MAX_ITEM && is_word(&t[i - 1]) {
        i -= 1;
    }
    i
}
