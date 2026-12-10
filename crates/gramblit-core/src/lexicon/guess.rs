//! Tags for words that aren't in the lexicon, from `data/en/guess.toml`.

use serde::Deserialize;

const BUNDLED: &str = include_str!("../../../../data/en/guess.toml");

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Guesser {
    default: Vec<String>,
    capitalized: Vec<String>,
    suffix: Vec<Suffix>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Suffix {
    ends: String,
    tags: Vec<String>,
    min_length: usize,
}

impl Guesser {
    pub(super) fn bundled() -> Self {
        let mut g: Self =
            toml::from_str(BUNDLED).expect("the bundled guess.toml is valid (checked by a test)");
        for s in &mut g.suffix {
            s.ends = s.ends.to_lowercase();
        }
        g
    }

    /// Tags for an unknown word. `first_word` says whether it starts its sentence.
    pub(super) fn guess(&self, word: &str, first_word: bool) -> &[String] {
        if !first_word && word.starts_with(char::is_uppercase) {
            return &self.capitalized;
        }
        let lower = word.to_lowercase().replace('’', "'");
        let len = lower.chars().count();
        self.suffix
            .iter()
            .find(|s| len >= s.min_length && lower.ends_with(&s.ends))
            .map_or(&self.default, |s| &s.tags)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suffixes_shape_and_default() {
        let g = Guesser::bundled();
        let cases = [
            ("blorply", false, "RB"),
            ("blorped", false, "VBD,VBN,JJ"),
            ("blorping", false, "VBG,NN,JJ"),
            ("blorps", false, "NNS,VBZ"),
            ("blorpass", false, "NN"),
            ("blorpus", false, "NN"),
            ("Sam’s", true, "NN+POS"),
            ("Blorp", false, "NNP"),
            ("Blorps", true, "NNS,VBZ"),
            ("blorp", false, "NN"),
            ("ly", false, "NN"),
        ];
        for (word, first, want) in cases {
            assert_eq!(g.guess(word, first).join(","), want, "{word}");
        }
    }
}
