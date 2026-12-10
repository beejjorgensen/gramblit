//! The LaTeX filter: a hand-written scanner. Command lists come from `data/latex.toml`,
//! plus `[input.latex]` in config. Comments are read for directives.

use std::collections::BTreeSet;
use std::ops::Range;

use serde::Deserialize;

use super::{Prose, bom_len};
use crate::directives;

const BUNDLED: &str = include_str!("../../../../data/latex.toml");

/// Command and environment names by role. See `data/latex.toml` for what each list means.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LatexCommands {
    #[serde(default)]
    pub text: BTreeSet<String>,
    #[serde(default)]
    pub block: BTreeSet<String>,
    #[serde(default, rename = "break")]
    pub breaks: BTreeSet<String>,
    #[serde(default)]
    pub reference: BTreeSet<String>,
    #[serde(default)]
    pub skip: BTreeSet<String>,
    #[serde(default)]
    pub verbatim: BTreeSet<String>,
    #[serde(default)]
    pub math: BTreeSet<String>,
}

impl LatexCommands {
    pub(crate) fn bundled() -> Self {
        toml::from_str(BUNDLED).expect("data/latex.toml is valid")
    }

    /// Adds every name in `more`.
    pub(crate) fn extend(&mut self, more: &LatexCommands) {
        for (mine, theirs) in [
            (&mut self.text, &more.text),
            (&mut self.block, &more.block),
            (&mut self.breaks, &more.breaks),
            (&mut self.reference, &more.reference),
            (&mut self.skip, &more.skip),
            (&mut self.verbatim, &more.verbatim),
            (&mut self.math, &more.math),
        ] {
            mine.extend(theirs.iter().cloned());
        }
    }
}

pub(super) fn filter(src: &str, cmds: &LatexCommands) -> Prose {
    let mut prose = Prose::default();
    let mut body = bom_len(src)..src.len();
    if let Some(b) = src.find("\\begin{document}") {
        body.start = b + "\\begin{document}".len();
        if let Some(e) = src[body.start..].find("\\end{document}") {
            body.end = body.start + e;
        }
    }
    Scanner {
        src,
        cmds,
        prose: &mut prose,
    }
    .scan(body);
    prose
}

struct Scanner<'a> {
    src: &'a str,
    cmds: &'a LatexCommands,
    prose: &'a mut Prose,
}

