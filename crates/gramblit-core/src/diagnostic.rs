//! The diagnostic model (see `docs/output.md` § Diagnostic model).
//!
//! `Diagnostic` holds byte offsets only.
//! `LocatedDiagnostic` adds the file, line/column, and matched text at the output stage,
//! and is the JSON schema.

use std::fmt;

use serde::Serialize;

use crate::lines::LineIndex;

/// A half-open byte range `[start, end)` into the original source buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }
}

/// Ordered from most to least severe, so sorting ascending puts errors first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        }
    }
}

impl Severity {
    pub fn parse(s: &str) -> Option<Self> {
        [Severity::Error, Severity::Warning, Severity::Info]
            .into_iter()
            .find(|v| v.as_str() == s)
    }
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The authoritative category list is in `docs/rules.md` § Rule fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Grammar,
    Typo,
    Punctuation,
    Style,
    Usage,
    Typography,
}

impl Category {
    pub const ALL: [Category; 6] = [
        Category::Grammar,
        Category::Typo,
        Category::Punctuation,
        Category::Style,
        Category::Usage,
        Category::Typography,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Category::Grammar => "grammar",
            Category::Typo => "typo",
            Category::Punctuation => "punctuation",
            Category::Style => "style",
            Category::Usage => "usage",
            Category::Typography => "typography",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.as_str() == s)
    }
}

impl fmt::Display for Category {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A replacement for a span. Empty `replacement` deletes; an empty span inserts.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct Suggestion {
    pub replacement: String,
    #[serde(flatten)]
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub span: Span,
    pub rule: String,
    pub category: Category,
    pub severity: Severity,
    pub message: String,
    /// Best first.
    pub suggestions: Vec<Suggestion>,
    pub fixable: bool,
}

impl Diagnostic {
    /// Adds the output-stage fields. `src` must be the buffer the spans point into.
    pub fn locate(&self, file: &str, src: &str, lines: &LineIndex) -> LocatedDiagnostic {
        let (line, column) = lines.position(src, self.span.start);
        let (end_line, end_column) = lines.position(src, self.span.end);
        LocatedDiagnostic {
            file: file.to_owned(),
            start: self.span.start,
            end: self.span.end,
            line,
            column,
            end_line,
            end_column,
            rule: self.rule.clone(),
            category: self.category,
            severity: self.severity,
            message: self.message.clone(),
            matched: src
                .get(self.span.start..self.span.end)
                .unwrap_or("")
                .to_owned(),
            suggestions: self.suggestions.clone(),
            fixable: self.fixable,
        }
    }
}

/// A diagnostic as consumers see it. Field order and names are the JSON schema.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocatedDiagnostic {
    pub file: String,
    pub start: usize,
    pub end: usize,
    pub line: usize,
    pub column: usize,
    pub end_line: usize,
    pub end_column: usize,
    pub rule: String,
    pub category: Category,
    pub severity: Severity,
    pub message: String,
    pub matched: String,
    pub suggestions: Vec<Suggestion>,
    pub fixable: bool,
}

