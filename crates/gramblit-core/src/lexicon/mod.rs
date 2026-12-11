//! The lexicon: word → lemmas and POS tags, with suffix guessing for unknown words.
//! See `docs/text-model.md` § Lexicon and § Part-of-speech tags.

pub(crate) mod disambig;
mod guess;
mod load;
mod sorted;
pub(crate) mod tag;

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

pub use load::LexiconBuilder;
pub(crate) use load::parse_tags;

use guess::Guesser;
use sorted::Sorted;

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
    /// The bundled lexicon and its inflection index, searched in place.
    bundled: Option<(Sorted, Sorted)>,
    /// Readings from added files, keyed by the word as written, with `’` normalized to `'`.
    words: HashMap<String, Vec<Reading>>,
    /// Words whose bundled readings a `!` line dropped.
    replaced: HashSet<String>,
    /// `(lemma, tag)` → the first word in added files with that reading.
    inflections: HashMap<(String, String), String>,
    /// Lookups already done: searching the bundled file is slow in a tight loop, and word
    /// frequencies are skewed, so most lookups hit. Cleared when it gets big.
    cache: Mutex<HashMap<String, Option<Vec<Reading>>>>,
    guesser: Guesser,
}

impl Lexicon {
    /// Readings for `word`: as written, then lowercase, then (for a hyphenated word) its last part,
    /// with the earlier parts put back on the lemma (`well-known` → `well-know`).
    pub(crate) fn lookup(&self, word: &str) -> Option<Vec<Reading>> {
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(hit) = cache.get(word) {
            return hit.clone();
        }
        let found = self.lookup_uncached(word);
        if cache.len() >= CACHE_LIMIT {
            cache.clear();
        }
        cache.insert(word.to_owned(), found.clone());
        found
    }

    fn lookup_uncached(&self, word: &str) -> Option<Vec<Reading>> {
        let word = normalize(word);
        if let Some(r) = self.find(&word) {
            return Some(r);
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

    /// The readings as written, plus the lowercase word's readings when they differ: the
    /// generated lexicon has names (`Me`, `May`) that would otherwise hide the common word.
    fn find(&self, word: &str) -> Option<Vec<Reading>> {
        let lower = word.to_lowercase();
        if lower == word {
            return self.find_exact(word);
        }
        let mut out = self.find_exact(word).unwrap_or_default();
        for r in self.find_exact(&lower).into_iter().flatten() {
            if !out.contains(&r) {
                out.push(r);
            }
        }
        (!out.is_empty()).then_some(out)
    }

    /// Bundled readings (unless replaced), then readings from added files.
    fn find_exact(&self, word: &str) -> Option<Vec<Reading>> {
        let mut out: Vec<Reading> = Vec::new();
        if let Some((lex, _)) = &self.bundled
            && !self.replaced.contains(word)
        {
            out.extend(lex.lines(word).filter_map(load::parse_line));
        }
        out.extend(self.words.get(word).into_iter().flatten().cloned());
        (!out.is_empty()).then_some(out)
    }

    /// The word with lemma `lemma` and tag `tag`, for inflection transforms (`{N:past}`).
    pub(crate) fn inflect(&self, lemma: &str, tag: &str) -> Option<&str> {
        let lemma = lemma.to_lowercase();
        let bundled = self.bundled.as_ref().and_then(|(_, infl)| {
            let line = infl.lines(&format!("{lemma}\t{tag}")).next()?;
            let word = line.rsplit('\t').next()?;
            (!self.replaced.contains(word)).then_some(word)
        });
        bundled.or_else(|| {
            self.inflections
                .get(&(lemma, tag.to_owned()))
                .map(String::as_str)
        })
    }
}

/// The most lookups [`Lexicon`] remembers.
const CACHE_LIMIT: usize = 50_000;

/// Lexicon keys treat a curly apostrophe as a straight one.
fn normalize(word: &str) -> String {
    word.replace('’', "'")
}
