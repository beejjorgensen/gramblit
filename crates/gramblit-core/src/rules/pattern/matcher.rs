//! Greedy, backtracking pattern matching over a sentence's tokens.

use std::ops::Range;

use super::{Element, Number, Pattern, TokenView, Tokens};

/// Search effort per start position before giving up, so a pathological pattern can't hang.
const STEP_LIMIT: usize = 20_000;

/// A match: the token range it covers, and the tokens each element took.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Match {
    pub(crate) tokens: Range<usize>,
    pub(crate) elements: Vec<Range<usize>>,
}

impl Match {
    /// Tokens from the first to the last marked element that took any, or the whole match.
    pub(crate) fn marked(&self, pattern: &Pattern) -> Range<usize> {
        let marked: Vec<&Range<usize>> = pattern
            .elements
            .iter()
            .zip(&self.elements)
            .filter(|(e, r)| e.mark && !r.is_empty())
            .map(|(_, r)| r)
            .collect();
        match (marked.first(), marked.last()) {
            (Some(first), Some(last)) => first.start..last.end,
            _ => self.tokens.clone(),
        }
    }
}

impl Pattern {
    /// Non-overlapping matches, earliest first. Each is the longest match at its start.
    pub(crate) fn find_all(&self, toks: &Tokens) -> Vec<Match> {
        let mut out = Vec::new();
        let mut start = 0;
        while start < toks.items.len() {
            match self.longest_at(toks, start) {
                Some(m) => {
                    start = m.tokens.end;
                    out.push(m);
                }
                None => start += 1,
            }
        }
        out
    }

    /// The lowercase words this pattern's first token must be, if its first element
    /// requires one of a few words (see `AltIndex`).
    pub(crate) fn first_words(&self) -> Option<&[String]> {
        let e = self.elements.first()?;
        if e.min == 0 || e.skip > 0 || e.not || e.case_sensitive {
            return None;
        }
        match (&e.word, &e.words) {
            (Some(w), _) => Some(std::slice::from_ref(w)),
            (None, Some(ws)) => Some(ws),
            (None, None) => None,
        }
    }

    /// Whether any match of this pattern overlaps the tokens `range`.
    pub(crate) fn overlaps(&self, toks: &Tokens, range: &Range<usize>) -> bool {
        (0..range.end).any(|s| {
            self.longest_at(toks, s)
                .is_some_and(|m| m.tokens.start < range.end && range.start < m.tokens.end)
        })
    }

    /// The longest non-empty match starting at token `start`.
    pub(crate) fn longest_at(&self, toks: &Tokens, start: usize) -> Option<Match> {
        // Most patterns fail on their first token: check it before setting up a search.
        if let Some(e) = self.elements.first()
            && e.min > 0
            && e.skip == 0
            && !toks
                .items
                .get(start)
                .is_some_and(|t| element_matches(e, t, |_| false))
        {
            return None;
        }
        let mut search = Search {
            pattern: self,
            toks: &toks.items,
            assigned: Vec::with_capacity(self.elements.len()),
            best: None,
            steps: 0,
        };
        search.go(0, start);
        search.best.filter(|m| m.tokens.end > start).map(|mut m| {
            m.tokens.start = start;
            m
        })
    }
}

struct Search<'a> {
    pattern: &'a Pattern,
    toks: &'a [TokenView],
    assigned: Vec<Range<usize>>,
    best: Option<Match>,
    steps: usize,
}

