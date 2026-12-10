//! The `regex` matcher: raw-text matches over a paragraph of prose.

use std::ops::Range;

use regex::Regex;

/// One regex match, in prose offsets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RegexMatch {
    /// The `mark` group if it took part, else the whole match.
    pub(crate) span: Range<usize>,
    /// Group texts: `{0}` is the whole match; groups that didn't take part are empty.
    pub(crate) groups: Vec<String>,
    pub(crate) named: Vec<(String, String)>,
}

/// Non-overlapping, non-empty matches of `re` in `para`, which starts at prose offset `base`.
pub(crate) fn find(re: &Regex, para: &str, base: usize) -> Vec<RegexMatch> {
    re.captures_iter(para)
        .filter(|c| !c.get_match().is_empty())
        .map(|c| {
            let whole = c.get_match().range();
            let span = c.name("mark").map_or(whole, |m| m.range());
            let groups = c
                .iter()
                .map(|g| g.map_or(String::new(), |g| g.as_str().to_owned()))
                .collect();
            let named = re
                .capture_names()
                .flatten()
                .map(|n| {
                    (
                        n.to_owned(),
                        c.name(n).map_or("", |m| m.as_str()).to_owned(),
                    )
                })
                .collect();
            RegexMatch {
                span: base + span.start..base + span.end,
                groups,
                named,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mark_group_sets_the_span_and_groups_are_captured() {
        let re = Regex::new(r"(?P<mark>[ \t]+)(?P<p>[,.;:!?])").unwrap();
        let m = find(&re, "Hello , world .", 100);
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].span, 105..106);
        assert_eq!(m[0].groups, [" ,", " ", ","]);
        assert_eq!(
            m[0].named,
            [
                ("mark".to_owned(), " ".to_owned()),
                ("p".to_owned(), ",".to_owned())
            ]
        );
    }

    #[test]
    fn empty_mark_inserts_but_empty_match_is_skipped() {
        let re = Regex::new(r"(?P<p>,)(?P<mark>)\w").unwrap();
        assert_eq!(find(&re, "one,two", 0)[0].span, 4..4);
        let re = Regex::new(r"x*").unwrap();
        assert!(find(&re, "abc", 0).is_empty());
    }
}
