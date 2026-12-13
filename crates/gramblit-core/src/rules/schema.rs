//! The TOML rule-file format (see `docs/rules.md`). Unknown keys are errors.

use serde::Deserialize;
use toml::Spanned;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RuleFile {
    pub(super) meta: Meta,
    #[serde(default)]
    pub(super) rule: Vec<Spanned<RuleDef>>,
    #[serde(default)]
    pub(super) disambiguate: Vec<Spanned<DisambigDef>>,
}

/// A `[[disambiguate]]` table (see `docs/text-model.md` § Disambiguation rules).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DisambigDef {
    pub(crate) id: Spanned<String>,
    pub(crate) pattern: Vec<ElementDef>,
    pub(crate) keep: Option<Spanned<String>>,
    pub(crate) remove: Option<Spanned<String>>,
    pub(crate) set: Option<Spanned<String>>,
    #[serde(default)]
    pub(crate) examples: Vec<DisambigExampleDef>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DisambigExampleDef {
    pub(crate) text: String,
    pub(crate) token: String,
    pub(crate) tags: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Meta {
    #[expect(
        dead_code,
        reason = "names the file in messages once config loading uses it"
    )]
    pub(super) name: String,
    pub(super) format: Spanned<u32>,
    pub(super) language: Spanned<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RuleDef {
    pub(super) id: Spanned<String>,
    pub(super) category: Spanned<String>,
    pub(super) severity: Option<Spanned<String>>,
    pub(super) enabled: Option<bool>,
    pub(super) fixable: Option<bool>,
    pub(super) message: Spanned<String>,
    pub(super) description: Option<String>,
    pub(super) url: Option<String>,
    #[serde(default)]
    pub(super) tags: Vec<String>,
    #[serde(default)]
    pub(super) params: toml::Table,
    pub(super) case: Option<Spanned<String>>,
    pub(super) suggest: Option<Vec<Spanned<String>>>,
    pub(super) antipatterns: Option<Vec<Vec<ElementDef>>>,
    pub(super) examples: Option<Vec<ExampleDef>>,
    pub(super) pattern: Option<Vec<ElementDef>>,
    pub(super) patterns: Option<Vec<Vec<ElementDef>>>,
    pub(super) regex: Option<Spanned<String>>,
    pub(super) phrases: Option<Vec<Spanned<Vec<String>>>>,
    pub(super) builtin: Option<Spanned<String>>,
    #[serde(default)]
    pub(super) variant: Vec<Spanned<VariantDef>>,
}

/// What a `[[rule.variant]]` may set: its matcher, plus overrides of the rule's fields.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct VariantDef {
    pub(super) message: Option<Spanned<String>>,
    pub(super) fixable: Option<bool>,
    pub(super) suggest: Option<Vec<Spanned<String>>>,
    pub(super) antipatterns: Option<Vec<Vec<ElementDef>>>,
    pub(super) examples: Option<Vec<ExampleDef>>,
    pub(super) pattern: Option<Vec<ElementDef>>,
    pub(super) patterns: Option<Vec<Vec<ElementDef>>>,
    pub(super) regex: Option<Spanned<String>>,
    pub(super) phrases: Option<Vec<Spanned<Vec<String>>>>,
    pub(super) builtin: Option<Spanned<String>>,
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ElementDef {
    pub(crate) word: Option<String>,
    pub(crate) words: Option<Vec<String>>,
    pub(crate) regex: Option<String>,
    pub(crate) lemma: Option<OneOrMany>,
    pub(crate) pos: Option<String>,
    pub(crate) pos_not: Option<String>,
    pub(crate) same_as: Option<usize>,
    pub(crate) sentence_start: Option<bool>,
    pub(crate) clause_start: Option<bool>,
    pub(crate) sentence_end: Option<bool>,
    pub(crate) verb_number: Option<String>,
    #[serde(default)]
    pub(crate) case_sensitive: bool,
    #[serde(default)]
    pub(crate) not: bool,
    pub(crate) min: Option<usize>,
    pub(crate) max: Option<usize>,
    #[serde(default)]
    pub(crate) skip: usize,
    #[serde(default)]
    pub(crate) mark: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub(crate) enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

impl OneOrMany {
    pub(crate) fn into_vec(self) -> Vec<String> {
        match self {
            OneOrMany::One(s) => vec![s],
            OneOrMany::Many(v) => v,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ExampleDef {
    pub(super) bad: Option<String>,
    pub(super) good: Option<String>,
    pub(super) fix: Option<String>,
}
