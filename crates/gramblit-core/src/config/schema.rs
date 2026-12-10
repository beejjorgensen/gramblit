//! The `config.toml` / `.gramblit.toml` format (see `docs/config.md`). Unknown keys are errors.

use std::collections::BTreeMap;

use serde::Deserialize;
use toml::Spanned;

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ConfigFile {
    #[serde(default)]
    pub(super) general: General,
    #[serde(default)]
    pub(super) spelling: Spelling,
    #[serde(default)]
    pub(super) input: Input,
    #[serde(default)]
    pub(super) rules: Rules,
    #[serde(default)]
    pub(super) profiles: BTreeMap<String, Spanned<ProfileDef>>,
    pub(super) project: Option<Spanned<Project>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct General {
    pub(super) profile: Option<Spanned<String>>,
    pub(super) min_severity: Option<Spanned<String>>,
    pub(super) format: Option<Spanned<String>>,
    pub(super) color: Option<Spanned<String>>,
    pub(super) max_suggestions: Option<usize>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Spelling {
    pub(super) enabled: Option<bool>,
    pub(super) backend: Option<Spanned<String>>,
    pub(super) lang: Option<String>,
    #[serde(default)]
    pub(super) dictionaries: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Input {
    pub(super) default_format: Option<Spanned<String>>,
    #[serde(default)]
    pub(super) extensions: BTreeMap<String, Spanned<String>>,
    pub(super) latex: Option<crate::markup::LatexCommands>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Rules {
    #[serde(default)]
    pub(super) enable: Vec<Spanned<String>>,
    #[serde(default)]
    pub(super) disable: Vec<Spanned<String>>,
    #[serde(default)]
    pub(super) r#override: BTreeMap<String, Spanned<OverrideDef>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct OverrideDef {
    pub(super) enabled: Option<bool>,
    pub(super) severity: Option<Spanned<String>>,
    pub(super) message: Option<String>,
    pub(super) fixable: Option<bool>,
    #[serde(default)]
    pub(super) params: toml::Table,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ProfileDef {
    pub(super) extends: Option<String>,
    #[serde(default)]
    pub(super) enable: Vec<String>,
    #[serde(default)]
    pub(super) disable: Vec<String>,
    pub(super) min_severity: Option<Spanned<String>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Project {
    #[serde(default)]
    pub(super) rules: Vec<String>,
    #[serde(default)]
    pub(super) dictionary: Vec<String>,
    #[serde(default)]
    pub(super) lexicon: Vec<String>,
}
