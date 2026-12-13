//! Sentence splitting within a paragraph.

use std::collections::HashSet;
use std::ops::Range;

use super::push_trimmed;

const BUNDLED: &str = include_str!("../../../../data/en/abbreviations.txt");

/// Abbreviations that don't end a sentence, such as `e.g.` and `Dr.`. Matching ignores case.
#[derive(Debug, Default)]
pub(crate) struct Abbreviations {
    words: HashSet<String>,
}

impl Abbreviations {
    /// The bundled list.
    pub(crate) fn bundled() -> Self {
        let mut a = Self::default();
        a.add(BUNDLED);
        a
    }

    /// Adds entries from a file in `abbreviations.txt` format: one per line, `#` comments.
    pub(crate) fn add(&mut self, list: &str) {
        for line in list.lines() {
            let word = line.split('#').next().unwrap_or("").trim();
            if !word.is_empty() {
                self.words.insert(word.to_lowercase());
            }
        }
    }

    /// Whether `text` ends with an abbreviation: its last whitespace-separated word,
    /// without leading brackets or quotes.
    fn ends_with_one(&self, text: &str) -> bool {
        let last = text.rsplit(char::is_whitespace).next().unwrap_or("");
        let word = last.trim_start_matches(|c: char| is_opener(c) || c == '(' || c == '[');
        self.words.contains(&word.to_lowercase())
    }
}

/// Sentence ranges within `text` (a paragraph), trimmed of whitespace.
///
/// A sentence ends after `.`, `!`, `?`, or `…` (and any closing quotes or brackets) when
/// whitespace follows and then an uppercase letter, a digit, an opening quote, or the end.
/// A single `.` that ends an abbreviation doesn't end a sentence.
/// A lowercase word also starts a new sentence, unless the terminator is an ellipsis or the
/// word before a single `.` looks like an abbreviation (one letter, or periods inside it), or
/// the terminator is a `?` or `!` inside closing quotes, as in dialogue (`"Stop!" she said`).
pub(super) fn split(text: &str, abbrevs: &Abbreviations) -> Vec<Range<usize>> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let at = |i: usize| chars.get(i).map_or(text.len(), |&(pos, _)| pos);
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < chars.len() {
        let (pos, c) = chars[i];
        if !is_terminator(c) {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < chars.len() && is_terminator(chars[j].1) {
            j += 1;
        }
        let single_period = c == '.' && j == i + 1;
        let ellipsis = chars[i..j].iter().any(|x| x.1 == '…') || (j - i >= 2 && c == '.');
        let asks = chars[i..j].iter().any(|x| matches!(x.1, '?' | '!'));
        let closers_from = j;
        while j < chars.len() && is_closer(chars[j].1) {
            j += 1;
        }
        // Dialogue: `"Where?" he asked.` A quoted question or exclamation goes on.
        let dialogue = asks && chars[closers_from..j].iter().any(|x| is_quote(x.1));
        let mut k = j;
        while k < chars.len() && chars[k].1.is_whitespace() {
            k += 1;
        }
        let ends = match chars.get(k) {
            None => true,
            Some(_) if k == j => false,
            Some(&(_, next)) if next.is_lowercase() => {
                !ellipsis && !dialogue && !(single_period && looks_abbreviated(&text[start..pos]))
            }
            Some(&(_, next)) => next.is_uppercase() || next.is_ascii_digit() || is_opener(next),
        };
        if ends && !(single_period && abbrevs.ends_with_one(&text[start..=pos])) {
            push_trimmed(text, start..at(j), &mut out);
            start = at(k);
        }
        i = j;
    }
    push_trimmed(text, start..text.len(), &mut out);
    out
}

/// Whether the last word of `before` (which stops just short of a period) is a single letter
/// or has periods inside it, like an initial or `a.m`.
fn looks_abbreviated(before: &str) -> bool {
    let word = before.rsplit(char::is_whitespace).next().unwrap_or("");
    let word = word.trim_start_matches(|c: char| !c.is_alphanumeric());
    word.chars().count() == 1 || word.contains('.')
}

fn is_terminator(c: char) -> bool {
    matches!(c, '.' | '!' | '?' | '…')
}

fn is_closer(c: char) -> bool {
    matches!(c, ')' | ']' | '}' | '"' | '\'' | '’' | '”' | '»')
}

fn is_quote(c: char) -> bool {
    matches!(c, '"' | '\'' | '’' | '”' | '»')
}

fn is_opener(c: char) -> bool {
    matches!(c, '"' | '\'' | '“' | '‘' | '«')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sentences(text: &str) -> Vec<&str> {
        split(text, &Abbreviations::bundled())
            .into_iter()
            .map(|r| &text[r])
            .collect()
    }

    #[test]
    fn splits_on_terminators_before_capitals_digits_and_quotes() {
        assert_eq!(
            sentences("One. Two! Three? 4 is next… \"Five,\" he said."),
            ["One.", "Two!", "Three?", "4 is next…", "\"Five,\" he said."]
        );
    }

    #[test]
    fn closing_quotes_and_brackets_stay_with_the_sentence() {
        assert_eq!(
            sentences("He said \"stop.\" Then he left (quietly.) Done?!"),
            ["He said \"stop.\"", "Then he left (quietly.)", "Done?!"]
        );
    }

    #[test]
    fn no_split_without_space() {
        assert_eq!(
            sentences("Pi is 3.14 and x.com is a site"),
            ["Pi is 3.14 and x.com is a site"]
        );
    }

    #[test]
    fn lowercase_starts_a_sentence_except_after_abbreviations_and_ellipses() {
        assert_eq!(
            sentences(
                "The end. then more! and? fine. At 5 p.m. we ate with J. smith, e.g. bob… and so on."
            ),
            [
                "The end.",
                "then more!",
                "and?",
                "fine.",
                "At 5 p.m. we ate with J. smith, e.g. bob… and so on.",
            ]
        );
        assert_eq!(sentences("Wait... no."), ["Wait... no."]);
        assert_eq!(
            sentences(
                "\"Where?\" he asked. \u{201C}Stop!\u{201D} she said. \"Go.\" then it ended."
            ),
            [
                "\"Where?\" he asked.",
                "\u{201C}Stop!\u{201D} she said.",
                "\"Go.\"",
                "then it ended."
            ]
        );
        assert_eq!(
            sentences("We left (why?) then it rained."),
            ["We left (why?)", "then it rained."]
        );
    }

    #[test]
    fn abbreviations_do_not_end_sentences() {
        assert_eq!(
            sentences("See Dr. Smith (e.g. Tuesday). Bring fruit, etc. Then go."),
            [
                "See Dr. Smith (e.g. Tuesday).",
                "Bring fruit, etc. Then go."
            ]
        );
    }

    #[test]
    fn ellipsis_as_three_periods() {
        assert_eq!(sentences("Wait... What?"), ["Wait...", "What?"]);
    }

    #[test]
    fn user_abbreviations_add_to_the_list() {
        let mut a = Abbreviations::bundled();
        a.add("# mine\nApprox.\nfig.  # figures\nsec.\n");
        let text = "See sec. Four.";
        assert_eq!(split(text, &a).len(), 1);
    }
}
