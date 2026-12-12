//! Compiling one rule definition: validating its fields and building its variants.

use toml::Spanned;

use super::schema::{ElementDef, ExampleDef, RuleDef, VariantDef};
use super::template::{Scope, Template};
use super::{
    AltIndex, Alternative, Example, Matcher, Rule, RuleInfo, Variant, builtin, pattern, phrases,
};
use crate::diagnostic::{Category, Severity};

/// A compile error: byte offset into the file (if known) and message.
pub(super) type Fail = (Option<usize>, String);

fn fail<T>(at: Option<usize>, msg: impl Into<String>) -> Result<T, Fail> {
    Err((at, msg.into()))
}

pub(super) fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

/// What variants inherit from their rule.
struct Defaults {
    message: Spanned<String>,
    fixable: bool,
    suggest: Option<Vec<Spanned<String>>>,
    antipatterns: Option<Vec<Vec<ElementDef>>>,
    case_exact: bool,
    params: toml::Table,
}

pub(super) fn compile_rule(source: &str, def: RuleDef) -> Result<Rule, Fail> {
    let id = def.id.get_ref().clone();
    if !valid_id(&id) || Category::parse(&id).is_some() {
        return fail(
            Some(def.id.span().start),
            format!("bad rule id \"{id}\": use kebab-case, and not a category name"),
        );
    }
    let category = Category::parse(def.category.get_ref()).ok_or_else(|| {
        (
            Some(def.category.span().start),
            format!("unknown category \"{}\"", def.category.get_ref()),
        )
    })?;
    let severity = match &def.severity {
        None => Severity::Warning,
        Some(s) => Severity::parse(s.get_ref()).ok_or_else(|| {
            (
                Some(s.span().start),
                format!("unknown severity \"{}\"", s.get_ref()),
            )
        })?,
    };
    let case_exact = match def
        .case
        .as_ref()
        .map(|c| (c.get_ref().as_str(), c.span().start))
    {
        None | Some(("preserve", _)) => false,
        Some(("exact", _)) => true,
        Some((other, at)) => {
            return fail(
                Some(at),
                format!("case must be \"preserve\" or \"exact\", not \"{other}\""),
            );
        }
    };
    let info = RuleInfo {
        id,
        category,
        severity,
        enabled: def.enabled.unwrap_or(true),
        fixable: def.fixable.unwrap_or(false),
        message: def.message.get_ref().clone(),
        description: def.description,
        url: def.url,
        tags: def.tags,
        params: def.params.clone(),
        source: source.to_owned(),
    };
    let own = VariantDef {
        message: None,
        fixable: None,
        suggest: None,
        antipatterns: None,
        examples: def.examples,
        pattern: def.pattern,
        patterns: def.patterns,
        regex: def.regex,
        phrases: def.phrases,
        builtin: def.builtin,
    };
    let defaults = Defaults {
        message: def.message,
        fixable: info.fixable,
        suggest: def.suggest,
        antipatterns: def.antipatterns,
        case_exact,
        params: def.params.clone(),
    };
    let mut examples = Vec::new();
    let mut variants = Vec::new();
    if def.variant.is_empty() {
        examples.extend(compile_examples(own.examples.clone().unwrap_or_default())?);
        variants.push(compile_variant(own, &defaults)?);
    } else {
        if matcher_count(&own) > 0 {
            return fail(
                None,
                "a rule with [[rule.variant]] tables can't have its own matcher",
            );
        }
        examples.extend(compile_examples(own.examples.unwrap_or_default())?);
        for v in def.variant {
            let at = v.span().start;
            let v = v.into_inner();
            examples.extend(compile_examples(v.examples.clone().unwrap_or_default())?);
            variants.push(compile_variant(v, &defaults).map_err(|(o, m)| (o.or(Some(at)), m))?);
        }
    }
    Ok(Rule {
        info,
        index: AltIndex::new(&variants),
        variants,
        examples,
    })
}

fn matcher_count(v: &VariantDef) -> usize {
    [
        v.pattern.is_some(),
        v.patterns.is_some(),
        v.regex.is_some(),
        v.phrases.is_some(),
        v.builtin.is_some(),
    ]
    .iter()
    .filter(|&&b| b)
    .count()
}

