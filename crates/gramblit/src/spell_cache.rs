//! A cache in front of a `SpellChecker`: a word the backend has already called misspelled
//! isn't sent again, because finding suggestions is most of the backend's time
//! (see `docs/spelling.md`).

use std::collections::BTreeMap;

use gramblit_core::{Misspelling, SpellChecker};

/// Remembers every misspelling for the rest of the run, across files.
pub(crate) struct SpellCache<S> {
    inner: S,
    /// Misspelled word -> its suggestions, in the backend's order.
    known: BTreeMap<String, Vec<String>>,
}

impl<S: SpellChecker> SpellCache<S> {
    pub(crate) fn new(inner: S) -> Self {
        Self {
            inner,
            known: BTreeMap::new(),
        }
    }
}

impl<S: SpellChecker> SpellChecker for SpellCache<S> {
    fn check_line(&mut self, line: &str) -> Result<Vec<Misspelling>, String> {
        // Blank out cached words and report them from the cache. Only ASCII words are
        // blanked, so the rest of the line keeps both its character and byte offsets,
        // whichever the backend counts.
        let mut out = Vec::new();
        let mut rest = String::with_capacity(line.len());
        let mut chars = 0;
        for (i, word) in line.split(' ').enumerate() {
            if i > 0 {
                rest.push(' ');
                chars += 1;
            }
            match self.known.get(word) {
                Some(suggestions) if word.is_ascii() && !word.is_empty() => {
                    out.push(Misspelling {
                        offset: chars,
                        word: word.to_owned(),
                        suggestions: suggestions.clone(),
                    });
                    rest.extend(std::iter::repeat_n(' ', word.len()));
                }
                _ => rest.push_str(word),
            }
            chars += word.chars().count();
        }
        if rest.trim().is_empty() {
            return Ok(out);
        }
        for m in self.inner.check_line(&rest)? {
            self.known
                .entry(m.word.clone())
                .or_insert_with(|| m.suggestions.clone());
            out.push(m);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Calls any word starting with "x" misspelled, and records every line it's sent.
    struct Fake {
        sent: Vec<String>,
    }

    impl SpellChecker for Fake {
        fn check_line(&mut self, line: &str) -> Result<Vec<Misspelling>, String> {
            self.sent.push(line.to_owned());
            let mut out = Vec::new();
            let mut chars = 0;
            for word in line.split(' ') {
                if word.starts_with('x') || word.starts_with("éx") {
                    out.push(Misspelling {
                        offset: chars,
                        word: word.to_owned(),
                        suggestions: vec![format!("fix-{word}")],
                    });
                }
                chars += word.chars().count() + 1;
            }
            Ok(out)
        }
    }

    fn cache() -> SpellCache<Fake> {
        SpellCache::new(Fake { sent: Vec::new() })
    }

    fn found(ms: &[Misspelling]) -> Vec<(usize, &str, &str)> {
        let mut v: Vec<_> = ms
            .iter()
            .map(|m| (m.offset, m.word.as_str(), m.suggestions[0].as_str()))
            .collect();
        v.sort();
        v
    }

    #[test]
    fn a_known_misspelling_is_not_sent_again() {
        let mut c = cache();
        let first = c.check_line("the xyz cat").unwrap();
        assert_eq!(found(&first), [(4, "xyz", "fix-xyz")]);
        let again = c.check_line("a xyz and xab").unwrap();
        assert_eq!(
            found(&again),
            [(2, "xyz", "fix-xyz"), (10, "xab", "fix-xab")]
        );
        assert_eq!(c.inner.sent, ["the xyz cat", "a     and xab"]);
    }

    #[test]
    fn a_line_of_only_cached_words_skips_the_backend() {
        let mut c = cache();
        c.check_line("xyz").unwrap();
        let again = c.check_line("   xyz  xyz").unwrap();
        assert_eq!(
            found(&again),
            [(3, "xyz", "fix-xyz"), (8, "xyz", "fix-xyz")]
        );
        assert_eq!(c.inner.sent.len(), 1);
    }

    #[test]
    fn non_ascii_words_are_still_sent() {
        let mut c = cache();
        c.check_line("éxa").unwrap();
        let again = c.check_line("éxa xb").unwrap();
        assert_eq!(found(&again), [(0, "éxa", "fix-éxa"), (4, "xb", "fix-xb")]);
        assert_eq!(c.inner.sent, ["éxa", "éxa xb"]);
    }
}
