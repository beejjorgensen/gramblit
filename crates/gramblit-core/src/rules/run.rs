//! Running a rule's matchers and turning matches into diagnostics.

use std::cell::RefCell;
use std::ops::Range;

use super::pattern::{Match, Tokens};
use super::template::{Ctx, preserve_case};
use super::{Alternative, Matcher, Rule, Variant, regex};
use crate::diagnostic::{Diagnostic, Suggestion};
use crate::lexicon::Lexicon;
use crate::markup::Prose;
use crate::spell::{self, Dictionary, SpellChecker};

/// What every match needs to become a diagnostic.
pub(crate) struct Env<'a> {
    pub(crate) prose: &'a Prose,
    pub(crate) lexicon: &'a Lexicon,
    /// The spell checker for the `spelling` builtin, if there is one.
    pub(crate) spell: Option<&'a RefCell<Spell<'a>>>,
}

/// A spell checker, the personal words, and the first error, after which it isn't called.
pub(crate) struct Spell<'a> {
    pub(crate) checker: &'a mut dyn SpellChecker,
    pub(crate) dict: &'a Dictionary,
    pub(crate) error: Option<String>,
}

/// Diagnostics from `rule`'s regex variants over the paragraph at prose `para`.
pub(crate) fn regex_diagnostics(
    rule: &Rule,
    para: Range<usize>,
    env: &Env,
    out: &mut Vec<Diagnostic>,
) {
    for v in &rule.variants {
        let Matcher::Regex(re) = &v.matcher else {
            continue;
        };
        for m in regex::find(re, &env.prose.text[para.clone()], para.start) {
            let groups: Vec<&str> = m.groups.iter().map(String::as_str).collect();
            let mut names = m.named.clone();
            names.extend(params(rule));
            let hit = Hit {
                span: m.span,
                groups: &groups,
                names: &names,
                literal: None,
                widen: false,
            };
            out.push(emit(rule, v, &hit, env));
        }
    }
}

/// Diagnostics from `rule`'s pattern and phrase variants over one sentence.
/// Matches that overlap an earlier match of the same rule are dropped.
pub(crate) fn pattern_diagnostics(
    rule: &Rule,
    toks: &Tokens,
    env: &Env,
    out: &mut Vec<Diagnostic>,
) {
    let index = &rule.index;
    let alt = |k: usize| {
        let (vi, ai) = index.alts[k];
        let v = &rule.variants[vi];
        let Matcher::Patterns(alts) = &v.matcher else {
            unreachable!("AltIndex holds only pattern alternatives")
        };
        (v, &alts[ai])
    };
    // (match, index into `index.alts`, variant, alternative)
    let mut found: Vec<(Match, usize, &Variant, &Alternative)> = Vec::new();
    let keep = |m: Match, k: usize, found: &mut Vec<_>| {
        let (v, a) = alt(k);
        if !v.antipatterns.iter().any(|ap| ap.overlaps(toks, &m.tokens)) {
            found.push((m, k, v, a));
        }
    };
    for &k in &index.rest {
        for m in alt(k).1.pattern.find_all(toks) {
            keep(m, k, &mut found);
        }
    }
    if !index.by_word.is_empty() {
        // The same as `find_all` for each alternative: after a match, its next search
        // starts where the match ended.
        let mut next = vec![0; index.alts.len()];
        for (i, t) in toks.items.iter().enumerate() {
            let Some(ks) = index.by_word.get(&t.lower) else {
                continue;
            };
            for &k in ks {
                if i < next[k] {
                    continue;
                }
                if let Some(m) = alt(k).1.pattern.longest_at(toks, i) {
                    next[k] = m.tokens.end;
                    keep(m, k, &mut found);
                }
            }
        }
    }
    // Earliest first, then longest, then in rule order, as if each alternative were
    // searched in turn.
    found.sort_by_key(|(m, k, _, _)| (m.tokens.start, std::cmp::Reverse(m.tokens.end), *k));
    let names = params(rule);
    builtin_diagnostics(rule, toks, env, &names, out);
    let mut end = 0;
    for (m, _, v, alt) in found {
        if m.tokens.start < end {
            continue;
        }
        end = m.tokens.end;
        let text = &env.prose.text;
        let mut groups = vec![&text[toks.prose_range(m.tokens.clone())]];
        groups.extend(
            m.elements
                .iter()
                .map(|r| &text[toks.prose_range(r.clone())]),
        );
        let hit = Hit {
            span: toks.prose_range(m.marked(&alt.pattern)),
            groups: &groups,
            names: &names,
            literal: alt.literal.as_deref(),
            widen: true,
        };
        out.push(emit(rule, v, &hit, env));
    }
}

