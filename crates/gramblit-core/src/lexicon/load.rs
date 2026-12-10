//! Parsing lexicon files and building a [`Lexicon`].

use std::collections::{HashMap, HashSet};

use super::guess::Guesser;
use super::{Lexicon, Reading, normalize};
use crate::error::DataError;

const BUNDLED: &str = include_str!("../../../../data/en/lexicon.txt");

/// The Penn Treebank tags (see `docs/text-model.md` § Part-of-speech tags).
const PENN: &[&str] = &[
    "CC", "CD", "DT", "EX", "FW", "IN", "JJ", "JJR", "JJS", "LS", "MD", "NN", "NNS", "NNP", "NNPS",
    "PDT", "POS", "PRP", "PRP$", "RB", "RBR", "RBS", "RP", "SYM", "TO", "UH", "VB", "VBD", "VBG",
    "VBN", "VBP", "VBZ", "WDT", "WP", "WP$", "WRB",
];

/// Collects lexicon files in load order, then builds a [`Lexicon`].
#[derive(Debug, Default)]
pub struct LexiconBuilder {
    /// Words in the order they first appeared, for a deterministic inflection index.
    order: Vec<String>,
    words: HashMap<String, Vec<Reading>>,
}

impl LexiconBuilder {
    /// A builder holding the bundled lexicon.
    pub fn bundled() -> Self {
        let mut b = Self::default();
        b.add("lexicon.txt", BUNDLED)
            .expect("the bundled lexicon is valid (checked by a test)");
        b
    }

    /// Adds a file in `lexicon.txt` format. `name` is used in error messages.
    ///
    /// Lines are `word<TAB>lemma<TAB>TAG[,TAG...]`; `#` starts a comment line.
    /// A line starting with `!` drops every reading the word had from earlier files.
    pub fn add(&mut self, name: &str, text: &str) -> Result<(), DataError> {
        let mut replaced_here = HashSet::new();
        for (i, line) in text.lines().enumerate() {
            let err = |column: usize, message: String| DataError {
                file: name.to_owned(),
                line: i + 1,
                column,
                message,
            };
            let line = line.trim_end_matches('\r');
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            let [word, lemma, tags] = fields[..] else {
                let msg = format!("expected 3 tab-separated fields, found {}", fields.len());
                return Err(err(1, msg));
            };
            let (word, replace) = match word.strip_prefix('!') {
                Some(w) => (w, true),
                None => (word, false),
            };
            if word.is_empty() || lemma.is_empty() {
                return Err(err(1, "empty word or lemma".into()));
            }
            let tags_col = line.len() - tags.len() + 1;
            let tags = parse_tags(tags).map_err(|m| err(tags_col, m))?;
            let word = normalize(word);
            if replace && replaced_here.insert(word.clone()) {
                self.words.remove(&word);
            }
            self.insert(
                word,
                Reading {
                    lemma: lemma.to_owned(),
                    tags,
                },
            );
        }
        Ok(())
    }

    fn insert(&mut self, word: String, reading: Reading) {
        let readings = self.words.entry(word.clone()).or_insert_with(|| {
            self.order.push(word);
            Vec::new()
        });
        readings.push(reading);
    }

    pub fn build(self) -> Lexicon {
        let mut inflections = HashMap::new();
        for word in &self.order {
            for r in self.words.get(word).into_iter().flatten() {
                for tag in &r.tags {
                    inflections
                        .entry((r.lemma.to_lowercase(), tag.clone()))
                        .or_insert_with(|| word.clone());
                }
            }
        }
        Lexicon {
            words: self.words,
            inflections,
            guesser: Guesser::bundled(),
        }
    }
}

/// Comma-separated tags, each a Penn tag or Penn tags joined with `+`.
pub(crate) fn parse_tags(field: &str) -> Result<Vec<String>, String> {
    let mut tags = Vec::new();
    for tag in field.split(',').map(str::trim) {
        if tag.is_empty() || !tag.split('+').all(|t| PENN.contains(&t)) {
            return Err(format!("unknown tag \"{tag}\""));
        }
        if !tags.iter().any(|t| t == tag) {
            tags.push(tag.to_owned());
        }
    }
    Ok(tags)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lexicon(extra: &str) -> Lexicon {
        let mut b = LexiconBuilder::bundled();
        b.add("extra.txt", extra).unwrap();
        b.build()
    }

    fn tags(lex: &Lexicon, word: &str) -> Vec<String> {
        lex.lookup(word)
            .unwrap_or_default()
            .into_iter()
            .flat_map(|r| r.tags)
            .collect()
    }

    #[test]
    fn bundled_lexicon_parses() {
        LexiconBuilder::bundled().build();
    }

    #[test]
    fn lookup_as_written_then_lowercase_then_last_hyphen_part() {
        let lex = lexicon("");
        assert_eq!(tags(&lex, "ran"), ["VBD"]);
        assert_eq!(tags(&lex, "The"), ["DT"]);
        assert_eq!(tags(&lex, "don’t"), ["VBP+RB"]);
        let r = lex.lookup("well-known").unwrap();
        assert_eq!(
            (r[0].lemma.as_str(), r[0].tags.as_slice()),
            ("well-know", &["VBN".to_owned()][..])
        );
        assert!(lex.lookup("zzyzx").is_none());
    }

    #[test]
    fn lines_for_one_word_combine() {
        let lex = lexicon("ran\tran\tNN\n");
        let lemmas: Vec<String> = lex
            .lookup("ran")
            .unwrap()
            .into_iter()
            .map(|r| r.lemma)
            .collect();
        assert_eq!(lemmas, ["run", "ran"]);
        assert_eq!(tags(&lex, "ran"), ["VBD", "NN"]);
    }

    #[test]
    fn bang_replaces_earlier_files_but_not_its_own_lines() {
        let lex = lexicon("!lead\tlead\tVB,VBP\nlead\tlead\tNN\n");
        assert_eq!(tags(&lex, "lead"), ["VB", "VBP", "NN"]);
        assert_eq!(lex.inflect("lead", "VBD"), Some("led"));
    }

    #[test]
    fn inflect_finds_the_first_word_with_lemma_and_tag() {
        let lex = lexicon("");
        assert_eq!(lex.inflect("go", "VBD"), Some("went"));
        assert_eq!(lex.inflect("go", "VBN"), Some("gone"));
        assert_eq!(lex.inflect("child", "NNS"), Some("children"));
        assert_eq!(lex.inflect("be", "VBZ"), Some("is"));
        assert_eq!(lex.inflect("go", "NN"), None);
    }

    #[test]
    fn errors_name_file_line_and_column() {
        let mut b = LexiconBuilder::default();
        let e = b
            .add("mine.txt", "# c\nok\tok\tNN\nbad\tbad\tNN,XX\n")
            .unwrap_err();
        assert_eq!(e.to_string(), "mine.txt:3:9: error: unknown tag \"XX\"");
        let e = b.add("mine.txt", "two\tfields\n").unwrap_err();
        assert_eq!((e.line, e.column), (1, 1));
    }
}
