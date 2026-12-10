//! `--print-config`: the merged effective config as TOML, each value commented with its source.

use std::io::{self, Write};

use gramblit_core::{ResolvedConfig, Settings};
use toml::Value;

use crate::setup::Built;

const DEFAULT: &str = "built-in default";

/// The built-in `[input.extensions]` map (`docs/cli.md` § Input).
pub(crate) const EXTENSIONS: &[(&str, &str)] = &[
    ("md", "markdown"),
    ("markdown", "markdown"),
    ("mdown", "markdown"),
    ("mkd", "markdown"),
    ("tex", "latex"),
    ("latex", "latex"),
    ("ltx", "latex"),
    ("sty", "latex"),
    ("cls", "latex"),
    ("html", "html"),
    ("htm", "html"),
    ("xhtml", "html"),
];

pub(crate) fn print(built: &Built, out: &mut dyn Write) -> io::Result<()> {
    let cfg = &built.config;
    let line = |out: &mut dyn Write, key: &str, value: Value, source: &str| {
        writeln!(out, "{key} = {value}  # {source}")
    };
    let str_or = |get: fn(&Settings) -> Option<String>, default: &str| -> (Value, String) {
        match cfg.last(get) {
            Some((v, src)) => (Value::String(v), src.to_owned()),
            None => (Value::String(default.to_owned()), DEFAULT.to_owned()),
        }
    };

    writeln!(out, "[general]")?;
    let (v, src) = str_or(|s| s.profile.clone(), "default");
    line(out, "profile", v, &src)?;
    let min = built.checker.min_severity();
    let min_src = match cfg.last(|s| s.min_severity) {
        Some((s, src)) if s == min => src.to_owned(),
        _ if min == gramblit_core::Severity::Info => DEFAULT.to_owned(),
        _ => "profile".to_owned(),
    };
    line(
        out,
        "min_severity",
        Value::String(min.as_str().into()),
        &min_src,
    )?;
    for (key, get, default) in [
        (
            "format",
            (|s: &Settings| s.format.clone()) as fn(&Settings) -> Option<String>,
            "human",
        ),
        ("color", |s: &Settings| s.color.clone(), "auto"),
    ] {
        let (v, src) = str_or(get, default);
        line(out, key, v, &src)?;
    }
    let (n, src) = cfg.last(|s| s.max_suggestions).unwrap_or((3, DEFAULT));
    line(out, "max_suggestions", Value::Integer(n as i64), src)?;

    writeln!(out, "\n[spelling]")?;
    let (on, src) = cfg.last(|s| s.spell_enabled).unwrap_or((true, DEFAULT));
    line(out, "enabled", Value::Boolean(on), src)?;
    let (v, src) = str_or(|s| s.spell_backend.clone(), "auto");
    line(out, "backend", v, &src)?;
    let (v, src) = str_or(|s| s.spell_lang.clone(), "en_US");
    line(out, "lang", v, &src)?;
    let dicts = cfg.dictionaries();
    if dicts.is_empty() {
        writeln!(out, "dictionaries = []")?;
    } else {
        writeln!(out, "dictionaries = [")?;
        for (d, src) in dicts {
            writeln!(out, "    {},  # {src}", Value::String(d.into()))?;
        }
        writeln!(out, "]")?;
    }

    writeln!(out, "\n[input]")?;
    let (v, src) = str_or(|s| s.default_format.clone(), "text");
    line(out, "default_format", v, &src)?;
    writeln!(out, "[input.extensions]")?;
    let mut exts: Vec<(String, String, String)> = EXTENSIONS
        .iter()
        .map(|(e, f)| ((*e).into(), (*f).into(), DEFAULT.into()))
        .collect();
    for layer in &cfg.layers {
        for (e, f) in &layer.settings.extensions {
            exts.retain(|(x, _, _)| x != e);
            exts.push((e.clone(), f.clone(), layer.source.clone()));
        }
    }
    exts.sort();
    for (e, f, src) in exts {
        line(out, &toml_key(&e), Value::String(f), &src)?;
    }

    print_rules(built, out)?;

    if let Some((p, src)) = cfg.last(|s| s.project.clone()) {
        writeln!(out, "\n[project]  # {src}")?;
        for (key, list) in [
            ("rules", &p.rules),
            ("dictionary", &p.dictionary),
            ("lexicon", &p.lexicon),
        ] {
            let arr = Value::Array(list.iter().cloned().map(Value::String).collect());
            writeln!(out, "{key} = {arr}")?;
        }
    }
    Ok(())
}

fn print_rules(built: &Built, out: &mut dyn Write) -> io::Result<()> {
    let ids = |on: bool| -> Value {
        let ids = built
            .checker
            .rules()
            .filter(|(_, e)| *e == on)
            .map(|(r, _)| Value::String(r.id.clone()));
        Value::Array(ids.collect())
    };
    writeln!(
        out,
        "\n# The result of the profile and every enable/disable list."
    )?;
    writeln!(out, "[rules]")?;
    writeln!(out, "enable = {}", ids(true))?;
    writeln!(out, "disable = {}", ids(false))?;
    for (info, on) in built.checker.rules() {
        let sources = override_sources(&built.config, &info.id);
        if sources.is_empty() {
            continue;
        }
        writeln!(
            out,
            "\n[rules.override.{}]  # {}",
            toml_key(&info.id),
            sources.join(", ")
        )?;
        writeln!(out, "enabled = {on}")?;
        writeln!(
            out,
            "severity = {}",
            Value::String(info.severity.as_str().into())
        )?;
        writeln!(out, "message = {}", Value::String(info.message.clone()))?;
        writeln!(out, "fixable = {}", info.fixable)?;
        if !info.params.is_empty() {
            writeln!(out, "params = {}", Value::Table(info.params.clone()))?;
        }
    }
    Ok(())
}

/// The sources that override rule `id`, lowest first.
fn override_sources<'a>(cfg: &'a ResolvedConfig, id: &str) -> Vec<&'a str> {
    let layers = cfg.layers.iter();
    layers
        .filter(|l| l.settings.overrides.iter().any(|o| o.id == id))
        .map(|l| l.source.as_str())
        .collect()
}

/// A bare key if it's allowed as one, else quoted.
fn toml_key(k: &str) -> String {
    let bare = !k.is_empty()
        && k.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if bare {
        k.to_owned()
    } else {
        Value::String(k.into()).to_string()
    }
}