/// Diagnostics from `rule`'s builtin variants over one sentence.
fn builtin_diagnostics(
    rule: &Rule,
    toks: &Tokens,
    env: &Env,
    params: &[(String, String)],
    out: &mut Vec<Diagnostic>,
) {
    for v in &rule.variants {
        let Matcher::Builtin(b) = &v.matcher else {
            continue;
        };
        let hits = if b.name == "spelling" {
            spelling_hits(toks, env)
        } else {
            (b.run)(toks, &env.prose.text, &rule.info.params)
        };
        for hit in hits {
            let span = toks.prose_range(hit.tokens.clone());
            let groups = [&env.prose.text[span.clone()]];
            let mut names = hit.names.clone();
            names.extend_from_slice(params);
            let h = Hit {
                span,
                groups: &groups,
                names: &names,
                literal: Some(&hit.suggestions),
                widen: false,
            };
            out.push(emit(rule, v, &h, env));
        }
    }
}

fn spelling_hits(toks: &Tokens, env: &Env) -> Vec<super::builtin::Hit> {
    let Some(cell) = env.spell else {
        return Vec::new();
    };
    let mut spell = cell.borrow_mut();
    if spell.error.is_some() {
        return Vec::new();
    }
    let Spell {
        checker,
        dict,
        error,
    } = &mut *spell;
    match spell::sentence_hits(toks, &env.prose.text, dict, &mut **checker) {
        Ok(mut hits) => {
            // The backend doesn't know inflection: put regular-inflection repairs first.
            for h in &mut hits {
                let word = &toks.items[h.tokens.start].text;
                let known = |w: &str| env.lexicon.lookup(w).is_some();
                let mut first = spell::inflection_repairs(word, known);
                h.suggestions.retain(|s| !first.contains(s));
                first.append(&mut h.suggestions);
                h.suggestions = first;
            }
            hits
        }
        Err(e) => {
            *error = Some(e);
            Vec::new()
        }
    }
}

/// A match, ready to be rendered.
struct Hit<'a> {
    /// Reported span, in prose offsets.
    span: Range<usize>,
    groups: &'a [&'a str],
    names: &'a [(String, String)],
    /// Phrase suggestions, used in place of the variant's `suggest`.
    literal: Option<&'a [String]>,
    /// Widen deletions over adjacent whitespace (pattern and phrase rules).
    widen: bool,
}

fn emit(rule: &Rule, v: &Variant, hit: &Hit, env: &Env) -> Diagnostic {
    let text = &env.prose.text;
    let matched = &text[hit.span.clone()];
    let mut ctx = Ctx {
        groups: hit.groups,
        names: hit.names,
        suggestion: "",
        lexicon: env.lexicon,
    };
    let raw: Vec<String> = match hit.literal {
        Some(lit) => lit.to_vec(),
        None => v
            .suggest
            .iter()
            .filter_map(|t| t.render(&ctx, true))
            .collect(),
    };
    let replacements: Vec<String> = raw
        .into_iter()
        .map(|s| {
            if v.case_exact {
                s
            } else {
                preserve_case(matched, &s)
            }
        })
        .collect();
    let suggestions = replacements
        .iter()
        .map(|r| {
            let span = match r.is_empty() && hit.widen {
                true => widen_deletion(text, hit.span.clone()),
                false => hit.span.clone(),
            };
            Suggestion {
                replacement: r.clone(),
                span: env.prose.map.to_source(span),
            }
        })
        .collect();
    ctx.suggestion = replacements.first().map_or("", String::as_str);
    Diagnostic {
        span: env.prose.map.to_source(hit.span.clone()),
        rule: rule.info.id.clone(),
        category: rule.info.category,
        severity: rule.info.severity,
        message: v.message.render(&ctx, false).unwrap_or_default(),
        suggestions,
        fixable: v.fixable,
    }
}

/// The rule's params as placeholder values.
fn params(rule: &Rule) -> Vec<(String, String)> {
    rule.info
        .params
        .iter()
        .map(|(k, v)| {
            let s = match v {
                toml::Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            (k.clone(), s)
        })
        .collect()
}

/// A deletion also takes the spaces or tabs just before the span, or else just after it.
fn widen_deletion(text: &str, span: Range<usize>) -> Range<usize> {
    let before = &text[..span.start];
    let kept = before.trim_end_matches([' ', '\t']).len();
    if kept < before.len() {
        return kept..span.end;
    }
    let after = &text[span.end..];
    span.start..span.end + (after.len() - after.trim_start_matches([' ', '\t']).len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deletion_takes_whitespace_before_or_else_after() {
        let t = "It was the the best.";
        assert_eq!(widen_deletion(t, 11..14), 10..14);
        let t = "the\tbest";
        assert_eq!(widen_deletion(t, 0..3), 0..4);
        assert_eq!(widen_deletion("x", 0..1), 0..1);
    }
}
