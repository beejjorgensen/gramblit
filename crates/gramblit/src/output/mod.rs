//! Output formatters (see `docs/output.md`). One file per format; `formatter` is the registry.

#[cfg_attr(not(test), expect(dead_code, reason = "used by --diff from stage 12"))]
pub(crate) mod diff;
mod gnu;
mod human;
mod json;
mod jsonl;

use std::io::{self, Write};

use gramblit_core::{LineIndex, LocatedDiagnostic};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    Human,
    Gnu,
    Json,
    Jsonl,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Options {
    pub(crate) color: bool,
    /// Lines of context above and below, for `human`.
    pub(crate) context: usize,
    /// 0 means no limit.
    pub(crate) max_suggestions: usize,
}

/// One checked file: its source and its sorted diagnostics.
pub(crate) struct FileReport<'a> {
    pub(crate) path: &'a str,
    pub(crate) src: &'a str,
    pub(crate) lines: &'a LineIndex,
    pub(crate) diags: &'a [LocatedDiagnostic],
}

pub(crate) enum FileOutcome<'a> {
    Checked(FileReport<'a>),
    /// The file couldn't be read. Only `json` records this; the caller reports it on stderr.
    Failed {
        path: &'a str,
        error: &'a str,
    },
}

pub(crate) trait Formatter {
    /// Called once per input file, in order, as soon as the file is done.
    fn file(&mut self, out: &mut dyn Write, outcome: &FileOutcome) -> io::Result<()>;

    /// Called once after the last file.
    fn finish(&mut self, _out: &mut dyn Write) -> io::Result<()> {
        Ok(())
    }
}

pub(crate) fn formatter(format: Format, opts: Options) -> Box<dyn Formatter> {
    match format {
        Format::Human => Box::new(human::Human::new(opts)),
        Format::Gnu => Box::new(gnu::Gnu),
        Format::Json => Box::new(json::Json::default()),
        Format::Jsonl => Box::new(jsonl::Jsonl),
    }
}

/// The `file:line:col: severity: message [rule]` line shared by `gnu` and `human`.
fn header(d: &LocatedDiagnostic) -> (String, String) {
    let location = format!("{}:{}:{}: ", d.file, d.line, d.column);
    (location, one_line(&d.message))
}

fn one_line(s: &str) -> String {
    s.replace("\r\n", " ").replace(['\n', '\r'], " ")
}

#[cfg(test)]
pub(crate) mod test_support {
    use gramblit_core::{Category, Diagnostic, LineIndex, Severity, Span, Suggestion};

    use super::*;

    pub(crate) fn diag(
        src: &str,
        start: usize,
        end: usize,
        rule: &str,
        message: &str,
        suggestions: &[&str],
    ) -> LocatedDiagnostic {
        Diagnostic {
            span: Span::new(start, end),
            rule: rule.into(),
            category: Category::Grammar,
            severity: Severity::Error,
            message: message.into(),
            suggestions: suggestions
                .iter()
                .map(|s| Suggestion {
                    replacement: (*s).into(),
                    span: Span::new(start, end),
                })
                .collect(),
            fixable: true,
        }
        .locate("essay.txt", src, &LineIndex::new(src))
    }

    /// Runs a formatter over one file and returns everything it printed.
    pub(crate) fn render(
        format: Format,
        opts: Options,
        src: &str,
        diags: &[LocatedDiagnostic],
    ) -> String {
        let lines = LineIndex::new(src);
        let report = FileReport {
            path: "essay.txt",
            src,
            lines: &lines,
            diags,
        };
        let mut f = formatter(format, opts);
        let mut out = Vec::new();
        f.file(&mut out, &FileOutcome::Checked(report)).unwrap();
        f.finish(&mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    pub(crate) const PLAIN: Options = Options {
        color: false,
        context: 0,
        max_suggestions: 3,
    };
}
