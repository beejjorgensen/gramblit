//! Parsing a config file into [`Settings`].

use toml::Spanned;

use super::schema::ConfigFile;
use super::{Override, Pos, Profile, ProjectFiles, Select, Settings};
use crate::diagnostic::Severity;
use crate::error::DataError;
use crate::lines::LineIndex;

const FORMATS: &[&str] = &["human", "gnu", "json", "jsonl"];
const COLORS: &[&str] = &["auto", "always", "never"];
const BACKENDS: &[&str] = &["auto", "hunspell", "aspell", "none"];
const INPUTS: &[&str] = &["text", "markdown", "latex", "html"];

/// Parses `config.toml` or `.gramblit.toml` text. `[project]` is allowed only when `project`.
pub fn parse_config(name: &str, text: &str, project: bool) -> Result<Settings, DataError> {
    let lines = LineIndex::new(text);
    let pos = |offset: usize| {
        let (line, column) = lines.position(text, offset);
        Pos { line, column }
    };
    let err = |offset: usize, message: String| {
        let p = pos(offset);
        DataError {
            file: name.to_owned(),
            line: p.line,
            column: p.column,
            message,
        }
    };
    let choice = |v: &Option<Spanned<String>>,
                  allowed: &[&str],
                  what: &str|
     -> Result<Option<String>, DataError> {
        match v {
            None => Ok(None),
            Some(s) if allowed.contains(&s.get_ref().as_str()) => Ok(Some(s.get_ref().clone())),
            Some(s) => Err(err(
                s.span().start,
                format!("{what} must be one of: {}", allowed.join(", ")),
            )),
        }
    };
    let severity = |v: &Option<Spanned<String>>| -> Result<Option<Severity>, DataError> {
        Ok(choice(v, &["error", "warning", "info"], "severity")?.and_then(|s| Severity::parse(&s)))
    };

    let file: ConfigFile = toml::from_str(text)
        .map_err(|e| err(e.span().map_or(0, |s| s.start), e.message().to_owned()))?;
    let mut s = Settings {
        profile: file.general.profile.as_ref().map(|p| p.get_ref().clone()),
        min_severity: severity(&file.general.min_severity)?,
        format: choice(&file.general.format, FORMATS, "format")?,
        color: choice(&file.general.color, COLORS, "color")?,
        max_suggestions: file.general.max_suggestions,
        spell_enabled: file.spelling.enabled,
        spell_backend: choice(&file.spelling.backend, BACKENDS, "backend")?,
        spell_lang: file.spelling.lang,
        dictionaries: file.spelling.dictionaries,
        default_format: choice(&file.input.default_format, INPUTS, "default_format")?,
        latex: file.input.latex,
        ..Settings::default()
    };
    for (ext, fmt) in &file.input.extensions {
        let f = choice(&Some(fmt.clone()), INPUTS, "an input format")?.unwrap_or_default();
        s.extensions
            .insert(ext.trim_start_matches('.').to_owned(), f);
    }
    for e in &file.rules.enable {
        s.select
            .push(Select::Enable(e.get_ref().clone(), pos(e.span().start)));
    }
    for d in &file.rules.disable {
        s.select
            .push(Select::Disable(d.get_ref().clone(), pos(d.span().start)));
    }
    for (id, o) in file.rules.r#override {
        let at = o.span().start;
        let o = o.into_inner();
        s.overrides.push(Override {
            id,
            pos: pos(at),
            enabled: o.enabled,
            severity: severity(&o.severity)?,
            message: o.message,
            fixable: o.fixable,
            params: o.params,
        });
    }
    for (name, p) in file.profiles {
        let at = p.span().start;
        let p = p.into_inner();
        s.profiles.push(Profile {
            name,
            pos: pos(at),
            extends: p.extends,
            enable: p.enable,
            disable: p.disable,
            min_severity: severity(&p.min_severity)?,
        });
    }
    if let Some(p) = file.project {
        if !project {
            return Err(err(
                p.span().start,
                "[project] is only allowed in a project's .gramblit.toml".into(),
            ));
        }
        let p = p.into_inner();
        s.project = Some(ProjectFiles {
            rules: p.rules,
            dictionary: p.dictionary,
            lexicon: p.lexicon,
        });
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL: &str = r#"
[general]
profile = "strict"
min_severity = "warning"
format = "jsonl"
color = "never"
max_suggestions = 5

[spelling]
enabled = false
backend = "aspell"
lang = "en_GB"
dictionaries = ["~/words.txt"]

[input]
default_format = "markdown"
[input.extensions]
mdx = "markdown"
".rst" = "text"

[rules]
enable = ["passive-voice"]
disable = ["typography"]

[rules.override.long-sentence]
severity = "warning"
params = { max_words = 30 }

[profiles.blog]
extends = "default"
enable = ["wordiness"]
min_severity = "warning"
"#;

    #[test]
    fn parses_every_section() {
        let s = parse_config("c.toml", FULL, false).unwrap();
        assert_eq!(s.profile.as_deref(), Some("strict"));
        assert_eq!(s.min_severity, Some(Severity::Warning));
        assert_eq!(
            (s.format.as_deref(), s.color.as_deref(), s.max_suggestions),
            (Some("jsonl"), Some("never"), Some(5))
        );
        assert_eq!(
            (s.spell_enabled, s.spell_backend.as_deref()),
            (Some(false), Some("aspell"))
        );
        assert_eq!(s.extensions.get("rst").map(String::as_str), Some("text"));
        assert_eq!(
            s.select,
            [
                Select::Enable(
                    "passive-voice".into(),
                    Pos {
                        line: 22,
                        column: 11
                    }
                ),
                Select::Disable(
                    "typography".into(),
                    Pos {
                        line: 23,
                        column: 12
                    }
                ),
            ]
        );
        assert_eq!(s.overrides[0].id, "long-sentence");
        assert_eq!(
            s.overrides[0]
                .params
                .get("max_words")
                .and_then(|v| v.as_integer()),
            Some(30)
        );
        assert_eq!(s.profiles[0].extends.as_deref(), Some("default"));
    }

    #[test]
    fn bad_values_and_keys_are_errors_with_positions() {
        let e = parse_config("c.toml", "[general]\nformat = \"xml\"\n", false).unwrap_err();
        assert_eq!(
            e.to_string(),
            "c.toml:2:10: error: format must be one of: human, gnu, json, jsonl"
        );
        let e = parse_config("c.toml", "[general]\nprofle = \"x\"\n", false).unwrap_err();
        assert!(
            e.to_string()
                .starts_with("c.toml:2:1: error: unknown field `profle`"),
            "{e}"
        );
        let e = parse_config(
            "c.toml",
            "[rules.override.x]\nseverity = \"fatal\"\n",
            false,
        )
        .unwrap_err();
        assert!(e.message.contains("severity must be one of"));
    }

    #[test]
    fn project_table_only_in_project_files() {
        let text = "[project]\nrules = [\"r/*.toml\"]\nlexicon = [\"lex.txt\"]\n";
        assert!(
            parse_config("c.toml", text, false)
                .unwrap_err()
                .message
                .contains("only allowed")
        );
        let s = parse_config(".gramblit.toml", text, true).unwrap();
        assert_eq!(s.project.unwrap().lexicon, ["lex.txt"]);
    }
}
