//! Command-line definitions (clap), and turning them into a config layer. See `docs/cli.md`.

use std::path::PathBuf;

use clap::{ArgMatches, CommandFactory, FromArgMatches, Parser, ValueEnum};
use gramblit_core::{Override, Pos, Select, Settings, Severity};

use crate::output::Format;

/// Offline English grammar, style, and spelling checker.
#[derive(Debug, Parser)]
#[command(name = "gramblit", version)]
pub(crate) struct Args {
    /// Files to check. With none, or `-`, reads stdin.
    pub(crate) files: Vec<String>,

    /// Input format.
    #[arg(short = 'f', long, value_enum, default_value_t = InputArg::Auto)]
    pub(crate) input_format: InputArg,
    /// Treat stdin as this file: its name picks the input format and project config.
    #[arg(long, value_name = "NAME")]
    pub(crate) stdin_filename: Option<String>,

    /// Turn on rules or categories (repeatable, comma-separated).
    #[arg(short = 'e', long, value_name = "LIST")]
    pub(crate) enable: Vec<String>,
    /// Turn off rules or categories (repeatable, comma-separated).
    #[arg(short = 'd', long, value_name = "LIST")]
    pub(crate) disable: Vec<String>,
    /// Turn off everything, then turn on only these rules or categories.
    #[arg(long, value_name = "LIST")]
    pub(crate) only: Vec<String>,
    /// Profile: minimal, default, strict, or one from your config.
    #[arg(short = 'p', long, value_name = "NAME")]
    pub(crate) profile: Option<String>,
    /// Report only diagnostics at this severity or above.
    #[arg(short = 's', long, value_enum, value_name = "SEV")]
    pub(crate) min_severity: Option<SeverityArg>,
    /// Override one rule parameter, e.g. long-sentence.max_words=25 (repeatable).
    #[arg(long, value_name = "ID.PARAM=VALUE")]
    pub(crate) set: Vec<String>,

    /// Turn spell checking on (the same as `-e spelling`).
    #[arg(long)]
    pub(crate) spell: bool,
    /// Turn spell checking off (the same as `-d spelling`).
    #[arg(long)]
    pub(crate) no_spell: bool,
    /// Spell checker: auto, hunspell, aspell, or none.
    #[arg(long, value_name = "B", value_parser = ["auto", "hunspell", "aspell", "none"])]
    pub(crate) spell_backend: Option<String>,
    /// Dictionary language for the spell checker [default: en_US]
    #[arg(long, value_name = "LANG")]
    pub(crate) lang: Option<String>,
    /// Extra personal word list (repeatable).
    #[arg(long, value_name = "FILE")]
    pub(crate) dict: Vec<String>,

    /// Load an extra rule file after all others (repeatable).
    #[arg(short = 'r', long, value_name = "FILE")]
    pub(crate) rules: Vec<PathBuf>,
    /// Don't load the bundled rules.
    #[arg(long)]
    pub(crate) no_builtin_rules: bool,
    /// Use this file in place of the user config file.
    #[arg(short = 'c', long, value_name = "FILE", env = "GRAMBLIT_CONFIG")]
    pub(crate) config: Option<PathBuf>,
    /// Ignore ~/.config/gramblit entirely.
    #[arg(long)]
    pub(crate) no_user_config: bool,
    /// Don't search for .gramblit.toml.
    #[arg(long)]
    pub(crate) no_project_config: bool,

    /// Output format [default: human on a terminal, gnu otherwise]
    #[arg(short = 'o', long = "format", value_enum)]
    pub(crate) format: Option<FormatArg>,
    /// When to color `human` output. If NO_COLOR is set, auto means never.
    #[arg(long, value_enum, value_name = "WHEN")]
    pub(crate) color: Option<ColorArg>,
    /// Lines of source context around each diagnostic in `human` output.
    #[arg(short = 'C', long, value_name = "N", default_value_t = 0)]
    pub(crate) context: usize,
    /// Show at most N suggestions per diagnostic (0 = no limit) [default: 3]
    #[arg(long, value_name = "N")]
    pub(crate) max_suggestions: Option<usize>,
    /// Print no diagnostics; only the exit status reports the result.
    #[arg(short = 'q', long)]
    pub(crate) quiet: bool,
    /// After all files, print counts per file, severity, and rule to stderr.
    #[arg(long)]
    pub(crate) stats: bool,

    /// List every rule: id, category, severity, on/off, and fixable.
    #[arg(long)]
    pub(crate) list_rules: bool,
    /// Explain one rule: message, description, parameters, and examples.
    #[arg(long, value_name = "ID")]
    pub(crate) explain: Option<String>,

    /// Print a unified diff that applies every fixable diagnostic's first suggestion.
    #[arg(long, conflicts_with = "write")]
    pub(crate) diff: bool,
    /// Apply those fixes in place (stdin: print the fixed text); report what's left on stderr.
    #[arg(short = 'w', long)]
    pub(crate) write: bool,

    /// Run every loaded rule's examples and report failures.
    #[arg(long)]
    pub(crate) test_rules: bool,
    /// Validate all config, rule, and lexicon files.
    #[arg(long)]
    pub(crate) check_config: bool,
    /// Print the merged effective config as TOML.
    #[arg(long)]
    pub(crate) print_config: bool,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum FormatArg {
    Human,
    Gnu,
    Json,
    Jsonl,
}

impl FormatArg {
    fn name(self) -> &'static str {
        match self {
            FormatArg::Human => "human",
            FormatArg::Gnu => "gnu",
            FormatArg::Json => "json",
            FormatArg::Jsonl => "jsonl",
        }
    }
}

