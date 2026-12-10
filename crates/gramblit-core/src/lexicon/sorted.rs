//! Binary search over a tab-separated text file whose lines are sorted by their first
//! fields' bytes, so the bundled lexicon needs no parsing at startup.

/// A sorted file: `#` comment lines first, then data lines.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sorted {
    text: &'static str,
    /// Where the data lines start.
    body: usize,
    /// How many leading fields make up the sort key.
    key_fields: usize,
}

impl Sorted {
    pub(crate) fn new(text: &'static str, key_fields: usize) -> Self {
        let mut body = 0;
        while text[body..].starts_with('#') {
            body = text[body..].find('\n').map_or(text.len(), |n| body + n + 1);
        }
        Self {
            text,
            body,
            key_fields,
        }
    }

    /// Every line whose key equals `key` (key fields joined by tabs), in file order.
    pub(crate) fn lines(&self, key: &str) -> impl Iterator<Item = &'static str> {
        let text = self.text;
        let mut lo = self.body;
        let mut hi = text.len();
        // Find the first line whose key is >= `key`.
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            // Search bytes: `mid` may be inside a multi-byte character, but `\n` never is.
            let bytes = text.as_bytes();
            let start = bytes[lo..mid]
                .iter()
                .rposition(|&b| b == b'\n')
                .map_or(lo, |n| lo + n + 1);
            let end = bytes[start..]
                .iter()
                .position(|&b| b == b'\n')
                .map_or(text.len(), |n| start + n);
            if self.key_of(&text[start..end]) < key {
                lo = (end + 1).min(text.len());
            } else {
                hi = start;
            }
        }
        let key = key.to_owned();
        let me = *self;
        text[lo..]
            .lines()
            .take_while(move |line| me.key_of(line) == key)
    }

    fn key_of<'a>(&self, line: &'a str) -> &'a str {
        let mut end = 0;
        for _ in 0..self.key_fields {
            match line[end..].find('\t') {
                Some(n) => end += n + 1,
                None => return line,
            }
        }
        &line[..end.saturating_sub(1)]
    }

    /// Every data line, for validation.
    #[cfg(test)]
    pub(crate) fn all(&self) -> impl Iterator<Item = &'static str> {
        self.text[self.body..].lines()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str =
        "# header\n# more\na\tx\t1\nab\tx\t2\nab\ty\t3\nb\tz\t4\nc\tz\t5\ncafé\tzé\t6\nd\tz\t7\n";

    #[test]
    fn finds_every_line_with_a_key() {
        let s = Sorted::new(TEXT, 1);
        assert_eq!(s.lines("ab").collect::<Vec<_>>(), ["ab\tx\t2", "ab\ty\t3"]);
        assert_eq!(s.lines("a").collect::<Vec<_>>(), ["a\tx\t1"]);
        assert_eq!(s.lines("c").collect::<Vec<_>>(), ["c\tz\t5"]);
        assert_eq!(s.lines("aa").count(), 0);
        assert_eq!(s.lines("#").count(), 0);
        assert_eq!(s.lines("zz").count(), 0);
        for (key, n) in [("café", 1), ("d", 1), ("caf", 0)] {
            assert_eq!(s.lines(key).count(), n, "{key}");
        }
        let two = Sorted::new(TEXT, 2);
        assert_eq!(two.lines("ab\ty").collect::<Vec<_>>(), ["ab\ty\t3"]);
    }
}
