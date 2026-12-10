//! `--diff`: a unified diff with 3 lines of context (see `docs/output.md` § Diff output).

use similar::TextDiff;

/// The unified diff from `old` to `new`, with `old_path`/`new_path` as the `---`/`+++` names.
/// Empty when nothing changed.
pub(crate) fn unified_diff(old_path: &str, new_path: &str, old: &str, new: &str) -> String {
    if old == new {
        return String::new();
    }
    TextDiff::from_lines(old, new)
        .unified_diff()
        .context_radius(3)
        .header(old_path, new_path)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unchanged_text_gives_empty_diff() {
        assert_eq!(unified_diff("a/x", "b/x", "same\n", "same\n"), "");
    }

    #[test]
    fn hunk_has_three_lines_of_context() {
        let old = "1\n2\n3\n4\nIt was a apple.\n6\n7\n8\n9\n";
        let new = old.replace("a apple", "an apple");
        assert_eq!(
            unified_diff("a/essay.txt", "b/essay.txt", old, &new),
            "\
--- a/essay.txt
+++ b/essay.txt
@@ -2,7 +2,7 @@
 2
 3
 4
-It was a apple.
+It was an apple.
 6
 7
 8
"
        );
    }

    #[test]
    fn missing_final_newline_is_marked() {
        let out = unified_diff("a/x", "b/x", "a apple", "an apple");
        assert!(out.contains("\\ No newline at end of file"), "{out}");
    }
}
