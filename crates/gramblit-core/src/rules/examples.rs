//! Running rules' embedded examples (`--test-rules`). See `docs/rules.md` § Examples and testing.

use std::fmt;

use super::Rule;
use crate::diagnostic::Diagnostic;
use crate::fix::apply_fixes;

/// One example that didn't do what it says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestFailure {
    pub rule: String,
    /// `bad`, `good`, or `fix`.
    pub kind: &'static str,
    pub text: String,
    pub problem: String,
}

impl fmt::Display for TestFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}: {} example \"{}\": {}",
            self.rule, self.kind, self.text, self.problem
        )
    }
}

/// Runs every rule's examples. `check(i, text)` must check `text` with only rule `i` enabled.
pub(crate) fn run(
    rules: &[Rule],
    check: impl Fn(usize, &str) -> Vec<Diagnostic>,
) -> Vec<TestFailure> {
    let mut failures = Vec::new();
    for (i, rule) in rules.iter().enumerate() {
        let failure = |kind, text: &str, problem: String| TestFailure {
            rule: rule.info.id.clone(),
            kind,
            text: text.to_owned(),
            problem,
        };
        for ex in &rule.examples {
            if let Some(bad) = &ex.bad {
                let diags = check(i, bad);
                if diags.is_empty() {
                    failures.push(failure(
                        "bad",
                        bad,
                        "expected a diagnostic, got none".into(),
                    ));
                } else if let Some(want) = &ex.fix {
                    let fixable: Vec<Diagnostic> = diags
                        .into_iter()
                        .map(|d| Diagnostic { fixable: true, ..d })
                        .collect();
                    let got = apply_fixes(bad, &fixable);
                    if &got != want {
                        failures.push(failure(
                            "fix",
                            bad,
                            format!("fixing gave \"{got}\", expected \"{want}\""),
                        ));
                    }
                }
            }
            if let Some(good) = &ex.good {
                let diags = check(i, good);
                if let Some(d) = diags.first() {
                    let found = &good[d.span.start..d.span.end];
                    let problem = format!(
                        "expected no diagnostics, got \"{}\" at \"{found}\"",
                        d.message
                    );
                    failures.push(failure("good", good, problem));
                }
            }
        }
    }
    failures
}