impl Search<'_> {
    fn go(&mut self, el: usize, pos: usize) {
        self.steps += 1;
        if self.steps > STEP_LIMIT {
            return;
        }
        let Some(e) = self.pattern.elements.get(el) else {
            if self.best.as_ref().is_none_or(|b| pos > b.tokens.end) {
                self.best = Some(Match {
                    tokens: 0..pos,
                    elements: self.assigned.clone(),
                });
            }
            return;
        };
        let max_skip = e.skip.min(self.toks.len() - pos);
        for skip in 0..=max_skip {
            let start = pos + skip;
            let mut n = 0;
            while n < e.max && start + n < self.toks.len() && self.matches(e, start + n) {
                n += 1;
            }
            for count in (e.min..=n).rev() {
                self.assigned.push(start..start + count);
                self.go(el + 1, start + count);
                self.assigned.pop();
            }
        }
    }

    fn matches(&self, e: &Element, i: usize) -> bool {
        let t = &self.toks[i];
        let same = |earlier: usize| {
            self.assigned
                .get(earlier)
                .and_then(|r| r.clone().last())
                .is_some_and(|j| self.toks[j].lower == t.lower)
        };
        element_matches(e, t, same)
    }
}

/// Whether token `t` meets element `e`; `same` answers `same_as`. Cheap tests come first.
fn element_matches(e: &Element, t: &TokenView, same: impl Fn(usize) -> bool) -> bool {
    let text = if e.case_sensitive { &t.text } else { &t.lower };
    let ok = e.sentence_start.is_none_or(|s| s == t.first_word)
        && e.clause_start.is_none_or(|s| s == t.clause_start)
        && e.sentence_end.is_none_or(|s| s == t.last_word)
        && e.word.as_ref().is_none_or(|w| w == text)
        && e.words.as_ref().is_none_or(|ws| ws.contains(text))
        && e.regex.as_ref().is_none_or(|r| r.is_match(&t.text))
        && e.lemma
            .as_ref()
            .is_none_or(|ls| t.lemmas.iter().any(|l| ls.contains(l)))
        && e.pos
            .as_ref()
            .is_none_or(|p| t.tags.iter().any(|tag| p.is_match(tag)))
        && e.pos_not
            .as_ref()
            .is_none_or(|p| !t.tags.iter().any(|tag| p.is_match(tag)))
        && e.same_as.is_none_or(same)
        && e.verb_number.is_none_or(|n| Number::of(t) == Some(n));
    ok != e.not
}

#[cfg(test)]
#[allow(
    clippy::single_range_in_vec_init,
    reason = "comparing lists of token ranges"
)]
mod tests {
    use super::super::compile;
    use super::*;
    use crate::rules::schema::ElementDef;

    /// Tokens from words separated by spaces, each tagged `tag/lemma` if given as `word/TAG/lemma`.
    fn toks(s: &str) -> Tokens {
        let mut pos = 0;
        let mut items: Vec<TokenView> = s
            .split(' ')
            .enumerate()
            .map(|(i, w)| {
                let mut parts = w.split('/');
                let text = parts.next().unwrap().to_owned();
                let tags = parts
                    .next()
                    .map(|t| t.split(',').map(String::from).collect())
                    .unwrap_or_default();
                let lemma = parts.next().unwrap_or(&text).to_lowercase();
                let range = pos..pos + text.len();
                pos += text.len() + 1;
                TokenView {
                    kind: crate::text::token::TokenKind::Word,
                    lower: text.to_lowercase(),
                    text,
                    tags,
                    lemmas: vec![lemma],
                    first_word: i == 0,
                    clause_start: false,
                    last_word: false,
                    range,
                }
            })
            .collect();
        if let Some(t) = items.last_mut() {
            t.last_word = true;
        }
        super::super::mark_clause_starts(&mut items);
        Tokens { items }
    }

    fn pattern(toml_src: &str) -> Pattern {
        #[derive(serde::Deserialize)]
        struct P {
            p: Vec<ElementDef>,
        }
        let p: P = toml::from_str(&format!("p = {toml_src}")).unwrap();
        compile(&p.p).unwrap()
    }

    fn spans(p: &Pattern, t: &Tokens) -> Vec<Range<usize>> {
        p.find_all(t).into_iter().map(|m| m.tokens).collect()
    }

