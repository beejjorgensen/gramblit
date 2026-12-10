//! The Markdown filter (CommonMark plus tables, footnotes, strikethrough, task lists, and
//! front matter), built on `pulldown-cmark`'s source offsets.

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

use super::{Prose, bom_len, html};

pub(super) fn filter(src: &str) -> Prose {
    let mut prose = Prose::default();
    let body_start = bom_len(src);
    let opts = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
        | Options::ENABLE_PLUSES_DELIMITED_METADATA_BLOCKS;
    // Inside code blocks and front matter, text isn't prose.
    let mut hidden = 0usize;
    for (event, range) in Parser::new_ext(&src[body_start..], opts).into_offset_iter() {
        let range = range.start + body_start..range.end + body_start;
        match event {
            Event::Start(Tag::CodeBlock(_) | Tag::MetadataBlock(_)) => {
                hidden += 1;
                prose.separate(range.start);
            }
            Event::End(TagEnd::CodeBlock | TagEnd::MetadataBlock(_)) => {
                hidden = hidden.saturating_sub(1);
                prose.separate(range.end);
            }
            _ if hidden > 0 => {}
            Event::Start(Tag::Item | Tag::TableCell) => prose.fragment(range.start),
            Event::Start(tag) if is_block(&tag) => prose.separate(range.start),
            Event::End(tag) if is_block_end(&tag) => prose.separate(range.end),
            Event::Text(text) => {
                if src[range.clone()] == *text {
                    prose.push_copy(src, range);
                } else {
                    prose.push_replaced(&text, range);
                }
            }
            Event::Code(_) | Event::InlineMath(_) | Event::FootnoteReference(_) => {
                prose.push_opaque(range)
            }
            Event::DisplayMath(_) => prose.separate(range.start),
            Event::SoftBreak => {
                if src[range.clone()].trim().is_empty() {
                    prose.push_copy(src, range);
                } else {
                    prose.push_replaced("\n", range);
                }
            }
            Event::HardBreak => prose.push_replaced("\n", range),
            Event::Html(_) | Event::InlineHtml(_) => html::comments(src, range, &mut prose),
            _ => {}
        }
    }
    prose
}

fn is_block(tag: &Tag) -> bool {
    matches!(
        tag,
        Tag::Paragraph
            | Tag::Heading { .. }
            | Tag::BlockQuote(_)
            | Tag::Item
            | Tag::List(_)
            | Tag::Table(_)
            | Tag::TableHead
            | Tag::TableRow
            | Tag::TableCell
            | Tag::FootnoteDefinition(_)
            | Tag::HtmlBlock
            | Tag::DefinitionList
            | Tag::DefinitionListTitle
            | Tag::DefinitionListDefinition
    )
}

fn is_block_end(tag: &TagEnd) -> bool {
    matches!(
        tag,
        TagEnd::Paragraph
            | TagEnd::Heading(_)
            | TagEnd::BlockQuote(_)
            | TagEnd::Item
            | TagEnd::List(_)
            | TagEnd::Table
            | TagEnd::TableHead
            | TagEnd::TableRow
            | TagEnd::TableCell
            | TagEnd::FootnoteDefinition
            | TagEnd::HtmlBlock
            | TagEnd::DefinitionList
            | TagEnd::DefinitionListTitle
            | TagEnd::DefinitionListDefinition
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostic::Span;
    use crate::directives::Command;
    use crate::markup::PLACEHOLDER;

    fn prose(src: &str) -> String {
        filter(src).text
    }

    #[test]
    fn keeps_prose_and_drops_code_targets_and_front_matter() {
        let src = "---\ntitle: x\n---\n# Head\n\nSee [the docs](http://x.org) and ![a cat](c.png).\n\n```\ncode here\n```\n\n- one\n- two `x` three\n";
        let p = prose(src);
        assert_eq!(
            p,
            format!("Head\n\nSee the docs and a cat.\n\none\n\ntwo {PLACEHOLDER} three\n\n")
        );
        assert!(!p.contains("title") && !p.contains("code here") && !p.contains("http"));
    }

    #[test]
    fn spans_map_back_to_source_and_entities_map_as_a_unit() {
        let src = "Fish &amp; chips are *very* good.\n";
        let p = filter(src);
        assert_eq!(p.text, "Fish & chips are very good.\n\n");
        let at = p.text.find("very").unwrap();
        assert_eq!(p.map.to_source(at..at + 4), Span::new(22, 26));
        assert_eq!(p.map.to_source(5..6), Span::new(5, 10));
    }

    #[test]
    fn blocks_break_and_paragraphs_keep_soft_breaks() {
        let p = filter("# Title\nLine one\nline two.\n\n| a | b |\n|---|---|\n| c | d |\n");
        assert!(
            p.text.starts_with("Title\n\nLine one\nline two.\n\n"),
            "{:?}",
            p.text
        );
        assert!(p.text.contains("a\n\nb\n\nc\n\nd"), "{:?}", p.text);
        assert!(p.breaks.len() >= 6);
    }

    #[test]
    fn html_comments_are_directives() {
        let src = "Hello.\n\n<!-- gramblit-disable a-an -->\n\nText <!-- gramblit-disable-line typo --> here.\n";
        let p = filter(src);
        let cmds: Vec<(Command, usize)> = p.directives.iter().map(|d| (d.command, d.at)).collect();
        assert_eq!(cmds, [(Command::Disable, 8), (Command::DisableLine, 45)]);
        assert!(!p.text.contains("gramblit"));
    }
}
