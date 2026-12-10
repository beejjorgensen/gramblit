//! `human`: the `gnu` header, then the source line with an underline and suggestions.

use std::io::{self, Write};

use gramblit_core::{LocatedDiagnostic, Severity};

use super::{FileOutcome, FileReport, Formatter, Options, header};

const RESET: &str = "\x1b[0m";
const DIM: &str = "\x1b[2m";

pub(super) struct Human {
    opts: Options,
}

impl Human {
    pub(super) fn new(opts: Options) -> Self {
        Self { opts }
    }

    fn paint<'a>(&self, code: &'a str) -> &'a str {
        if self.opts.color { code } else { "" }
    }

    fn diagnostic(
        &self,
        out: &mut dyn Write,
        r: &FileReport,
        d: &LocatedDiagnostic,
    ) -> io::Result<()> {
        let sev = self.paint(severity_color(d.severity));
        let dim = self.paint(DIM);
        let reset = self.paint(RESET);
        let (location, message) = header(d);
        writeln!(
            out,
            "{location}{sev}{}{reset}: {message} {dim}[{}]{reset}",
            d.severity, d.rule
        )?;

        let first = d.line.saturating_sub(self.opts.context).max(1);
        let last = (d.line + self.opts.context).min(r.lines.line_count());
        let width = last.to_string().len().max(4);
        let blank = "";
        for n in first..=last {
            writeln!(out, "{n:>width$} | {}", r.lines.line_text(r.src, n))?;
            if n == d.line {
                let (prefix, carets) = underline(r.lines.line_text(r.src, n), d);
                writeln!(
                    out,
                    "{blank:width$} | {prefix}{sev}{carets}{reset}{}",
                    self.suggestions(d)
                )?;
            }
        }
        Ok(())
    }

    fn suggestions(&self, d: &LocatedDiagnostic) -> String {
        let limit = match self.opts.max_suggestions {
            0 => usize::MAX,
            n => n,
        };
        let shown: Vec<&str> = d
            .suggestions
            .iter()
            .take(limit)
            .map(|s| {
                if s.replacement.is_empty() {
                    "\"\""
                } else {
                    &s.replacement
                }
            })
            .collect();
        if shown.is_empty() {
            String::new()
        } else {
            format!(" → {}", shown.join(" | "))
        }
    }
}

impl Formatter for Human {
    fn file(&mut self, out: &mut dyn Write, outcome: &FileOutcome) -> io::Result<()> {
        let FileOutcome::Checked(report) = outcome else {
            return Ok(());
        };
        for d in report.diags {
            self.diagnostic(out, report, d)?;
        }
        Ok(())
    }
}

fn severity_color(s: Severity) -> &'static str {
    match s {
        Severity::Error => "\x1b[31m",
        Severity::Warning => "\x1b[33m",
        Severity::Info => "\x1b[34m",
    }
}

/// The whitespace before the underline (tabs kept so it lines up) and the underline itself.
/// A span that runs past this line is underlined to the line's end and marked with `…`.
fn underline(text: &str, d: &LocatedDiagnostic) -> (String, String) {
    let before = d.column - 1;
    let prefix: String = text
        .chars()
        .take(before)
        .map(|c| if c == '\t' { '\t' } else { ' ' })
        .collect();
    let (width, more) = if d.end_line == d.line {
        (d.end_column.saturating_sub(d.column), "")
    } else {
        (text.chars().count().saturating_sub(before), "…")
    };
    (prefix, format!("{}{more}", "^".repeat(width.max(1))))
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use super::super::{Format, Options};

    const SRC: &str = "It was a honest mistake, and could of been avoided.";

    #[test]
    fn matches_the_documented_example() {
        let diags = [
            diag(
                SRC,
                7,
                8,
                "a-an",
                "Use \"an\" before a vowel sound.",
                &["an"],
            ),
            diag(
                SRC,
                29,
                37,
                "could-of",
                "\"could of\" should be \"could have\".",
                &["could have"],
            ),
        ];
        assert_eq!(
            render(Format::Human, PLAIN, SRC, &diags),
            "\
essay.txt:1:8: error: Use \"an\" before a vowel sound. [a-an]
   1 | It was a honest mistake, and could of been avoided.
     |        ^ → an
essay.txt:1:30: error: \"could of\" should be \"could have\". [could-of]
   1 | It was a honest mistake, and could of been avoided.
     |                              ^^^^^^^^ → could have
"
        );
    }

    #[test]
    fn context_lines_suggestion_limit_and_deletion() {
        let src = "one\n\ttwo two\nthree\nfour\n";
        let d = diag(
            src,
            8,
            12,
            "repeated-word",
            "Repeated word.",
            &["", "x", "y"],
        );
        let opts = Options {
            context: 1,
            max_suggestions: 2,
            ..PLAIN
        };
        assert_eq!(
            render(Format::Human, opts, src, &[d]),
            "\
essay.txt:2:5: error: Repeated word. [repeated-word]
   1 | one
   2 | \ttwo two
     | \t   ^^^^ → \"\" | x
   3 | three
"
        );
    }

    #[test]
    fn multi_line_span_underlines_first_line_with_ellipsis() {
        let src = "héllo wörld\nnext\n";
        let d = diag(src, 7, 15, "r", "m", &[]);
        let out = render(Format::Human, PLAIN, src, &[d]);
        assert!(
            out.ends_with("   1 | héllo wörld\n     |       ^^^^^…\n"),
            "{out}"
        );
    }

    #[test]
    fn color_wraps_severity_rule_and_underline() {
        let d = diag(SRC, 7, 8, "a-an", "m", &[]);
        let opts = Options {
            color: true,
            ..PLAIN
        };
        let out = render(Format::Human, opts, SRC, &[d]);
        assert!(
            out.starts_with("essay.txt:1:8: \x1b[31merror\x1b[0m: m \x1b[2m[a-an]\x1b[0m\n"),
            "{out}"
        );
        assert!(out.ends_with("|        \x1b[31m^\x1b[0m\n"), "{out}");
    }
}
