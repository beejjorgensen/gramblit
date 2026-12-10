//! Configuration (see `docs/config.md`): one [`Settings`] layer per source, merged by
//! [`ResolvedConfig`]. Nothing here touches the filesystem or environment.

mod parse;
mod schema;
pub(crate) mod select;

use std::collections::BTreeMap;

use crate::diagnostic::Severity;
use crate::markup::LatexCommands;

pub use parse::parse_config;

/// A position in a config file (1-based), or 0:0 for settings without one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pos {
    pub line: usize,
    pub column: usize,
}

/// One rule-selection step, applied in order. `name` is a rule id or category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Select {
    Enable(String, Pos),
    Disable(String, Pos),
    /// `--only`: turn everything off before the enables that follow.
    DisableAll,
}

/// `[rules.override.<id>]`, or `--set ID.PARAM=VALUE`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Override {
    pub id: String,
    pub pos: Pos,
    pub enabled: Option<bool>,
    pub severity: Option<Severity>,
    pub message: Option<String>,
    pub fixable: Option<bool>,
    pub params: toml::Table,
}

/// `[profiles.<name>]`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Profile {
    pub name: String,
    pub pos: Pos,
    pub extends: Option<String>,
    pub enable: Vec<String>,
    pub disable: Vec<String>,
    pub min_severity: Option<Severity>,
}

/// Everything one source (a file, the environment, or the command line) can set.
/// Format names and other strings are already checked against their allowed values.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Settings {
    pub profile: Option<String>,
    pub min_severity: Option<Severity>,
    pub format: Option<String>,
    pub color: Option<String>,
    pub max_suggestions: Option<usize>,
    pub spell_enabled: Option<bool>,
    pub spell_backend: Option<String>,
    pub spell_lang: Option<String>,
    /// Paths, as written.
    pub dictionaries: Vec<String>,
    pub default_format: Option<String>,
    /// File extension (without the dot) → input format name.
    pub extensions: BTreeMap<String, String>,
    /// `[input.latex]`: names added to the bundled LaTeX command lists.
    pub latex: Option<LatexCommands>,
    pub select: Vec<Select>,
    pub overrides: Vec<Override>,
    pub profiles: Vec<Profile>,
    /// `[project]`: only in a project config.
    pub project: Option<ProjectFiles>,
}

/// `[project]` paths and globs, relative to the project config file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectFiles {
    pub rules: Vec<String>,
    pub dictionary: Vec<String>,
    pub lexicon: Vec<String>,
}

/// A layer: settings plus where they came from.
#[derive(Debug, Clone)]
pub struct Layer {
    /// A file path, `environment`, or `command line`.
    pub source: String,
    pub settings: Settings,
}

/// The layers in priority order (lowest first), plus extra word lists.
/// Built-in defaults and the bundled rules are below every layer.
#[derive(Debug, Clone, Default)]
pub struct ResolvedConfig {
    pub layers: Vec<Layer>,
    /// Extra abbreviation files' contents, in `abbreviations.txt` format.
    pub abbreviations: Vec<String>,
    /// Personal word lists' contents: one word per line, `#` starts a comment.
    pub words: Vec<String>,
}

impl ResolvedConfig {
    /// The highest layer's value for a scalar, and that layer's source.
    pub fn last<T>(&self, get: impl Fn(&Settings) -> Option<T>) -> Option<(T, &str)> {
        self.layers
            .iter()
            .rev()
            .find_map(|l| get(&l.settings).map(|v| (v, l.source.as_str())))
    }

    /// Every layer's dictionary paths, lowest first, with their sources.
    pub fn dictionaries(&self) -> Vec<(&str, &str)> {
        self.layers
            .iter()
            .flat_map(|l| {
                l.settings
                    .dictionaries
                    .iter()
                    .map(|d| (d.as_str(), l.source.as_str()))
            })
            .collect()
    }

    /// The input format for a file extension, from the highest layer that maps it.
    pub fn extension_format(&self, ext: &str) -> Option<&str> {
        self.layers
            .iter()
            .rev()
            .find_map(|l| l.settings.extensions.get(ext).map(String::as_str))
    }
}
