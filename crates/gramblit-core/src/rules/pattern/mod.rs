//! Token patterns (see `docs/rules.md` § Token patterns): compiled elements, the token view
//! they match against, and the matcher.

pub(crate) mod compile;
mod matcher;

use std::ops::Range;

use regex::Regex;

use crate::lexicon::tag::Analysis;
use crate::text::Sentence;
use crate::text::token::TokenKind;

pub(crate) use compile::compile;
pub(crate) use matcher::Match;

#[derive(Debug, Clone)]
pub(crate) struct Pattern {
    pub(crate) elements: Vec<Element>,
}

#[derive(Debug, Clone)]
pub(crate) struct Element {
    pub(crate) word: Option<String>,
    pub(crate) words: Option<Vec<String>>,
    pub(crate) regex: Option<Regex>,
    /// Lowercase.
    pub(crate) lemma: Option<Vec<String>>,
    pub(crate) pos: Option<Regex>,
    /// No tag may match.
    pub(crate) pos_not: Option<Regex>,
    /// 0-based index of an earlier element.
    pub(crate) same_as: Option<usize>,
    pub(crate) sentence_start: Option<bool>,
    pub(crate) case_sensitive: bool,
    pub(crate) not: bool,
    pub(crate) min: usize,
    pub(crate) max: usize,
    pub(crate) skip: usize,
    pub(crate) mark: bool,
}

/// A sentence's tokens as patterns see them.
#[derive(Debug)]
pub(crate) struct Tokens {
    pub(crate) items: Vec<TokenView>,
}

#[derive(Debug, Clone)]
pub(crate) struct TokenView {
    pub(crate) kind: TokenKind,
    /// The text with curly quotes made straight.
    pub(crate) text: String,
    pub(crate) lower: String,
    pub(crate) tags: Vec<String>,
    /// Lowercase.
    pub(crate) lemmas: Vec<String>,
    pub(crate) first_word: bool,
    /// Prose offsets.
    pub(crate) range: Range<usize>,
}

impl Tokens {
    pub(crate) fn new(prose: &str, sentence: &Sentence, analyses: Vec<Analysis>) -> Self {
        let first = sentence.tokens.iter().position(|t| {
            matches!(
                t.kind,
                TokenKind::Word | TokenKind::Number { .. } | TokenKind::Opaque
            )
        });
        let items = sentence
            .tokens
            .iter()
            .zip(analyses)
            .enumerate()
            .map(|(i, (t, a))| {
                let text = normalize_quotes(t.text(prose));
                TokenView {
                    kind: t.kind,
                    lower: text.to_lowercase(),
                    text,
                    tags: a.tags,
                    lemmas: a.lemmas.iter().map(|l| l.to_lowercase()).collect(),
                    first_word: Some(i) == first,
                    range: t.range.clone(),
                }
            })
            .collect();
        Self { items }
    }

    /// Prose range covering tokens `range` (empty at the first token's start if `range` is empty).
    pub(crate) fn prose_range(&self, range: Range<usize>) -> Range<usize> {
        if range.is_empty() {
            let at = self.items.get(range.start).map_or_else(
                || self.items.last().map_or(0, |t| t.range.end),
                |t| t.range.start,
            );
            return at..at;
        }
        self.items[range.start].range.start..self.items[range.end - 1].range.end
    }
}

/// Curly quotes count as straight ones when matching.
pub(crate) fn normalize_quotes(s: &str) -> String {
    s.replace(['‘', '’'], "'").replace(['“', '”'], "\"")
}
