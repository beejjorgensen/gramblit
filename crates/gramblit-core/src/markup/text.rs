//! The plain-text filter: everything is prose, except directive lines (a line whose only
//! content is `gramblit: disable …`), which are removed. See `docs/config.md` § Inline directives.

use super::{Prose, bom_len};
use crate::directives;

pub(super) fn filter(src: &str) -> Prose {
    let mut prose = Prose::default();
    let mut start = bom_len(src);
    let mut copy_from = start;
    while start < src.len() {
        let end = src[start..].find('\n').map_or(src.len(), |i| start + i + 1);
        let line = src[start..end].trim();
        let directive = line.strip_prefix("gramblit:").and_then(|body| {
            directives::parse(
                body,
                start + (src[start..end].len() - src[start..end].trim_start().len()),
            )
        });
        if let Some(d) = directive {
            prose.push_copy(src, copy_from..start);
            prose.block_break();
            prose.directives.push(d);
            copy_from = end;
        }
        start = end;
    }
    prose.push_copy(src, copy_from..src.len());
    prose
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostic::Span;
    use crate::directives::Command;

    #[test]
    fn bom_is_skipped_and_offsets_still_point_at_the_source() {
        let src = "\u{feff}Hi there.";
        let p = filter(src);
        assert_eq!(p.text, "Hi there.");
        assert_eq!(p.map.to_source(3..8), Span::new(6, 11));
        assert_eq!(&src[6..11], "there");
    }

    #[test]
    fn directive_lines_are_removed_and_recorded() {
        let src = "One.\n  gramblit: disable a-an, typo\nTwo.\ngramblit: nonsense\n";
        let p = filter(src);
        assert_eq!(p.text, "One.\nTwo.\ngramblit: nonsense\n");
        assert_eq!(p.breaks, [5]);
        assert_eq!(p.directives.len(), 1);
        assert_eq!(
            (p.directives[0].command, p.directives[0].at),
            (Command::Disable, 7)
        );
        assert_eq!(p.directives[0].names, ["a-an", "typo"]);
        assert_eq!(p.map.to_source(5..9), Span::new(36, 40));
    }
}
