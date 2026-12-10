//! Applying the first suggestion of fixable diagnostics (see `docs/cli.md` § Fixing).

use crate::diagnostic::{Diagnostic, Suggestion};

/// Applies `suggestions[0]` of every fixable diagnostic in `diags`.
/// The caller filters by severity first.
/// When two edits overlap, the one that starts earlier wins and the other is skipped.
/// Two edits at the same start always count as overlapping, so at most one insertion lands at a point.
pub fn apply_fixes(src: &str, diags: &[Diagnostic]) -> String {
    let mut edits: Vec<&Suggestion> = diags
        .iter()
        .filter(|d| d.fixable)
        .filter_map(|d| d.suggestions.first())
        .filter(|s| {
            s.span.start <= s.span.end
                && src.is_char_boundary(s.span.start)
                && src.is_char_boundary(s.span.end)
        })
        .collect();
    edits.sort_by_key(|s| (s.span.start, s.span.end));

    let mut out = String::with_capacity(src.len());
    let mut pos = 0;
    let mut last_start = None;
    for edit in edits {
        let overlaps = edit.span.start < pos || last_start == Some(edit.span.start);
        if overlaps {
            continue;
        }
        out.push_str(&src[pos..edit.span.start]);
        out.push_str(&edit.replacement);
        pos = edit.span.end;
        last_start = Some(edit.span.start);
    }
    out.push_str(&src[pos..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostic::{Category, Severity, Span};

    fn fix(start: usize, end: usize, replacement: &str, fixable: bool) -> Diagnostic {
        Diagnostic {
            span: Span::new(start, end),
            rule: "r".into(),
            category: Category::Typo,
            severity: Severity::Error,
            message: "m".into(),
            suggestions: vec![Suggestion {
                replacement: replacement.into(),
                span: Span::new(start, end),
            }],
            fixable,
        }
    }

    #[test]
    fn applies_replacements_deletions_and_insertions() {
        let src = "It was a apple, the the end";
        let diags = [
            fix(7, 8, "an", true),
            fix(19, 23, "", true),
            fix(14, 14, "!", true),
        ];
        assert_eq!(apply_fixes(src, &diags), "It was an apple!, the end");
    }

    #[test]
    fn skips_unfixable_and_unsuggested() {
        let mut no_sugg = fix(0, 2, "x", true);
        no_sugg.suggestions.clear();
        let diags = [fix(0, 2, "We", false), no_sugg];
        assert_eq!(apply_fixes("It is", &diags), "It is");
    }

    #[test]
    fn earlier_start_wins_on_overlap() {
        let src = "abcdef";
        let diags = [
            fix(2, 5, "Y", true),
            fix(1, 3, "X", true),
            fix(5, 6, "Z", true),
        ];
        assert_eq!(apply_fixes(src, &diags), "aXdeZ");
    }

    #[test]
    fn only_one_edit_per_start_point() {
        let diags = [fix(1, 1, "X", true), fix(1, 1, "Y", true)];
        assert_eq!(apply_fixes("ab", &diags), "aXb");
    }

    #[test]
    fn ignores_spans_off_char_boundaries() {
        let diags = [fix(1, 2, "x", true)];
        assert_eq!(apply_fixes("é", &diags), "é");
    }
}
