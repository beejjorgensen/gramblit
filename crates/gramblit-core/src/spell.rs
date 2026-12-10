//! Spelling (see `docs/spelling.md`): the [`SpellChecker`] trait that callers implement,
//! the personal dictionary, and turning a sentence into a padded line and back.

use std::collections::BTreeSet;

use crate::lexicon::Lexicon;
use crate::rules::builtin::Hit;
use crate::rules::pattern::Tokens;
use crate::text::token::TokenKind;

/// One unknown word in a line given to [`SpellChecker::check_line`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Misspelling {
    /// Where the word starts in the line, as the backend counted it: in characters, or in
    /// bytes for backends that count bytes. The checker accepts either.
    pub offset: usize,
    pub word: String,
    /// In the backend's order.
    pub suggestions: Vec<String>,
}

/// A spell-checking backend. `line` has no newlines; words that mustn't be checked are
/// already replaced by spaces, so offsets in it line up with the prose.
pub trait SpellChecker {
    /// The unknown words in `line`. An error turns spelling off for the rest of the run.
    fn check_line(&mut self, line: &str) -> Result<Vec<Misspelling>, String>;
}

/// Words that are always spelled right: personal dictionaries.
/// An entry with an uppercase letter matches exactly; one without matches any case.
#[derive(Debug, Clone, Default)]
pub(crate) struct Dictionary {
    exact: BTreeSet<String>,
    folded: BTreeSet<String>,
}

impl Dictionary {
    /// Adds a word list: one word per line, `#` starts a comment.
    pub(crate) fn add(&mut self, text: &str) {
        for line in text.lines() {
            let word = line.split('#').next().unwrap_or("").trim();
            if word.is_empty() {
                continue;
            }
            if word.chars().any(char::is_uppercase) {
                self.exact.insert(word.to_owned());
            } else {
                self.folded.insert(word.to_owned());
            }
        }
    }

    fn contains(&self, word: &str) -> bool {
        self.exact.contains(word) || self.folded.contains(&word.to_lowercase())
    }
}

/// Whether a word token looks like code rather than prose: `camelCase`, `snake_case`,
/// anything with a digit, or a `.` inside.
fn looks_like_code(word: &str) -> bool {
    let chars: Vec<char> = word.chars().collect();
    let lower_start = chars.first().is_some_and(|c| c.is_lowercase());
    let camel = lower_start
        && chars
            .windows(2)
            .any(|w| w[0].is_lowercase() && w[1].is_uppercase());
    camel
        || word.contains('_')
        || word.contains(|c: char| c.is_ascii_digit())
        || word.trim_end_matches('.').contains('.')
}

/// The unknown words in one sentence, as hits on single tokens.
pub(crate) fn sentence_hits(
    toks: &Tokens,
    prose: &str,
    dict: &Dictionary,
    speller: &mut dyn SpellChecker,
) -> Result<Vec<Hit>, String> {
    let checkable: Vec<usize> = (0..toks.items.len())
        .filter(|&i| {
            let t = &toks.items[i];
            t.kind == TokenKind::Word && !looks_like_code(&t.text) && !dict.contains(&t.text)
        })
        .collect();
    let (Some(first), Some(last)) = (toks.items.first(), toks.items.last()) else {
        return Ok(Vec::new());
    };
    if checkable.is_empty() {
        return Ok(Vec::new());
    }
    let base = first.range.start;
    let keep: Vec<std::ops::Range<usize>> = checkable
        .iter()
        .map(|&i| toks.items[i].range.clone())
        .collect();
    let line: String = prose[base..last.range.end]
        .char_indices()
        .map(|(o, c)| {
            if keep.iter().any(|r| r.contains(&(base + o))) {
                c
            } else {
                ' '
            }
        })
        .collect();
    let mut hits = Vec::new();
    for m in speller.check_line(&line)? {
        let char_byte = line.char_indices().nth(m.offset).map(|(b, _)| b);
        let at = |b: Option<usize>| {
            let b = b?;
            checkable
                .iter()
                .copied()
                .find(|&i| toks.items[i].range.start == base + b && toks.items[i].text == m.word)
        };
        let found = at(char_byte).or_else(|| at(Some(m.offset))).or_else(|| {
            checkable
                .iter()
                .copied()
                .find(|&i| toks.items[i].text == m.word)
        });
        if let Some(i) = found.filter(|i| !hits.iter().any(|h: &Hit| h.tokens.start == *i)) {
            hits.push(Hit {
                tokens: i..i + 1,
                names: Vec::new(),
                suggestions: m.suggestions,
            });
        }
    }
    hits.sort_by_key(|h| h.tokens.start);
    Ok(hits)
}

/// A stand-in backend for `--test-rules`: a word is known if it's in the lexicon.
pub(crate) struct LexiconSpeller<'a>(pub(crate) &'a Lexicon);

impl SpellChecker for LexiconSpeller<'_> {
    fn check_line(&mut self, line: &str) -> Result<Vec<Misspelling>, String> {
        let mut out = Vec::new();
        let mut chars = 0;
        for word in line.split(' ') {
            if !word.is_empty() && self.0.lookup(word).is_none() {
                out.push(Misspelling {
                    offset: chars,
                    word: word.to_owned(),
                    suggestions: Vec::new(),
                });
            }
            chars += word.chars().count() + 1;
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dictionary_case_rule() {
        let mut d = Dictionary::default();
        d.add("# my words\nGitHub\nkubectl  # a tool\n\n");
        assert!(d.contains("GitHub") && !d.contains("github"));
        assert!(d.contains("kubectl") && d.contains("Kubectl"));
    }

    #[test]
    fn code_like_words() {
        for w in ["camelCase", "snake_case", "ALLCAPS123", "file.txt", "v2"] {
            assert!(looks_like_code(w), "{w}");
        }
        for w in ["hello", "GitHub", "NASA", "don't", "well-known"] {
            assert!(!looks_like_code(w), "{w}");
        }
    }
}