fn compile_variant(v: VariantDef, d: &Defaults) -> Result<Variant, Fail> {
    if matcher_count(&v) != 1 {
        return fail(
            None,
            "needs exactly one matcher: pattern, patterns, regex, phrases, builtin, or [[rule.variant]] tables",
        );
    }
    let mut names: Vec<String> = d.params.keys().cloned().collect();
    let suggest_defs = v.suggest.or_else(|| d.suggest.clone()).unwrap_or_default();
    let (matcher, groups) = if let Some(p) = v.pattern {
        let p = pattern::compile(&p).map_err(|e| (None, e))?;
        let n = p.elements.len();
        (
            Matcher::Patterns(vec![Alternative {
                pattern: p,
                literal: None,
            }]),
            n,
        )
    } else if let Some(ps) = v.patterns {
        let alts = ps
            .iter()
            .map(|p| {
                pattern::compile(p).map(|pattern| Alternative {
                    pattern,
                    literal: None,
                })
            })
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| (None, e))?;
        let n = alts
            .iter()
            .map(|a| a.pattern.elements.len())
            .max()
            .unwrap_or(0);
        (Matcher::Patterns(alts), n)
    } else if let Some(entries) = v.phrases {
        if !suggest_defs.is_empty() {
            return fail(
                None,
                "a phrases rule takes its suggestions from the phrase entries, not suggest",
            );
        }
        let alts = entries
            .iter()
            .map(|e| {
                phrases::compile(e.get_ref())
                    .map(|(pattern, sugg)| Alternative {
                        pattern,
                        literal: Some(sugg),
                    })
                    .map_err(|m| (Some(e.span().start), m))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let n = alts
            .iter()
            .map(|a| a.pattern.elements.len())
            .max()
            .unwrap_or(0);
        (Matcher::Patterns(alts), n)
    } else if let Some(re) = v.regex {
        let compiled = ::regex::Regex::new(re.get_ref())
            .map_err(|e| (Some(re.span().start), format!("bad regex: {e}")))?;
        names.extend(compiled.capture_names().flatten().map(str::to_owned));
        let n = compiled.captures_len() - 1;
        (Matcher::Regex(compiled), n)
    } else if let Some(b) = v.builtin {
        let at = Some(b.span().start);
        let found = builtin::find(b.get_ref())
            .ok_or_else(|| (at, format!("unknown builtin \"{}\"", b.get_ref())))?;
        (found.check_params)(&d.params)
            .map_err(|e| (at, format!("builtin \"{}\": {e}", found.name)))?;
        if !suggest_defs.is_empty() {
            return fail(
                at,
                "a builtin rule takes its suggestions from the builtin, not suggest",
            );
        }
        names.extend(found.names.iter().map(|n| (*n).to_owned()));
        (Matcher::Builtin(found), 0)
    } else {
        unreachable!("matcher_count checked that there is one");
    };

    let message = v.message.as_ref().unwrap_or(&d.message);
    let scope = Scope {
        groups,
        names: &names,
        suggestion: true,
    };
    let message =
        Template::parse(message.get_ref(), &scope).map_err(|e| (Some(message.span().start), e))?;
    let scope = Scope {
        suggestion: false,
        ..scope
    };
    let suggest = suggest_defs
        .iter()
        .map(|s| Template::parse(s.get_ref(), &scope).map_err(|e| (Some(s.span().start), e)))
        .collect::<Result<_, _>>()?;
    let antipatterns = v
        .antipatterns
        .as_ref()
        .or(d.antipatterns.as_ref())
        .into_iter()
        .flatten()
        .map(|p| pattern::compile(p).map_err(|e| (None, format!("antipattern: {e}"))))
        .collect::<Result<_, _>>()?;
    Ok(Variant {
        matcher,
        message,
        suggest,
        antipatterns,
        fixable: v.fixable.unwrap_or(d.fixable),
        case_exact: d.case_exact,
        groups,
        names,
    })
}

fn compile_examples(defs: Vec<ExampleDef>) -> Result<Vec<Example>, Fail> {
    defs.into_iter()
        .map(|e| {
            if e.fix.is_some() && e.bad.is_none() {
                return fail(None, "an example with fix needs bad");
            }
            if e.bad.is_none() && e.good.is_none() {
                return fail(None, "an example needs bad or good");
            }
            Ok(Example {
                bad: e.bad,
                good: e.good,
                fix: e.fix,
            })
        })
        .collect()
}

impl AltIndex {
    pub(crate) fn new(variants: &[Variant]) -> Self {
        let mut index = Self::default();
        for (vi, v) in variants.iter().enumerate() {
            let Matcher::Patterns(alts) = &v.matcher else {
                continue;
            };
            for (ai, alt) in alts.iter().enumerate() {
                let k = index.alts.len();
                index.alts.push((vi, ai));
                match alt.pattern.first_words() {
                    Some(words) => {
                        for w in words {
                            index.by_word.entry(w.clone()).or_default().push(k);
                        }
                    }
                    None => index.rest.push(k),
                }
            }
        }
        index
    }
}