/// Sorts by start, end, severity (most severe first), then rule id, drops a misspelling
/// that another rule reports on the same span, and then drops a diagnostic when an earlier
/// one has the same span and first suggestion.
/// See `docs/output.md` § Ordering and deduplication.
pub(crate) fn sort_and_dedup(diags: &mut Vec<Diagnostic>) {
    diags.sort_by(|a, b| (a.span, a.severity, &a.rule).cmp(&(b.span, b.severity, &b.rule)));
    // A misspelling that another rule also reports, on the same span, is left to that
    // rule: it knows what the word is ("runned" is an irregular verb, not a typo). This
    // comes first, so a rule with no suggestion isn't dropped as a duplicate of a
    // misspelling with none.
    let named: std::collections::HashSet<Span> = diags
        .iter()
        .filter(|d| d.rule != "spelling")
        .map(|d| d.span)
        .collect();
    diags.retain(|d| d.rule != "spelling" || !named.contains(&d.span));
    let mut kept: Vec<Diagnostic> = Vec::with_capacity(diags.len());
    let mut group_start = 0;
    for d in diags.drain(..) {
        if kept.get(group_start).is_some_and(|g| g.span != d.span) {
            group_start = kept.len();
        }
        let first = d.suggestions.first();
        let duplicate = kept[group_start..]
            .iter()
            .any(|k| k.suggestions.first() == first);
        if !duplicate {
            kept.push(d);
        }
    }
    *diags = kept;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diag(start: usize, end: usize, rule: &str, sev: Severity, sugg: &[&str]) -> Diagnostic {
        Diagnostic {
            span: Span::new(start, end),
            rule: rule.into(),
            category: Category::Grammar,
            severity: sev,
            message: "m".into(),
            suggestions: sugg
                .iter()
                .map(|s| Suggestion {
                    replacement: (*s).into(),
                    span: Span::new(start, end),
                })
                .collect(),
            fixable: false,
        }
    }

    fn keys(diags: &[Diagnostic]) -> Vec<(usize, &str)> {
        diags
            .iter()
            .map(|d| (d.span.start, d.rule.as_str()))
            .collect()
    }

    #[test]
    fn sorts_by_start_end_severity_rule() {
        let mut d = vec![
            diag(5, 6, "b", Severity::Info, &[]),
            diag(0, 3, "z", Severity::Info, &["x"]),
            diag(0, 3, "y", Severity::Error, &["y"]),
            diag(0, 2, "w", Severity::Info, &[]),
            diag(5, 6, "a", Severity::Info, &["q"]),
        ];
        sort_and_dedup(&mut d);
        assert_eq!(keys(&d), [(0, "w"), (0, "y"), (0, "z"), (5, "a"), (5, "b")]);
    }

    #[test]
    fn same_span_and_first_suggestion_keeps_most_severe_then_lowest_id() {
        let mut d = vec![
            diag(0, 3, "c", Severity::Warning, &["x"]),
            diag(0, 3, "b", Severity::Error, &["y"]),
            diag(0, 3, "a", Severity::Error, &["x", "z"]),
            diag(0, 3, "d", Severity::Error, &["x"]),
        ];
        sort_and_dedup(&mut d);
        assert_eq!(keys(&d), [(0, "a"), (0, "b")]);
    }

    #[test]
    fn no_suggestions_on_same_span_count_as_duplicates() {
        let mut d = vec![
            diag(0, 3, "b", Severity::Info, &[]),
            diag(0, 3, "a", Severity::Info, &[]),
            diag(0, 4, "c", Severity::Info, &[]),
        ];
        sort_and_dedup(&mut d);
        assert_eq!(keys(&d), [(0, "a"), (0, "c")]);
    }

    #[test]
    fn spelling_yields_to_another_rule_on_the_same_span() {
        let mut d = vec![
            diag(0, 6, "spelling", Severity::Error, &["rained"]),
            diag(0, 6, "irregular-forms", Severity::Warning, &["ran"]),
            diag(8, 12, "spelling", Severity::Error, &["the"]),
            diag(8, 13, "other", Severity::Error, &["x"]),
        ];
        sort_and_dedup(&mut d);
        assert_eq!(
            keys(&d),
            [(0, "irregular-forms"), (8, "spelling"), (8, "other")]
        );
        let mut d = vec![
            diag(0, 6, "spelling", Severity::Error, &[]),
            diag(0, 6, "apostrophe-plural", Severity::Warning, &[]),
        ];
        sort_and_dedup(&mut d);
        assert_eq!(
            keys(&d),
            [(0, "apostrophe-plural")],
            "a rule with no suggestion isn't a duplicate of a misspelling with none"
        );
    }

    #[test]
    fn locate_fills_positions_and_matched_text() {
        let src = "Hi.\nIt was a apple.";
        let d = diag(11, 12, "a-an", Severity::Error, &["an"]);
        let l = d.locate("x.txt", src, &LineIndex::new(src));
        assert_eq!((l.line, l.column, l.end_line, l.end_column), (2, 8, 2, 9));
        assert_eq!(l.matched, "a");
        let json = serde_json::to_value(&l).unwrap();
        assert_eq!(json["severity"], "error");
        assert_eq!(json["category"], "grammar");
        assert_eq!(
            json["suggestions"][0],
            serde_json::json!({ "replacement": "an", "start": 11, "end": 12 })
        );
    }
}
