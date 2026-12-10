//! Prose → paragraphs → sentences → tokens. See `docs/text-model.md` § Sentences and tokens.
//! All offsets here are prose offsets; `markup::OffsetMap` maps them to the source.

mod sentence;
pub(crate) mod token;

use std::ops::Range;

use crate::markup::Prose;

pub(crate) use sentence::Abbreviations;
pub(crate) use token::Token;

#[derive(Debug)]
pub(crate) struct Paragraph {
    pub(crate) range: Range<usize>,
    pub(crate) sentences: Vec<Sentence>,
}

#[derive(Debug)]
pub(crate) struct Sentence {
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "used by the sentence-length builtin from stage 6")
    )]
    pub(crate) range: Range<usize>,
    pub(crate) tokens: Vec<Token>,
}

/// Splits prose into paragraphs, sentences, and tokens.
pub(crate) fn analyze(prose: &Prose, abbrevs: &Abbreviations) -> Vec<Paragraph> {
    paragraphs(&prose.text, &prose.breaks)
        .into_iter()
        .map(|range| {
            let text = &prose.text[range.clone()];
            let sentences = sentence::split(text, abbrevs)
                .into_iter()
                .map(|s| {
                    let range = range.start + s.start..range.start + s.end;
                    let tokens = token::tokenize(&prose.text[range.clone()], range.start);
                    Sentence { range, tokens }
                })
                .collect();
            Paragraph { range, sentences }
        })
        .collect()
}

/// Paragraph ranges: split at block breaks and at blank lines, with outer whitespace trimmed.
fn paragraphs(text: &str, breaks: &[usize]) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut bounds = vec![0];
    bounds.extend(breaks.iter().copied().filter(|&b| b > 0 && b < text.len()));
    bounds.push(text.len());
    for block in bounds.windows(2) {
        let mut start = block[0];
        let mut pos = block[0];
        for line in text[block[0]..block[1]].split_inclusive('\n') {
            if line.trim().is_empty() {
                push_trimmed(text, start..pos, &mut out);
                start = pos + line.len();
            }
            pos += line.len();
        }
        push_trimmed(text, start..block[1], &mut out);
    }
    out
}

/// Pushes `range` without its leading and trailing whitespace, unless nothing is left.
pub(crate) fn push_trimmed(text: &str, range: Range<usize>, out: &mut Vec<Range<usize>>) {
    let s = &text[range.clone()];
    let start = range.start + (s.len() - s.trim_start().len());
    let end = range.end - (s.len() - s.trim_end().len());
    if start < end {
        out.push(start..end);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markup::{InputFormat, filter};

    fn texts<'a>(text: &'a str, ranges: &[Range<usize>]) -> Vec<&'a str> {
        ranges.iter().map(|r| &text[r.clone()]).collect()
    }

    #[test]
    fn paragraphs_split_on_blank_lines_including_crlf() {
        let text = "One.\r\nStill one.\r\n  \r\n\r\nTwo.\n\n\nThree.\n";
        assert_eq!(
            texts(text, &paragraphs(text, &[])),
            ["One.\r\nStill one.", "Two.", "Three."]
        );
    }

    #[test]
    fn paragraphs_split_at_block_breaks() {
        let text = "Heading\nBody text.";
        assert_eq!(
            texts(text, &paragraphs(text, &[8])),
            ["Heading", "Body text."]
        );
    }

    #[test]
    fn analyze_gives_tokens_with_prose_offsets() {
        let src = "\u{feff}It was a apple. Then\nit rained.\n\nNew one.";
        let prose = filter(src, InputFormat::Text);
        let paras = analyze(&prose, &Abbreviations::bundled());
        assert_eq!(paras.len(), 2);
        let words: Vec<Vec<&str>> = paras[0]
            .sentences
            .iter()
            .map(|s| s.tokens.iter().map(|t| t.text(&prose.text)).collect())
            .collect();
        assert_eq!(
            words,
            [
                vec!["It", "was", "a", "apple", "."],
                vec!["Then", "it", "rained", "."]
            ]
        );
        assert_eq!(&prose.text[paras[1].range.clone()], "New one.");
        let then = &paras[0].sentences[1];
        assert_eq!(&prose.text[then.range.clone()], "Then\nit rained.");
        let apple = &paras[0].sentences[0].tokens[3];
        let span = prose.map.to_source(apple.range.clone());
        assert_eq!(&src[span.start..span.end], "apple");
    }
}
