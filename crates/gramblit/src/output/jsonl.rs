//! `jsonl`: one JSON object per diagnostic, written as each file finishes.

use std::io::{self, Write};

use gramblit_core::LocatedDiagnostic;
use serde::Serialize;

use super::{FileOutcome, Formatter};

pub(super) const SCHEMA_VERSION: u32 = 1;

pub(super) struct Jsonl;

#[derive(Serialize)]
struct Record<'a> {
    schema_version: u32,
    #[serde(flatten)]
    diag: &'a LocatedDiagnostic,
}

impl Formatter for Jsonl {
    fn file(&mut self, out: &mut dyn Write, outcome: &FileOutcome) -> io::Result<()> {
        let FileOutcome::Checked(report) = outcome else {
            return Ok(());
        };
        for diag in report.diags {
            let record = Record {
                schema_version: SCHEMA_VERSION,
                diag,
            };
            serde_json::to_writer(&mut *out, &record)?;
            writeln!(out)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::super::Format;
    use super::super::test_support::*;

    #[test]
    fn one_record_per_line_with_every_model_field() {
        let src = "It was a apple.\nIt was a apple.";
        let diags = [
            diag(src, 7, 8, "a-an", "Use \"an\".", &["an"]),
            diag(src, 23, 24, "a-an", "Use \"an\".", &["an"]),
        ];
        let out = render(Format::Jsonl, PLAIN, src, &diags);
        let lines: Vec<Value> = out
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(
            lines[1],
            json!({
                "schema_version": 1,
                "file": "essay.txt",
                "start": 23, "end": 24,
                "line": 2, "column": 8, "end_line": 2, "end_column": 9,
                "rule": "a-an", "category": "grammar", "severity": "error",
                "message": "Use \"an\".",
                "matched": "a",
                "suggestions": [ { "replacement": "an", "start": 23, "end": 24 } ],
                "fixable": true,
            })
        );
    }

    #[test]
    fn no_diagnostics_no_lines() {
        assert_eq!(render(Format::Jsonl, PLAIN, "fine", &[]), "");
    }
}