impl Scanner<'_> {
    fn scan(&mut self, range: Range<usize>) {
        let (src, b) = (self.src, self.src.as_bytes());
        let mut copy_from = range.start;
        let mut i = range.start;
        while i < range.end {
            let special = matches!(
                b[i],
                b'\\' | b'%' | b'$' | b'~' | b'{' | b'}' | b'`' | b'\''
            );
            if !special {
                i += 1;
                continue;
            }
            self.prose.push_source(src, copy_from..i);
            i = self.special(i, range.end);
            copy_from = i;
        }
        self.prose
            .push_source(src, copy_from..range.end.max(copy_from));
    }

    /// Handles the construct at `i` and returns the offset after it.
    fn special(&mut self, i: usize, end: usize) -> usize {
        let (src, b) = (self.src, self.src.as_bytes());
        match b[i] {
            b'%' => self.comment(i, end),
            b'$' => {
                let double = src[i..end].starts_with("$$");
                let delim = if double { "$$" } else { "$" };
                let close = find_unescaped(src, i + delim.len(), end, delim)
                    .map_or(end, |c| c + delim.len());
                self.prose.push_opaque(i..close);
                close
            }
            b'~' => {
                self.prose.push_replaced(" ", i..i + 1);
                i + 1
            }
            b'{' | b'}' => i + 1,
            b'`' | b'\'' if src[i..end].starts_with("``") || src[i..end].starts_with("''") => {
                self.prose
                    .push_replaced(if b[i] == b'`' { "“" } else { "”" }, i..i + 2);
                i + 2
            }
            b'`' | b'\'' => {
                self.prose.push_copy(src, i..i + 1);
                i + 1
            }
            _ => self.command(i, end),
        }
    }

    /// `%` to the end of the line. A line that's only a comment disappears with its newline.
    fn comment(&mut self, i: usize, end: usize) -> usize {
        let src = self.src;
        let eol = src[i..end].find('\n').map_or(end, |n| i + n);
        if let Some(d) = src[i + 1..eol]
            .trim()
            .strip_prefix("gramblit-")
            .and_then(|body| directives::parse(body, i))
        {
            self.prose.directives.push(d);
        }
        let line_start = src[..i].rfind('\n').map_or(0, |n| n + 1);
        let alone = src[line_start..i].trim().is_empty();
        if alone && eol < end { eol + 1 } else { eol }
    }

    fn command(&mut self, i: usize, end: usize) -> usize {
        let (src, b) = (self.src, self.src.as_bytes());
        let Some(&next) = b.get(i + 1).filter(|_| i + 1 < end) else {
            return end;
        };
        if !next.is_ascii_alphabetic() {
            return self.control_symbol(i, end);
        }
        let mut j = i + 1;
        while j < end && b[j].is_ascii_alphabetic() {
            j += 1;
        }
        let name = &src[i + 1..j];
        if j < end && b[j] == b'*' {
            j += 1;
        }
        let cmds = self.cmds;
        match name {
            "begin" | "end" => return self.environment(i, j, end, name == "begin"),
            "verb" => {
                let Some(delim) = src[j..end].chars().next() else {
                    return end;
                };
                let close = src[j + delim.len_utf8()..end]
                    .find(delim)
                    .map_or(end, |n| j + delim.len_utf8() + n + delim.len_utf8());
                self.prose.push_opaque(i..close);
                return close;
            }
            "href" => {
                let after_url = skip_groups(src, j, end, 1);
                let (inner, after) =
                    group(src, after_url, end).unwrap_or((after_url..after_url, after_url));
                self.scan(inner);
                return after;
            }
            "ldots" | "dots" | "textellipsis" => return self.replace("…", i, j),
            "textendash" => return self.replace("–", i, j),
            "textemdash" => return self.replace("—", i, j),
            _ => {}
        }
        let j = skip_optional(src, j, end);
        if cmds.text.contains(name) || cmds.block.contains(name) {
            let block = cmds.block.contains(name);
            if block {
                self.prose.separate(i);
            }
            let Some((inner, after)) = group(src, j, end) else {
                return j;
            };
            self.scan(inner);
            if block {
                self.prose.separate(after);
            }
            after
        } else if cmds.breaks.contains(name) {
            if name == "item" {
                self.prose.fragment(i);
            } else {
                self.prose.separate(i);
            }
            j
        } else if cmds.reference.contains(name) {
            let after = skip_groups(src, j, end, usize::MAX);
            self.prose.push_opaque(i..after);
            after
        } else if cmds.skip.contains(name) {
            skip_groups(src, j, end, usize::MAX)
        } else if j < end && b[j] == b'{' {
            j
        } else {
            self.prose.push_opaque(i..j);
            j
        }
    }

    fn replace(&mut self, text: &str, i: usize, j: usize) -> usize {
        self.prose.push_replaced(text, i..j);
        j
    }

    /// `\%`, `\\`, `\(`…`\)`, accents, and other one-character commands.
    fn control_symbol(&mut self, i: usize, end: usize) -> usize {
        let src = self.src;
        let c = src[i + 1..].chars().next().unwrap_or(' ');
        let j = i + 1 + c.len_utf8();
        match c {
            '%' | '&' | '$' | '#' | '_' | '{' | '}' => {
                self.prose.push_replaced(&src[i + 1..j], i..j);
                j
            }
            '\\' => {
                let after = skip_optional(src, j, end);
                self.prose.push_replaced("\n", i..after);
                after
            }
            ',' | ';' | ':' | '!' | ' ' | '\n' => self.replace(" ", i, j),
            '(' | '[' => {
                let close = if c == '(' { "\\)" } else { "\\]" };
                let after = src[j..end].find(close).map_or(end, |n| j + n + 2);
                self.prose.push_opaque(i..after);
                after
            }
            '\'' | '`' | '^' | '"' | '~' | '=' | '.' => {
                let (letter, after) = match src[j..end].chars().next() {
                    Some('{') => (
                        src[j + 1..end].chars().next(),
                        src[j..end].find('}').map_or(end, |n| j + n + 1),
                    ),
                    Some(l) => (Some(l), j + l.len_utf8()),
                    None => (None, end),
                };
                match letter.filter(char::is_ascii_alphabetic) {
                    Some(l) => {
                        let mut buf = [0; 4];
                        let ch = accent(c, l).unwrap_or(l);
                        self.prose.push_replaced(ch.encode_utf8(&mut buf), i..after);
                        after
                    }
                    None => j,
                }
            }
            _ => j,
        }
    }

    /// `\begin{env}` or `\end{env}`, from `i`; `j` is just past the command name.
    fn environment(&mut self, i: usize, j: usize, end: usize, begin: bool) -> usize {
        let src = self.src;
        let Some((name_range, after)) = group(src, j, end) else {
            return j;
        };
        let name = &src[name_range];
        if !begin {
            self.prose.separate(i);
            return after;
        }
        let end_tag = format!("\\end{{{name}}}");
        let close = || {
            src[after..end]
                .find(&end_tag)
                .map_or(end, |n| after + n + end_tag.len())
        };
        if self.cmds.verbatim.contains(name) {
            self.prose.separate(i);
            return close();
        }
        if self.cmds.math.contains(name) {
            let c = close();
            self.prose.push_opaque(i..c);
            return c;
        }
        self.prose.separate(i);
        let after = skip_optional(src, after, end);
        let takes_spec = [
            "tabular",
            "tabular*",
            "tabularx",
            "array",
            "minipage",
            "multicols",
            "wrapfigure",
        ];
        if takes_spec.contains(&name) {
            skip_groups(src, after, end, if name == "tabularx" { 2 } else { 1 })
        } else {
            after
        }
    }
}

