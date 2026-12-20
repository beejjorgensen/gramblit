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
    pub(crate) clause_start: Option<bool>,
    pub(crate) sentence_end: Option<bool>,
    pub(crate) verb_number: Option<Number>,
    pub(crate) case_sensitive: bool,
    pub(crate) not: bool,
    pub(crate) min: usize,
    pub(crate) max: usize,
    pub(crate) skip: usize,
    pub(crate) mark: bool,
}

/// The grammatical number a finite verb form shows, for `verb_number`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Number {
    Singular,
    Plural,
}

impl Number {
    /// The number `t` shows for certain as a finite verb, if any: *is, was, has, goes,
    /// doesn't* are singular; *are, were, have, go, don't* are plural. A form that could
    /// also be a past tense or participle (*put, come*) shows no number, nor does *am*.
    pub(crate) fn of(t: &TokenView) -> Option<Number> {
        match t.lower.as_str() {
            "was" | "wasn't" => return Some(Number::Singular),
            "were" | "weren't" => return Some(Number::Plural),
            "am" => return None,
            _ => {}
        }
        let has = |tag: &str| t.tags.iter().any(|t| t == tag);
        if has("VBZ") || has("VBZ+RB") {
            Some(Number::Singular)
        } else if (has("VBP") || has("VBP+RB")) && !has("VBD") && !has("VBN") {
            Some(Number::Plural)
        } else {
            None
        }
    }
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
    /// The first word of a sentence or clause: see [`CLAUSE_OPENERS`].
    pub(crate) clause_start: bool,
    /// The last word of its sentence, ignoring punctuation after it.
    pub(crate) last_word: bool,
    /// Prose offsets.
    pub(crate) range: Range<usize>,
}

impl Tokens {
    pub(crate) fn new(prose: &str, sentence: &Sentence, analyses: Vec<Analysis>) -> Self {
        let is_word = |t: &crate::text::token::Token| {
            matches!(
                t.kind,
                TokenKind::Word | TokenKind::Number { .. } | TokenKind::Opaque
            )
        };
        let first = sentence.tokens.iter().position(is_word);
        let last = sentence.tokens.iter().rposition(is_word);
        let mut items: Vec<TokenView> = sentence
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
                    clause_start: false,
                    last_word: Some(i) == last,
                    range: t.range.clone(),
                }
            })
            .collect();
        mark_clause_starts(&mut items);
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

/// Words after which a clause starts.
/// Not *since, after, before, until, as*: they're also prepositions, and English inverts after
/// them (*After the meal are speeches*).
const CLAUSE_OPENERS: [&str; 13] = [
    "because", "although", "though", "when", "whenever", "while", "whereas", "if", "unless",
    "that", "which", "who", "whom",
];

/// Coordinators that start a clause after a comma. Not *and*/*or*, which end lists
/// (*the cat, the bird, and the dog are*).
const CLAUSE_COORDINATORS: [&str; 3] = ["but", "yet", "so"];

/// Sets `clause_start` on the first word, and on each word after `;`, `:`, a word in
/// [`CLAUSE_OPENERS`], a comma plus a word in [`CLAUSE_COORDINATORS`], or a comma ending an
/// introductory phrase: one with no finite verb since the clause started (*Yesterday, the
/// students*). A word right after a determiner or a preposition isn't counted as a finite verb.
pub(crate) fn mark_clause_starts(items: &mut [TokenView]) {
    let mut finite_seen = false;
    for i in 0..items.len() {
        let prev = |k: usize| i.checked_sub(k).map(|j| items[j].lower.as_str());
        let opens = match prev(1) {
            None => false,
            Some(";" | ":") => true,
            // Not on a coordinator: in "small, but the dogs", the clause starts after "but".
            Some(",") => !finite_seen && !items[i].tags.iter().any(|t| t == "CC"),
            Some(w) if CLAUSE_OPENERS.contains(&w) => true,
            Some(w) => CLAUSE_COORDINATORS.contains(&w) && prev(2) == Some(","),
        };
        let t = &mut items[i];
        t.clause_start =
            t.first_word || (opens && matches!(t.kind, TokenKind::Word | TokenKind::Number { .. }));
        if t.clause_start {
            finite_seen = false;
        }
        finite_seen |= is_finite_verb(&items[i]) && !(i > 0 && rules_out_verb(&items[i - 1]));
    }
}

/// Whether the word after `t` can't be a finite verb, even if it could be on its own: `t` is
/// only a determiner or possessive (*the long meeting*), or a preposition that can't be a verb
/// (*after lunch*, *from Japan*). Not *that*, which may end a clause (*so that works*).
fn rules_out_verb(t: &TokenView) -> bool {
    let only_det = !t.tags.is_empty() && t.tags.iter().all(|tag| tag == "DT" || tag == "PRP$");
    let preposition = t.tags.iter().any(|tag| tag == "IN")
        && !t
            .tags
            .iter()
            .any(|tag| tag.starts_with("VB") || tag.starts_with("MD"))
        && t.lower != "that";
    only_det || preposition
}

/// Whether `t` may be a finite verb: a present, past, or modal tag, alone or in a contraction
/// (*isn't*, *it's*). A past that may be a participle (*tired*) doesn't count.
fn is_finite_verb(t: &TokenView) -> bool {
    let participle = t.tags.iter().any(|tag| tag == "VBN");
    t.tags.iter().any(|tag| {
        tag.split('+').any(|part| match part {
            "VBZ" | "VBP" | "MD" => true,
            "VBD" => !participle,
            _ => false,
        })
    })
}

/// Curly quotes count as straight ones when matching.
pub(crate) fn normalize_quotes(s: &str) -> String {
    s.replace(['‘', '’'], "'").replace(['“', '”'], "\"")
}
