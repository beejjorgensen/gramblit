//! `--list-rules` and `--explain`. See `docs/cli.md` § Introspection and maintenance.

use std::io::{self, Write};

use gramblit_core::Checker;
use serde::Serialize;
use toml::Value;

use crate::output::Format;

/// A `--list-rules` record for `json` and `jsonl`.
#[derive(Serialize)]
struct Record<'a> {
    id: &'a str,
    category: &'a str,
    severity: &'a str,
    enabled: bool,
    fixable: bool,
}

/// One row per rule: a table for `human`/`gnu`, records for `json`/`jsonl`.
pub(crate) fn list_rules(checker: &Checker, format: Format, out: &mut dyn Write) -> io::Result<()> {
    let records: Vec<Record> = checker
        .rules()
        .map(|(r, on)| Record {
            id: &r.id,
            category: r.category.as_str(),
            severity: r.severity.as_str(),
            enabled: on,
            fixable: r.fixable,
        })
        .collect();
    match format {
        Format::Json => writeln!(out, "{}", serde_json::to_string_pretty(&records)?),
        Format::Jsonl => records
            .iter()
            .try_for_each(|r| writeln!(out, "{}", serde_json::to_string(r)?)),
        Format::Human | Format::Gnu => {
            let width = checker
                .rules()
                .map(|(r, _)| r.id.len())
                .max()
                .unwrap_or(0)
                .max(2);
            writeln!(
                out,
                "{:width$}  {:11}  {:8}  {:3}  FIXABLE",
                "ID", "CATEGORY", "SEVERITY", "ON"
            )?;
            for (r, on) in checker.rules() {
                let yes = |b: bool| if b { "yes" } else { "no" };
                writeln!(
                    out,
                    "{:width$}  {:11}  {:8}  {:3}  {}",
                    r.id,
                    r.category.as_str(),
                    r.severity.as_str(),
                    yes(on),
                    yes(r.fixable)
                )?;
            }
            Ok(())
        }
    }
}

/// The rule's message, description, params (current values), and examples.
/// Returns `false` if there's no such rule.
pub(crate) fn explain(checker: &Checker, id: &str, out: &mut dyn Write) -> io::Result<bool> {
    let Some((r, on, examples)) = checker.rule(id) else {
        return Ok(false);
    };
    let state = if on { "on" } else { "off" };
    let fixable = if r.fixable { ", fixable" } else { "" };
    writeln!(
        out,
        "{} ({}, {}, {state}{fixable})",
        r.id,
        r.category.as_str(),
        r.severity.as_str()
    )?;
    writeln!(out, "Message: {}", r.message)?;
    if let Some(d) = &r.description {
        writeln!(out, "\n{}", d.trim_end())?;
    }
    if let Some(u) = &r.url {
        writeln!(out, "\nSee: {u}")?;
    }
    if !r.params.is_empty() {
        writeln!(out, "\nParameters:")?;
        for (k, v) in &r.params {
            writeln!(out, "  {k} = {v}")?;
        }
    }
    if !examples.is_empty() {
        writeln!(out, "\nExamples:")?;
        let show = |out: &mut dyn Write, label: &str, text: &Option<String>| match text {
            Some(t) => writeln!(out, "  {label:5} {}", Value::String(t.clone())),
            None => Ok(()),
        };
        for e in examples {
            show(out, "bad:", &e.bad)?;
            show(out, "fix:", &e.fix)?;
            show(out, "good:", &e.good)?;
        }
    }
    writeln!(out, "\nDefined in {}", r.source)?;
    Ok(true)
}
