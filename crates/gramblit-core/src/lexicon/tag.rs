//! Tagging a sentence's tokens: lexicon lookup, guessing, and fixed tags for
//! numbers, punctuation, and opaque tokens.

use super::Lexicon;
use crate::text::Sentence;
use crate::text::token::TokenKind;

/// What a token is: every tag and lemma it could have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Analysis {
    /// In order of first appearance, without duplicates.
    pub(crate) tags: Vec<String>,
    pub(crate) lemmas: Vec<String>,
}

/// One analysis per token of `sentence`, whose offsets index `prose`.
pub(crate) fn tag_sentence(lex: &Lexicon, prose: &str, sentence: &Sentence) -> Vec<Analysis> {
    let first_word = sentence
        .tokens
        .iter()
        .position(|t| matches!(t.kind, TokenKind::Word | TokenKind::Number { .. }));
    sentence
        .tokens
        .iter()
        .enumerate()
        .map(|(i, t)| analyze(lex, t.kind, t.text(prose), Some(i) == first_word))
        .collect()
}

fn analyze(lex: &Lexicon, kind: TokenKind, text: &str, first_word: bool) -> Analysis {
    let fixed = |tag: &str| Analysis {
        tags: vec![tag.to_owned()],
        lemmas: vec![text.to_owned()],
    };
    match kind {
        TokenKind::Number { ordinal: false } => fixed("CD"),
        TokenKind::Number { ordinal: true } => fixed("JJ"),
        TokenKind::Opaque => fixed("SYM"),
        TokenKind::Punct => fixed(punct_tag(text)),
        TokenKind::Word => word(lex, text, first_word),
    }
}

fn word(lex: &Lexicon, text: &str, first_word: bool) -> Analysis {
    let mut a = Analysis {
        tags: Vec::new(),
        lemmas: Vec::new(),
    };
    match lex.lookup(text) {
        Some(readings) => {
            for r in readings {
                push_new(&mut a.lemmas, r.lemma);
                for t in r.tags {
                    push_new(&mut a.tags, t);
                }
            }
        }
        None => {
            a.tags = lex.guesser.guess(text, first_word).to_vec();
            let proper = a.tags.iter().any(|t| t.starts_with("NNP"));
            a.lemmas = vec![if proper {
                text.to_owned()
            } else {
                text.to_lowercase()
            }];
        }
    }
    a
}

fn push_new(v: &mut Vec<String>, s: String) {
    if !v.contains(&s) {
        v.push(s);
    }
}

/// Penn punctuation tags. See `docs/text-model.md` § Part-of-speech tags.
fn punct_tag(mark: &str) -> &'static str {
    match mark {
        "." | "!" | "?" | "…" => ".",
        "," => ",",
        ":" | ";" | "-" | "--" | "---" | "..." | "–" | "—" => ":",
        "(" | "[" | "{" => "(",
        ")" | "]" | "}" => ")",
        "\"" | "'" | "“" | "”" | "‘" | "’" | "«" | "»" | "`" => "\"",
        _ => "SYM",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexicon::LexiconBuilder;
    use crate::markup::{InputFormat, filter};
    use crate::text::{Abbreviations, analyze as split};

    fn tagged(src: &str) -> Vec<(String, String)> {
        let lex = LexiconBuilder::bundled().build();
        let prose = filter(src, InputFormat::Text, &Default::default());
        let paras = split(&prose, &Abbreviations::bundled());
        let s = &paras[0].sentences[0];
        s.tokens
            .iter()
            .zip(tag_sentence(&lex, &prose.text, s))
            .map(|(t, a)| (t.text(&prose.text).to_owned(), a.tags.join(",")))
            .collect()
    }

    #[test]
    fn tags_words_numbers_punctuation_and_opaque_tokens() {
        let got = tagged("\"The Blorp ran 3 miles on the 2nd; see https://x.org.");
        let want = [
            ("\"", "\""),
            ("The", "DT"),
            ("Blorp", "NNP"),
            ("ran", "VBD"),
            ("3", "CD"),
            ("miles", "NNS,VBZ"),
            ("on", "IN,RB,RP"),
            ("the", "DT"),
            ("2nd", "JJ"),
            (";", ":"),
            ("see", "VB,VBP"),
            ("https://x.org", "SYM"),
            (".", "."),
        ];
        let want: Vec<(String, String)> = want
            .iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect();
        assert_eq!(got, want);
    }

    #[test]
    fn first_word_is_not_taken_as_a_proper_noun() {
        assert_eq!(tagged("Blorps happen.")[0].1, "NNS,VBZ");
    }

    #[test]
    fn lemmas_combine_across_readings() {
        let lex = LexiconBuilder::bundled().build();
        let a = analyze(&lex, TokenKind::Word, "it's", false);
        assert_eq!(a.tags, ["PRP+VBZ"]);
        assert_eq!(a.lemmas, ["be", "have"]);
        let a = analyze(&lex, TokenKind::Word, "Zorbing", false);
        assert_eq!(a.lemmas, ["Zorbing"]);
        let a = analyze(&lex, TokenKind::Word, "zorbing", false);
        assert_eq!(a.lemmas, ["zorbing"]);
    }
}
