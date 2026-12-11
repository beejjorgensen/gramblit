//! Byte offset → 1-based line and column, computed at the output stage.
//!
//! Lines end at `\n`. Columns count Unicode scalar values (see `docs/output.md`).

/// Start offsets of every line in a source buffer.
#[derive(Debug, Clone)]
pub struct LineIndex {
    starts: Vec<usize>,
}

impl LineIndex {
    pub fn new(src: &str) -> Self {
        let mut starts = vec![0];
        starts.extend(src.match_indices('\n').map(|(i, _)| i + 1));
        Self { starts }
    }

    /// 1-based `(line, column)` of a byte offset.
    /// An offset inside a UTF-8 sequence counts as the start of that character.
    /// An offset past the end is clamped to the end.
    /// A leading BOM isn't counted (`docs/cli.md`).
    pub fn position(&self, src: &str, offset: usize) -> (usize, usize) {
        let offset = offset.min(src.len());
        let line = self.starts.partition_point(|&s| s <= offset) - 1;
        let start = if line == 0 {
            bom_len(src).min(offset)
        } else {
            self.starts[line]
        };
        let column = src.as_bytes()[start..offset]
            .iter()
            .filter(|&&b| !is_utf8_continuation(b))
            .count()
            + 1;
        (line + 1, column)
    }

    /// Number of lines. A trailing `\n` starts a last, empty line.
    pub fn line_count(&self) -> usize {
        self.starts.len()
    }

    /// The text of a 1-based line, without its `\n` or `\r\n`.
    pub fn line_text<'a>(&self, src: &'a str, line: usize) -> &'a str {
        let Some(&start) = self.starts.get(line.wrapping_sub(1)) else {
            return "";
        };
        let end = self.starts.get(line).map_or(src.len(), |&next| next - 1);
        let start = if line == 1 { bom_len(src) } else { start };
        let text = &src[start..end.max(start)];
        text.strip_suffix('\r').unwrap_or(text)
    }

    /// Byte offset where a 1-based line starts.
    pub fn line_start(&self, line: usize) -> usize {
        self.starts[line - 1]
    }
}

fn bom_len(src: &str) -> usize {
    if src.starts_with('\u{feff}') { 3 } else { 0 }
}

fn is_utf8_continuation(b: u8) -> bool {
    b & 0xC0 == 0x80
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_count_scalars_not_bytes() {
        let src = "héllo\nwörld";
        let idx = LineIndex::new(src);
        assert_eq!(idx.position(src, 0), (1, 1));
        assert_eq!(idx.position(src, 3), (1, 3)); // after "hé"
        assert_eq!(idx.position(src, 7), (2, 1));
        assert_eq!(idx.position(src, src.len()), (2, 6));
    }

    #[test]
    fn crlf_lines_and_trailing_newline() {
        let src = "one\r\ntwo\r\n";
        let idx = LineIndex::new(src);
        assert_eq!(idx.line_count(), 3);
        assert_eq!(idx.line_text(src, 1), "one");
        assert_eq!(idx.line_text(src, 2), "two");
        assert_eq!(idx.line_text(src, 3), "");
        assert_eq!(idx.line_text(src, 4), "");
        assert_eq!(idx.position(src, 5), (2, 1));
    }

    #[test]
    fn a_leading_bom_takes_no_column() {
        let src = "\u{feff}ab\r\ncd";
        let idx = LineIndex::new(src);
        assert_eq!(idx.position(src, 3), (1, 1));
        assert_eq!(idx.position(src, 4), (1, 2));
        assert_eq!(idx.position(src, 0), (1, 1));
        assert_eq!(idx.line_text(src, 1), "ab");
        assert_eq!(idx.position(src, 7), (2, 1));
    }

    #[test]
    fn offset_past_end_is_clamped() {
        let src = "ab";
        assert_eq!(LineIndex::new(src).position(src, 99), (1, 3));
    }
}
