//! The plain-text filter: everything is prose.
//! Directive lines are removed here from stage 9 (see `docs/config.md` § Inline directives).

use super::{Prose, bom_len};

pub(super) fn filter(src: &str) -> Prose {
    let mut prose = Prose::default();
    prose.push_copy(src, bom_len(src)..src.len());
    prose
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostic::Span;

    #[test]
    fn bom_is_skipped_and_offsets_still_point_at_the_source() {
        let src = "\u{feff}Hi there.";
        let p = filter(src);
        assert_eq!(p.text, "Hi there.");
        assert_eq!(p.map.to_source(3..8), Span::new(6, 11));
        assert_eq!(&src[6..11], "there");
    }
}
