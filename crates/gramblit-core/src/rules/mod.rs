//! Rules: the compiled form of rule files, and the matchers. See `docs/rules.md`.

pub(crate) mod builtin;
mod compile;
pub(crate) mod examples;
mod load;
pub(crate) mod pattern;
mod phrases;
pub(crate) mod regex;
pub(crate) mod run;
pub(crate) mod schema;
pub(crate) mod template;

use crate::diagnostic::{Category, Severity};

pub use examples::TestFailure;
pub use load::RuleSetBuilder;

use pattern::Pattern;
use template::Template;

/// Every loaded rule, in load order. Built by [`RuleSetBuilder`].
#[derive(Debug)]
pub struct RuleSet {
    pub(crate) rules: Vec<Rule>,
    pub(crate) disambig: Vec<crate::lexicon::disambig::Disambiguation>,
}

/// What a rule is, for listing and explaining it.
#[derive(Debug, Clone)]
pub struct RuleInfo {
    pub id: String,
    pub category: Category,
    pub severity: Severity,
    /// On in the `default` profile.
    pub enabled: bool,
    pub fixable: bool,
    pub message: String,
    pub description: Option<String>,
    pub url: Option<String>,
    pub tags: Vec<String>,
    pub params: toml::Table,
    /// The rule file it came from.
    pub source: String,
}

#[derive(Debug)]
pub(crate) struct Rule {
    pub(crate) info: RuleInfo,
    pub(crate) variants: Vec<Variant>,
    pub(crate) examples: Vec<Example>,
    /// The pattern alternatives of `variants`, indexed by their first word.
    pub(crate) index: AltIndex,
}

/// A rule's pattern alternatives, as (variant, alternative) pairs in rule order. One whose
/// first element needs a word (`word` or `words`, case-insensitive, not negated, not
/// optional or skipping) can only match where that word is, so it's looked up by the
/// token's text instead of being tried at every token.
#[derive(Debug, Default)]
pub(crate) struct AltIndex {
    pub(crate) alts: Vec<(usize, usize)>,
    /// Lowercase word -> indexes into `alts`.
    pub(crate) by_word: std::collections::HashMap<String, Vec<usize>>,
    /// Indexes into `alts` that must be tried everywhere.
    pub(crate) rest: Vec<usize>,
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

#[derive(Debug)]
pub(crate) struct Variant {
    pub(crate) matcher: Matcher,
    pub(crate) message: Template,
    pub(crate) suggest: Vec<Template>,
    pub(crate) antipatterns: Vec<Pattern>,
    pub(crate) fixable: bool,
    /// `case = "exact"`.
    pub(crate) case_exact: bool,
    /// What the message may refer to, for re-checking an overridden message.
    pub(crate) groups: usize,
    pub(crate) names: Vec<String>,
}

#[derive(Debug)]
pub(crate) enum Matcher {
    /// `pattern`, `patterns`, or `phrases`.
    Patterns(Vec<Alternative>),
    Regex(::regex::Regex),
    Builtin(&'static builtin::Builtin),
}

#[derive(Debug)]
pub(crate) struct Alternative {
    pub(crate) pattern: Pattern,
    /// A phrase entry's literal suggestions, used in place of `suggest`.
    pub(crate) literal: Option<Vec<String>>,
}

/// One `examples` entry, for `--test-rules` and `--explain`.
#[derive(Debug, Clone)]
pub struct Example {
    pub bad: Option<String>,
    pub good: Option<String>,
    pub fix: Option<String>,
}

impl RuleSet {
    pub fn infos(&self) -> impl Iterator<Item = &RuleInfo> {
        self.rules.iter().map(|r| &r.info)
    }
}
