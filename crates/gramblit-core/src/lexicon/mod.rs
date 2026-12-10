//! The lexicon: word → lemmas and POS tags, with suffix guessing for unknown words.
//! See `docs/text-model.md` § Lexicon and § Part-of-speech tags.

pub(crate) mod disambig;
mod guess;
mod load;
pub(crate) mod tag;

use std::collections::HashMap;

pub use load::LexiconBuilder;
pub(crate) use load::parse_tags;

use guess::Guesser;

/// One lexicon line's meaning: a lemma and its tags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Reading {
    pub(crate) lemma: String,
    /// Penn tags; contractions join tags with `+` (`VBP+RB`).
    pub(crate) tags: Vec<String>,
}

/// Built by [`LexiconBuilder`]. Immutable once built.
#[derive(Debug)]
pub struct Lexicon {
    /// Keyed by the word as written in the lexicon, with `’` normalized to `'`.
    words: HashMap<String, Vec<Reading>>,
    /// `(lemma, tag)` → the first word in load order with that reading.
    inflections: HashMap<(String, String), String>,
    guesser: Guesser,
}

impl Lexicon {
    /// Readings for `word`: as written, then lowercase, then (for a hyphenated word) its last part,
    /// with the earlier parts put back on the lemma (`well-known` → `well-know`).
    pub(crate) fn lookup(&self, word: &str) -> Option<Vec<Reading>> {
        let word = normalize(word);
        if let Some(r) = self.find(&word) {
            return Some(r.clone());
        }
        let (head, last) = word.rsplit_once('-')?;
        let readings = self.find(last)?;
        Some(
            readings
                .iter()
                .map(|r| Reading {
                    lemma: format!("{}-{}", head.to_lowercase(), r.lemma),
                    tags: r.tags.clone(),
                })
                .collect(),
        )
    }

    fn find(&self, word: &str) -> Option<&Vec<Reading>> {
        self.words
            .get(word)
            .or_else(|| self.words.get(&word.to_lowercase()))
    }

    /// The word with lemma `lemma` and tag `tag`, for inflection transforms (`{N:past}`).
    pub(crate) fn inflect(&self, lemma: &str, tag: &str) -> Option<&str> {
        self.inflections
            .get(&(lemma.to_lowercase(), tag.to_owned()))
            .map(String::as_str)
    }
}

/// Lexicon keys treat a curly apostrophe as a straight one.
fn normalize(word: &str) -> String {
    word.replace('’', "'")
}
