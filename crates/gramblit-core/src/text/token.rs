//! Tokenizer: words, numbers, punctuation, and opaque tokens (URLs, emails, handles, paths).

use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TokenKind {
    /// Letters and digits, with internal apostrophes and hyphens.
    Word,
    /// `3`, `3.14`, `1,000`, or an ordinal such as `42nd`.
    Number { ordinal: bool },
    /// One mark, or `...`, `--`, or `---`.
    Punct,
    /// URLs, email addresses, `@handles`, and file paths.
    Opaque,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Token {
    pub(crate) kind: TokenKind,
    /// Prose offsets.
    pub(crate) range: Range<usize>,
}

impl Token {
    pub(crate) fn text<'a>(&self, prose: &'a str) -> &'a str {
        &prose[self.range.clone()]
    }
}

/// Tokenizes `text`, which starts at prose offset `base`.
pub(crate) fn tokenize(text: &str, base: usize) -> Vec<Token> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let at = |i: usize| chars.get(i).map_or(text.len(), |&(pos, _)| pos);
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i].1;
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        let at_boundary = i == 0 || {
            let prev = chars[i - 1].1;
            prev.is_whitespace() || matches!(prev, '(' | '[' | '<' | '"' | '\'' | '“' | '‘')
        };
        let placeholder = c == crate::markup::PLACEHOLDER;
        let (kind, end) = match opaque_len(&text[at(i)..]).filter(|_| at_boundary || placeholder) {
            Some(len) => (TokenKind::Opaque, index_of(&chars, at(i) + len)),
            None if c.is_alphanumeric() => scan_word_or_number(&chars, i),
            None => (TokenKind::Punct, scan_punct(&chars, i)),
        };
        out.push(Token {
            kind,
            range: base + at(i)..base + at(end),
        });
        i = end;
    }
    out
}

fn index_of(chars: &[(usize, char)], byte: usize) -> usize {
    chars.partition_point(|&(pos, _)| pos < byte)
}

fn is_joiner(c: char) -> bool {
    matches!(c, '\'' | '’' | '-')
}

/// A word run: alphanumerics joined by internal apostrophes and hyphens.
fn scan_word(chars: &[(usize, char)], mut i: usize) -> usize {
    while i < chars.len() {
        let c = chars[i].1;
        let joins = is_joiner(c)
            && i > 0
            && chars[i - 1].1.is_alphanumeric()
            && chars.get(i + 1).is_some_and(|n| n.1.is_alphanumeric());
        if !(c.is_alphanumeric() || joins) {
            break;
        }
        i += 1;
    }
    i
}

fn scan_word_or_number(chars: &[(usize, char)], i: usize) -> (TokenKind, usize) {
    if !chars[i].1.is_ascii_digit() {
        return (TokenKind::Word, scan_word(chars, i));
    }
    let mut j = i;
    while j < chars.len() {
        let c = chars[j].1;
        let separates =
            matches!(c, '.' | ',') && chars.get(j + 1).is_some_and(|n| n.1.is_ascii_digit());
        if !(c.is_ascii_digit() || separates) {
            break;
        }
        j += 1;
    }
    if !chars.get(j).is_some_and(|c| c.1.is_alphabetic()) {
        return (TokenKind::Number { ordinal: false }, j);
    }
    let word_end = scan_word(chars, j);
    let suffix: String = chars[j..word_end].iter().map(|c| c.1).collect();
    let ordinal = ["st", "nd", "rd", "th"].contains(&suffix.to_lowercase().as_str());
    if ordinal {
        (TokenKind::Number { ordinal: true }, word_end)
    } else {
        (TokenKind::Word, scan_word(chars, i))
    }
}

/// One mark, or a run of `...`, `--`, or `---`.
fn scan_punct(chars: &[(usize, char)], i: usize) -> usize {
    let c = chars[i].1;
    let run = chars[i..].iter().take_while(|x| x.1 == c).count();
    match (c, run) {
        ('.', 3..) => i + 3,
        ('-', 3..) => i + 3,
        ('-', 2) => i + 2,
        _ => i + 1,
    }
}

/// Byte length of an opaque token at the start of `s`, if there is one.
/// The candidate runs to the next whitespace, minus trailing punctuation.
fn opaque_len(s: &str) -> Option<usize> {
    if s.starts_with(crate::markup::PLACEHOLDER) {
        return Some(crate::markup::PLACEHOLDER.len_utf8());
    }
    let run = s.split(char::is_whitespace).next().unwrap_or("");
    let cand = run.trim_end_matches(|c: char| {
        matches!(
            c,
            '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '}' | '>' | '"' | '\'' | '’' | '”'
        )
    });
    let opaque = is_url(cand) || is_email(cand) || is_handle(cand) || is_path(cand);
    opaque.then_some(cand.len())
}

