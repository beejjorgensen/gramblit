//! `gnu`: one `file:line:col: severity: message [rule]` line per diagnostic.

use std::io::{self, Write};

use super::{FileOutcome, Formatter, header};

pub(super) struct Gnu;

impl Formatter for Gnu {
    fn file(&mut self, out: &mut dyn Write, outcome: &FileOutcome) -> io::Result<()> {
        let FileOutcome::Checked(report) = outcome else {
            return Ok(());
        };
        for d in report.diags {
            let (location, message) = header(d);
            writeln!(out, "{location}{}: {message} [{}]", d.severity, d.rule)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::Format;
    use super::super::test_support::*;

    #[test]
    fn one_line_per_diagnostic_with_newlines_flattened() {
        let src = "It was a honest mistake, and could of been avoided.";
        let diags = [
            diag(
                src,
                7,
                8,
                "a-an",
                "Use \"an\" before\na vowel sound.",
                &["an"],
            ),
            diag(
                src,
                29,
                37,
                "could-of",
                "\"could of\" should be \"could have\".",
                &[],
            ),
        ];
        assert_eq!(
            render(Format::Gnu, PLAIN, src, &diags),
            "essay.txt:1:8: error: Use \"an\" before a vowel sound. [a-an]\n\
             essay.txt:1:30: error: \"could of\" should be \"could have\". [could-of]\n"
        );
    }
}
