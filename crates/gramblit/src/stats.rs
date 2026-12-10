//! `--stats`: diagnostic counts per file, severity, and rule, printed to stderr at the end.

use std::collections::BTreeMap;
use std::io::{self, Write};

use gramblit_core::{LocatedDiagnostic, Severity};

#[derive(Debug, Default)]
pub(crate) struct Stats {
    /// In input order.
    files: Vec<(String, usize)>,
    severities: BTreeMap<Severity, usize>,
    rules: BTreeMap<String, usize>,
}

impl Stats {
    pub(crate) fn add(&mut self, file: &str, diags: &[LocatedDiagnostic]) {
        self.files.push((file.to_owned(), diags.len()));
        for d in diags {
            *self.severities.entry(d.severity).or_default() += 1;
            *self.rules.entry(d.rule.clone()).or_default() += 1;
        }
    }

    /// For example:
    ///
    /// ```text
    /// gramblit: 3 diagnostics in 2 files: 1 error, 2 warning, 0 info
    /// gramblit:   a.txt: 3
    /// gramblit:   b.txt: 0
    /// gramblit:   a-an: 1
    /// ```
    pub(crate) fn print(&self, err: &mut dyn Write) -> io::Result<()> {
        let total: usize = self.files.iter().map(|(_, n)| n).sum();
        let files = self.files.len();
        let plural = |n: usize, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
        let by_sev: Vec<String> = [Severity::Error, Severity::Warning, Severity::Info]
            .iter()
            .map(|s| {
                format!(
                    "{} {}",
                    self.severities.get(s).copied().unwrap_or(0),
                    s.as_str()
                )
            })
            .collect();
        writeln!(
            err,
            "gramblit: {} in {}: {}",
            plural(total, "diagnostic"),
            plural(files, "file"),
            by_sev.join(", ")
        )?;
        for (f, n) in &self.files {
            writeln!(err, "gramblit:   {f}: {n}")?;
        }
        let mut rules: Vec<(&String, &usize)> = self.rules.iter().collect();
        rules.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        for (r, n) in rules {
            writeln!(err, "gramblit:   {r}: {n}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::test_support::diag;

    #[test]
    fn counts_by_file_severity_and_rule() {
        let d = |rule: &str, severity: Severity| {
            let mut d = diag("an a b", 0, 1, rule, "m", &[]);
            d.severity = severity;
            d
        };
        let mut s = Stats::default();
        s.add(
            "a.txt",
            &[d("a-an", Severity::Error), d("x", Severity::Info)],
        );
        s.add("b.txt", &[d("a-an", Severity::Error)]);
        let mut out = Vec::new();
        s.print(&mut out).unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "gramblit: 3 diagnostics in 2 files: 2 error, 0 warning, 1 info\n\
             gramblit:   a.txt: 2\ngramblit:   b.txt: 1\ngramblit:   a-an: 2\ngramblit:   x: 1\n"
        );
    }
}