impl From<FormatArg> for Format {
    fn from(f: FormatArg) -> Self {
        match f {
            FormatArg::Human => Format::Human,
            FormatArg::Gnu => Format::Gnu,
            FormatArg::Json => Format::Json,
            FormatArg::Jsonl => Format::Jsonl,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum InputArg {
    Auto,
    Text,
    Markdown,
    Latex,
    Html,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum ColorArg {
    Auto,
    Always,
    Never,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum SeverityArg {
    Error,
    Warning,
    Info,
}

/// Parsed arguments plus the `-e`/`-d`/`--only` steps in command-line order.
pub(crate) fn parse() -> (Args, Vec<Select>) {
    let matches = Args::command().get_matches();
    let args = Args::from_arg_matches(&matches).unwrap_or_else(|e| e.exit());
    let steps = selection_steps(&matches);
    (args, steps)
}

fn selection_steps(m: &ArgMatches) -> Vec<Select> {
    let mut indexed: Vec<(usize, &str, &String)> = Vec::new();
    let spelling = "spelling".to_owned();
    for id in ["enable", "disable", "only"] {
        if let (Some(vals), Some(idx)) = (m.get_many::<String>(id), m.indices_of(id)) {
            indexed.extend(idx.zip(vals).map(|(i, v)| (i, id, v)));
        }
    }
    for (flag, id) in [("spell", "enable"), ("no_spell", "disable")] {
        if m.get_flag(flag) {
            indexed.extend(
                m.indices_of(flag)
                    .into_iter()
                    .flatten()
                    .map(|i| (i, id, &spelling)),
            );
        }
    }
    indexed.sort_by_key(|(i, _, _)| *i);
    let mut steps = Vec::new();
    for (_, id, list) in indexed {
        if id == "only" {
            steps.push(Select::DisableAll);
        }
        for name in list.split(',').map(str::trim).filter(|n| !n.is_empty()) {
            steps.push(match id {
                "disable" => Select::Disable(name.to_owned(), Pos::default()),
                _ => Select::Enable(name.to_owned(), Pos::default()),
            });
        }
    }
    steps
}

/// The command line as a config layer. Errors are usage messages.
pub(crate) fn settings(args: &Args, steps: Vec<Select>) -> Result<Settings, String> {
    let mut overrides: Vec<Override> = Vec::new();
    for s in &args.set {
        let (id, param, value) = parse_set(s)?;
        let mut o = Override {
            id: id.to_owned(),
            ..Override::default()
        };
        o.params.insert(param.to_owned(), value);
        overrides.push(o);
    }
    Ok(Settings {
        profile: args.profile.clone(),
        min_severity: args.min_severity.map(|s| match s {
            SeverityArg::Error => Severity::Error,
            SeverityArg::Warning => Severity::Warning,
            SeverityArg::Info => Severity::Info,
        }),
        format: args.format.map(|f| f.name().to_owned()),
        color: args
            .color
            .map(|c| c.to_possible_value().unwrap().get_name().to_owned()),
        max_suggestions: args.max_suggestions,
        spell_backend: args.spell_backend.clone(),
        spell_lang: args.lang.clone(),
        dictionaries: args.dict.clone(),
        select: steps,
        overrides,
        ..Settings::default()
    })
}

/// `ID.PARAM=VALUE`. The value is read as TOML, or as a plain string if it isn't valid TOML.
fn parse_set(s: &str) -> Result<(&str, &str, toml::Value), String> {
    let bad = || format!("--set {s}: expected ID.PARAM=VALUE");
    let (key, value) = s.split_once('=').ok_or_else(bad)?;
    let (id, param) = key.split_once('.').ok_or_else(bad)?;
    if id.is_empty() || param.is_empty() {
        return Err(bad());
    }
    let value = toml::from_str::<toml::Table>(&format!("v = {value}"))
        .ok()
        .and_then(|mut t| t.remove("v"))
        .unwrap_or_else(|| toml::Value::String(value.to_owned()));
    Ok((id, param, value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_values_are_toml_or_strings() {
        let (id, param, v) = parse_set("long-sentence.max_words=25").unwrap();
        assert_eq!(
            (id, param, v.as_integer()),
            ("long-sentence", "max_words", Some(25))
        );
        assert_eq!(
            parse_set("oxford-comma.prefer=never").unwrap().2.as_str(),
            Some("never")
        );
        assert_eq!(parse_set("x.y=\"a b\"").unwrap().2.as_str(), Some("a b"));
        assert!(parse_set("nodot=1").is_err());
        assert!(parse_set("x.y").is_err());
    }

    #[test]
    fn selection_steps_keep_command_line_order() {
        let m = Args::command().get_matches_from([
            "gramblit",
            "-d",
            "style",
            "--only",
            "a,b",
            "-e",
            "passive-voice",
        ]);
        let p = Pos::default();
        assert_eq!(
            selection_steps(&m),
            [
                Select::Disable("style".into(), p),
                Select::DisableAll,
                Select::Enable("a".into(), p),
                Select::Enable("b".into(), p),
                Select::Enable("passive-voice".into(), p),
            ]
        );
    }
}