    #[test]
    fn word_words_regex_and_case() {
        let t = toks("The cat sat on THE mat");
        assert_eq!(spans(&pattern(r#"[{ word = "the" }]"#), &t), [0..1, 4..5]);
        assert_eq!(
            spans(&pattern(r#"[{ word = "the", case_sensitive = true }]"#), &t),
            [] as [Range<usize>; 0]
        );
        assert_eq!(
            spans(&pattern(r#"[{ words = ["cat", "mat"] }]"#), &t),
            [1..2, 5..6]
        );
        assert_eq!(
            spans(&pattern(r#"[{ regex = "[cm]at" }]"#), &t),
            [1..2, 5..6]
        );
        assert_eq!(
            spans(&pattern(r#"[{ regex = "at" }]"#), &t),
            [] as [Range<usize>; 0],
            "regex is anchored"
        );
    }

    #[test]
    fn verb_number() {
        let t = toks("is/VBZ were/VBD don't/VBP+RB go/VB,VBP put/VBD,VBN,VBP am/VBP runs/NNS,VBZ");
        let sg = pattern(r#"[{ verb_number = "singular" }]"#);
        let pl = pattern(r#"[{ verb_number = "plural" }]"#);
        assert_eq!(spans(&sg, &t), [0..1, 6..7]);
        assert_eq!(
            spans(&pl, &t),
            [1..2, 2..3, 3..4],
            "a form that's also a past (put) shows no number, nor does am"
        );
    }

    /// Only a plain, required first word is indexed; anything else must be tried at every
    /// token, or a rule would silently stop matching.
    #[test]
    fn first_words_only_for_plain_required_words() {
        let words = |src: &str| pattern(src).first_words().map(<[String]>::to_vec);
        assert_eq!(words(r#"[{ word = "The" }]"#), Some(vec!["the".to_owned()]));
        assert_eq!(
            words(r#"[{ words = ["a", "An"] }, {}]"#),
            Some(vec!["a".to_owned(), "an".to_owned()])
        );
        for src in [
            r#"[{ word = "The", case_sensitive = true }]"#,
            r#"[{ word = "the", not = true }]"#,
            r#"[{ word = "the", min = 0 }, { word = "cat" }]"#,
            r#"[{ word = "the", skip = 1 }]"#,
            r#"[{ pos = "DT" }]"#,
        ] {
            assert_eq!(words(src), None, "{src}");
        }
    }

    #[test]
    fn pos_not() {
        let t = toks("He/PRP went/VBD/go and/CC ran/VBD,VBN/run home/NN");
        assert_eq!(
            spans(&pattern(r#"[{ pos = "VBD", pos_not = "VBN" }]"#), &t),
            [1..2]
        );
        assert_eq!(
            spans(&pattern(r#"[{ pos_not = "VB.*|NN" }]"#), &t),
            [0..1, 2..3],
            "pos_not alone"
        );
        assert_eq!(
            spans(&pattern(r#"[{ pos_not = "VB" }]"#), &t).len(),
            5,
            "pos_not is anchored"
        );
        assert_eq!(
            spans(
                &pattern(r#"[{ pos = "VBD", pos_not = "VBN", not = true }]"#),
                &t
            ),
            [0..1, 2..3, 3..4, 4..5],
            "not negates pos_not too"
        );
    }

    #[test]
    fn pos_lemma_not_and_sentence_start() {
        let t = toks("It/PRP was/VBD/be thrown/VBN/throw by/IN Sam/NNP");
        assert_eq!(
            spans(&pattern(r#"[{ lemma = "be" }, { pos = "VB[DN]" }]"#), &t),
            [1..3]
        );
        assert_eq!(
            spans(&pattern(r#"[{ pos = "VB" }]"#), &t),
            [] as [Range<usize>; 0],
            "pos is anchored"
        );
        assert_eq!(
            spans(&pattern(r#"[{ pos = "VB.*", not = true }]"#), &t),
            [0..1, 3..4, 4..5]
        );
        assert_eq!(
            spans(&pattern(r#"[{ sentence_start = true }]"#), &t),
            [0..1]
        );
        assert_eq!(
            spans(&pattern(r#"[{ lemma = ["throw", "sam"] }]"#), &t),
            [2..3, 4..5]
        );
    }

    #[test]
    fn clause_start_and_sentence_end() {
        let starts = |s: &str| spans(&pattern(r#"[{ clause_start = true }]"#), &toks(s));
        assert_eq!(starts("We left ; they stayed"), [0..1, 3..4]);
        assert_eq!(starts("I know that dogs bark"), [0..1, 3..4]);
        assert_eq!(starts("the house , which nobody saw"), [0..1, 3..4, 4..5]);
        assert_eq!(starts("small , but/CC the dogs bark"), [0..1, 3..4]);
        assert_eq!(
            starts("we/PRP like/VBP cats , dogs , and birds but fish"),
            [0..1],
            "not after a comma and \"and\", nor after \"but\" without a comma"
        );
        assert_eq!(starts("After the meal"), [0..1], "not after a preposition");
        assert_eq!(
            starts("Yesterday , the dogs ran/VBD , and so"),
            [0..1, 2..3],
            "after an introductory phrase with no finite verb, but not after the clause's verb"
        );
        assert_eq!(
            starts("Tired/VBD,VBN,JJ , the dogs"),
            [0..1, 2..3],
            "a past that may be a participle isn't finite"
        );
        assert_eq!(
            starts("In the/DT end/NN,VBP , the dogs"),
            [0..1, 4..5],
            "a word right after a determiner isn't a finite verb"
        );
        assert_eq!(starts("Then we/PRP end/NN,VBP , the dogs"), [0..1]);
        assert_eq!(
            starts("After/IN,RB lunch/NN,VBP , the dogs"),
            [0..1, 3..4],
            "nor is a word right after a preposition"
        );
        let t = toks("It was good");
        assert_eq!(spans(&pattern(r#"[{ sentence_end = true }]"#), &t), [2..3]);
    }

    #[test]
    fn repetition_is_greedy_and_backtracks() {
        let t = toks("was/VBD/be really/RB very/RB thrown/VBN");
        let p = pattern(r#"[{ lemma = "be" }, { pos = "RB", min = 0, max = 2 }, { pos = "VBN" }]"#);
        let m = p.longest_at(&t, 0).unwrap();
        assert_eq!(m.elements, [0..1, 1..3, 3..4]);
        // Backtracking: the RB run may not eat a token the next element needs.
        let p = pattern(r#"[{ pos = "RB|VBN", min = 1, max = 3 }, { pos = "VBN" }]"#);
        assert_eq!(p.longest_at(&t, 1).unwrap().elements, [1..3, 3..4]);
    }

    #[test]
    fn skip_and_empty_element() {
        let t = toks("could of course have");
        let p = pattern(r#"[{ word = "could" }, { word = "have", skip = 2 }]"#);
        assert_eq!(spans(&p, &t), [0..4]);
        let p = pattern(r#"[{ word = "could" }, { word = "have", skip = 1 }]"#);
        assert_eq!(spans(&p, &t), [] as [Range<usize>; 0]);
        assert_eq!(spans(&pattern(r#"[{ word = "of" }, {}]"#), &t), [1..3]);
    }

    #[test]
    fn same_as_ignores_case() {
        let t = toks("The the end end");
        let p = pattern(r#"[{}, { same_as = 1 }]"#);
        assert_eq!(spans(&p, &t), [0..2, 2..4]);
    }

    #[test]
    fn marked_span_and_overlap() {
        let t = toks("a a apple");
        let p = pattern(r#"[{ word = "a", mark = true }, { regex = "[aeiou].*" }]"#);
        let m = p.find_all(&t);
        assert_eq!(m.len(), 1, "earliest match wins over the overlapping one");
        assert_eq!(m[0].marked(&p), 0..1);
        let anti = pattern(r#"[{ word = "a" }, { word = "apple" }]"#);
        assert!(anti.overlaps(&t, &(0..2)));
        assert!(!anti.overlaps(&t, &(0..1)));
    }
}
