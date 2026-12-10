//! Markup filters: source text → prose plus a map back to source offsets.
//! See `docs/architecture.md` § Markup filters. One file per filter; `filter` dispatches.

mod text;

use std::ops::Range;

use crate::diagnostic::Span;
use crate::directives::Directive;

/// The format of a source buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputFormat {
    Text,
}

/// The checkable text of a document, with block boundaries and a map back to the source.
#[derive(Debug, Default)]
pub(crate) struct Prose {
    pub(crate) text: String,
    pub(crate) map: OffsetMap,
    /// Prose offsets where a new block (heading, list item, …) starts. Sorted.
    pub(crate) breaks: Vec<usize>,
    /// Inline directives, in source order.
    pub(crate) directives: Vec<Directive>,
}

pub(crate) fn filter(src: &str, format: InputFormat) -> Prose {
    match format {
        InputFormat::Text => text::filter(src),
    }
}

/// Length of a leading byte-order mark, which every filter skips.
fn bom_len(src: &str) -> usize {
    if src.starts_with('\u{feff}') { 3 } else { 0 }
}

impl Prose {
    /// Appends `src[range]` unchanged.
    pub(crate) fn push_copy(&mut self, src: &str, range: Range<usize>) {
        let text = &src[range.clone()];
        self.map.push(self.text.len(), range, text.len(), true);
        self.text.push_str(text);
    }

    /// Appends `text` standing for all of `src_range`: a decoded entity, or a separator
    /// (an empty `src_range`) that the filter inserts between pieces of prose.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "used by markup filters from stage 10")
    )]
    pub(crate) fn push_replaced(&mut self, text: &str, src_range: Range<usize>) {
        self.map.push(self.text.len(), src_range, text.len(), false);
        self.text.push_str(text);
    }

    /// Marks the start of a new block at the current end of the prose.
    pub(crate) fn block_break(&mut self) {
        if self.breaks.last() != Some(&self.text.len()) {
            self.breaks.push(self.text.len());
        }
    }
}

/// Maps prose byte offsets to source byte offsets.
///
/// Copied text maps byte for byte.
/// Replaced text maps as a unit: a span touching any of it covers its whole source range.
#[derive(Debug, Default)]
pub(crate) struct OffsetMap {
    pieces: Vec<Piece>,
}

#[derive(Debug, Clone)]
struct Piece {
    prose: usize,
    prose_len: usize,
    src: usize,
    src_len: usize,
    copy: bool,
}

impl OffsetMap {
    fn push(&mut self, prose: usize, src: Range<usize>, prose_len: usize, copy: bool) {
        if prose_len == 0 && src.is_empty() {
            return;
        }
        if let Some(last) = self.pieces.last_mut()
            && copy
            && last.copy
            && last.src + last.src_len == src.start
        {
            last.prose_len += prose_len;
            last.src_len += src.len();
            return;
        }
        self.pieces.push(Piece {
            prose,
            prose_len,
            src: src.start,
            src_len: src.len(),
            copy,
        });
    }

    /// The source span that a prose span covers.
    pub(crate) fn to_source(&self, prose: Range<usize>) -> Span {
        if prose.is_empty() {
            let at = self.start_of(prose.start);
            return Span::new(at, at);
        }
        Span::new(self.start_of(prose.start), self.end_of(prose.end))
    }

    /// Source offset for a prose offset used as a span start.
    fn start_of(&self, p: usize) -> usize {
        match self.piece_containing(p) {
            Some(piece) if piece.copy => piece.src + (p - piece.prose),
            Some(piece) => piece.src,
            None => self.end_of_source(),
        }
    }

    /// Source offset for a prose offset used as a span end (exclusive).
    fn end_of(&self, p: usize) -> usize {
        match self.piece_containing(p - 1) {
            Some(piece) if piece.copy => piece.src + (p - piece.prose),
            Some(piece) => piece.src + piece.src_len,
            None => self.end_of_source(),
        }
    }

    fn piece_containing(&self, p: usize) -> Option<&Piece> {
        let i = self
            .pieces
            .partition_point(|piece| piece.prose + piece.prose_len <= p);
        self.pieces.get(i).filter(|piece| piece.prose <= p)
    }

    fn end_of_source(&self) -> usize {
        self.pieces.last().map_or(0, |p| p.src + p.src_len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_merge_and_map_byte_for_byte() {
        let src = "ab cd";
        let mut p = Prose::default();
        p.push_copy(src, 0..2);
        p.push_copy(src, 2..5);
        assert_eq!(p.map.pieces.len(), 1);
        assert_eq!(p.map.to_source(3..5), Span::new(3, 5));
    }

    #[test]
    fn replaced_text_maps_to_its_whole_source_range() {
        // Source "a &amp; b" → prose "a & b".
        let src = "a &amp; b";
        let mut p = Prose::default();
        p.push_copy(src, 0..2);
        p.push_replaced("&", 2..7);
        p.push_copy(src, 7..9);
        assert_eq!(p.text, "a & b");
        assert_eq!(p.map.to_source(2..3), Span::new(2, 7));
        assert_eq!(p.map.to_source(0..3), Span::new(0, 7));
        assert_eq!(p.map.to_source(3..5), Span::new(7, 9));
        assert_eq!(p.map.to_source(5..5), Span::new(9, 9));
    }

    #[test]
    fn gaps_in_the_source_are_skipped() {
        // Source "one `code` two" → prose "one  two".
        let src = "one `code` two";
        let mut p = Prose::default();
        p.push_copy(src, 0..4);
        p.push_copy(src, 10..14);
        assert_eq!(p.text, "one  two");
        assert_eq!(p.map.to_source(5..8), Span::new(11, 14));
        assert_eq!(p.map.to_source(4..4), Span::new(10, 10));
    }

    #[test]
    fn inserted_separator_maps_to_a_point() {
        let src = "ab";
        let mut p = Prose::default();
        p.push_copy(src, 0..1);
        p.push_replaced("\n\n", 1..1);
        p.block_break();
        p.push_copy(src, 1..2);
        assert_eq!(p.map.to_source(1..3), Span::new(1, 1));
        assert_eq!(p.map.to_source(3..4), Span::new(1, 2));
        assert_eq!(p.breaks, [3]);
    }
}