fn is_url(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    if lower.starts_with("www.") && s.len() > 4 {
        return true;
    }
    if lower.starts_with("mailto:") && s.len() > 7 {
        return true;
    }
    s.split_once("://").is_some_and(|(scheme, rest)| {
        scheme.len() >= 2
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c))
            && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && !rest.is_empty()
    })
}

fn is_email(s: &str) -> bool {
    let Some((local, domain)) = s.split_once('@') else {
        return false;
    };
    let ok = |c: char| c.is_alphanumeric() || "._%+-".contains(c);
    !local.is_empty()
        && local.chars().all(ok)
        && domain
            .chars()
            .all(|c| c.is_alphanumeric() || ".-".contains(c))
        && domain.split('.').count() >= 2
        && domain.split('.').all(|part| !part.is_empty())
}

fn is_handle(s: &str) -> bool {
    s.strip_prefix('@').is_some_and(|name| {
        !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_')
    })
}

/// `/abs`, `./rel`, `../rel`, `~/home`, `C:\win`, or `dir/file.ext`.
fn is_path(s: &str) -> bool {
    let rooted = ["/", "./", "../", "~/"].iter().any(|p| s.starts_with(p)) && s.len() > 1;
    let bytes = s.as_bytes();
    let windows = bytes.len() > 3 && bytes[0].is_ascii_alphabetic() && &bytes[1..3] == b":\\";
    let relative = s.rsplit_once('/').is_some_and(|(dir, file)| {
        !dir.is_empty()
            && file.split_once('.').is_some_and(|(stem, ext)| {
                !stem.is_empty() && ext.starts_with(char::is_alphanumeric)
            })
    });
    rooted || windows || relative
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(text: &str) -> Vec<(&str, TokenKind)> {
        tokenize(text, 0)
            .into_iter()
            .map(|t| (&text[t.range.clone()], t.kind))
            .collect()
    }

    fn texts(text: &str) -> Vec<&str> {
        toks(text).into_iter().map(|t| t.0).collect()
    }

    #[test]
    fn words_keep_internal_apostrophes_and_hyphens() {
        assert_eq!(
            texts("Don't say o'clock, well-known ’tis dogs' COVID-19 can’t -x- re-"),
            [
                "Don't",
                "say",
                "o'clock",
                ",",
                "well-known",
                "’",
                "tis",
                "dogs",
                "'",
                "COVID-19",
                "can’t",
                "-",
                "x",
                "-",
                "re",
                "-"
            ]
        );
    }

    #[test]
    fn numbers_and_ordinals() {
        use TokenKind::*;
        assert_eq!(
            toks("3 3.14 1,000 42nd 1990s 2-3 5."),
            [
                ("3", Number { ordinal: false }),
                ("3.14", Number { ordinal: false }),
                ("1,000", Number { ordinal: false }),
                ("42nd", Number { ordinal: true }),
                ("1990s", Word),
                ("2", Number { ordinal: false }),
                ("-", Punct),
                ("3", Number { ordinal: false }),
                ("5", Number { ordinal: false }),
                (".", Punct),
            ]
        );
    }

    #[test]
    fn punctuation_runs() {
        assert_eq!(
            texts("Wait... no -- yes --- ok ---- !? …"),
            [
                "Wait", "...", "no", "--", "yes", "---", "ok", "---", "-", "!", "?", "…"
            ]
        );
    }

    #[test]
    fn opaque_tokens() {
        use TokenKind::*;
        let t = toks(
            "See (https://x.org/a?b=1). Mail me@ex.co, ping @sam_1, open ./a.txt or src/main.rs and ~/x and C:\\dir www.x.io",
        );
        let opaque: Vec<&str> = t.iter().filter(|t| t.1 == Opaque).map(|t| t.0).collect();
        assert_eq!(
            opaque,
            [
                "https://x.org/a?b=1",
                "me@ex.co",
                "@sam_1",
                "./a.txt",
                "src/main.rs",
                "~/x",
                "C:\\dir",
                "www.x.io"
            ]
        );
    }

    #[test]
    fn near_misses_are_not_opaque() {
        assert!(
            toks("and/or e.g. 1/2 x.com @ foo@bar")
                .iter()
                .all(|t| t.1 != TokenKind::Opaque)
        );
    }

    #[test]
    fn non_ascii_offsets_are_bytes() {
        let t = tokenize("naïve café", 10);
        assert_eq!(t[1].range, 17..22);
    }
}
