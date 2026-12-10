//! `json`: one document covering every file, written after the last one.

use std::io::{self, Write};

use serde_json::{Value, json};

use super::jsonl::SCHEMA_VERSION;
use super::{FileOutcome, Formatter};

#[derive(Default)]
pub(super) struct Json {
    files: Vec<Value>,
}

impl Formatter for Json {
    fn file(&mut self, _out: &mut dyn Write, outcome: &FileOutcome) -> io::Result<()> {
        let entry = match outcome {
            FileOutcome::Checked(r) => json!({ "path": r.path, "diagnostics": r.diags }),
            FileOutcome::Failed { path, error } => json!({ "path": path, "error": error }),
        };
        self.files.push(entry);
        Ok(())
    }

    fn finish(&mut self, out: &mut dyn Write) -> io::Result<()> {
        let doc = json!({
            "schema_version": SCHEMA_VERSION,
            "gramblit_version": env!("CARGO_PKG_VERSION"),
            "files": self.files,
        });
        serde_json::to_writer_pretty(&mut *out, &doc)?;
        writeln!(out)
    }
}

#[cfg(test)]
mod tests {
    use gramblit_core::LineIndex;
    use serde_json::{Value, json};

    use super::super::test_support::*;
    use super::super::{FileOutcome, FileReport, Format, formatter};

    #[test]
    fn every_file_appears_including_clean_and_failed_ones() {
        let src = "a apple";
        let lines = LineIndex::new(src);
        let diags = [diag(src, 0, 1, "a-an", "m", &["an"])];
        let mut f = formatter(Format::Json, PLAIN);
        let mut out = Vec::new();
        let checked = |path, diags| {
            FileOutcome::Checked(FileReport {
                path,
                src,
                lines: &lines,
                diags,
            })
        };
        f.file(&mut out, &checked("one.txt", &diags)).unwrap();
        f.file(
            &mut out,
            &FileOutcome::Failed {
                path: "gone.txt",
                error: "not found",
            },
        )
        .unwrap();
        f.file(&mut out, &checked("clean.txt", &[])).unwrap();
        assert!(out.is_empty(), "nothing is written before finish");
        f.finish(&mut out).unwrap();

        let doc: Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(doc["schema_version"], 1);
        assert_eq!(doc["gramblit_version"], env!("CARGO_PKG_VERSION"));
        let files = doc["files"].as_array().unwrap();
        assert_eq!(files[0]["path"], "one.txt");
        assert_eq!(files[0]["diagnostics"][0]["rule"], "a-an");
        assert_eq!(
            files[1],
            json!({ "path": "gone.txt", "error": "not found" })
        );
        assert_eq!(files[2], json!({ "path": "clean.txt", "diagnostics": [] }));
    }
}