/// The inside of a `{…}` group starting at `i` (after optional whitespace), and the offset after it.
fn group(src: &str, i: usize, end: usize) -> Option<(Range<usize>, usize)> {
    let b = src.as_bytes();
    let start = i + src[i..end].len() - src[i..end].trim_start_matches([' ', '\t']).len();
    if b.get(start) != Some(&b'{') || start >= end {
        return None;
    }
    let mut depth = 0;
    let mut k = start;
    while k < end {
        match b[k] {
            b'\\' => k += 1,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((start + 1..k, k + 1));
                }
            }
            _ => {}
        }
        k += 1;
    }
    Some((start + 1..end, end))
}

/// Skips `[…]` groups directly after `i`.
fn skip_optional(src: &str, mut i: usize, end: usize) -> usize {
    while i < end && src.as_bytes()[i] == b'[' {
        i = src[i..end].find(']').map_or(end, |n| i + n + 1);
    }
    i
}

/// Skips up to `max` mandatory `{…}` groups (and any `[…]` between them) after `i`.
fn skip_groups(src: &str, mut i: usize, end: usize, max: usize) -> usize {
    for _ in 0..max {
        i = skip_optional(src, i, end);
        match group(src, i, end) {
            Some((_, after)) => i = after,
            None => break,
        }
    }
    i
}

fn find_unescaped(src: &str, from: usize, end: usize, needle: &str) -> Option<usize> {
    let mut k = from;
    while let Some(n) = src[k..end].find(needle) {
        let at = k + n;
        if at > 0 && src.as_bytes()[at - 1] == b'\\' {
            k = at + needle.len();
            continue;
        }
        return Some(at);
    }
    None
}

/// The accented letter for `\'e` and friends, for the common cases.
fn accent(mark: char, letter: char) -> Option<char> {
    let table: &[(char, &str, &str)] = &[
        ('\'', "aeiouyAEIOUY", "áéíóúýÁÉÍÓÚÝ"),
        ('`', "aeiouAEIOU", "àèìòùÀÈÌÒÙ"),
        ('^', "aeiouAEIOU", "âêîôûÂÊÎÔÛ"),
        ('"', "aeiouyAEIOU", "äëïöüÿÄËÏÖÜ"),
        ('~', "anoANO", "ãñõÃÑÕ"),
    ];
    let (_, from, to) = table.iter().find(|(m, _, _)| *m == mark)?;
    let pos = from.chars().position(|c| c == letter)?;
    to.chars().nth(pos)
}

#[cfg(test)]
#[path = "latex_tests.rs"]
mod tests;
