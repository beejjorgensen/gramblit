//! The HTML filter: a small hand-written tag stripper that keeps exact source offsets.
//! Text content and `alt`/`title` attributes are prose; comments are read for directives.

use std::ops::Range;

use super::{Prose, bom_len};
use crate::directives;

/// Elements whose start and end separate blocks of prose.
const BLOCKS: &[&str] = &[
    "address",
    "article",
    "aside",
    "blockquote",
    "body",
    "caption",
    "dd",
    "details",
    "dialog",
    "div",
    "dl",
    "dt",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "head",
    "header",
    "hr",
    "html",
    "li",
    "main",
    "nav",
    "ol",
    "p",
    "section",
    "summary",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "title",
    "tr",
    "ul",
];
/// Elements whose contents are dropped.
const HIDDEN: &[&str] = &[
    "script", "style", "pre", "textarea", "svg", "math", "template",
];

pub(super) fn filter(src: &str) -> Prose {
    let mut prose = Prose::default();
    let mut i = bom_len(src);
    while i < src.len() {
        let Some(lt) = src[i..].find('<').map(|n| i + n) else {
            push_text(src, i..src.len(), &mut prose);
            break;
        };
        push_text(src, i..lt, &mut prose);
        let rest = &src[lt..];
        if rest.starts_with("<!--") {
            let end = rest.find("-->").map_or(src.len(), |n| lt + n + 3);
            comments(src, lt..end, &mut prose);
            i = end;
            continue;
        }
        let name_len = rest[1..]
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '/' || c == '-'))
            .unwrap_or(rest.len() - 1);
        let raw_name = &rest[1..1 + name_len];
        if raw_name.is_empty() && !rest[1..].starts_with(['!', '?']) {
            // A lone `<` in text.
            prose.push_copy(src, lt..lt + 1);
            i = lt + 1;
            continue;
        }
        let (attrs, end) = tag_end(src, lt + 1 + name_len);
        let closing = raw_name.starts_with('/');
        let name = raw_name.trim_start_matches('/').to_ascii_lowercase();
        i = end;
        if !closing && ["li", "td", "th", "dt", "dd"].contains(&name.as_str()) {
            prose.fragment(lt);
        } else if BLOCKS.contains(&name.as_str()) {
            prose.separate(if closing { end } else { lt });
        } else if name == "br" {
            prose.push_replaced("\n", lt..end);
        }
        if closing {
            continue;
        }
        if HIDDEN.contains(&name.as_str()) || name == "code" {
            let close = find_ci(src, end, &format!("</{name}"));
            let after = close.map_or(src.len(), |c| tag_end(src, c + 2 + name.len()).1);
            if name == "code" {
                prose.push_opaque(lt..after);
            } else {
                prose.separate(lt);
            }
            i = after;
            continue;
        }
        for (key, value) in attrs {
            match key.as_str() {
                "alt" => {
                    // Alt text that starts a block is a caption-like fragment, not a sentence.
                    if prose.text.is_empty() || prose.text.ends_with("\n\n") {
                        prose.fragment(value.start);
                    }
                    push_text(src, value, &mut prose);
                }
                "title" => {
                    prose.separate(value.start);
                    push_text(src, value.clone(), &mut prose);
                    prose.separate(value.end);
                }
                _ => {}
            }
        }
    }
    prose
}

/// Reads directives from every `<!-- … -->` comment in `src[range]`.
pub(super) fn comments(src: &str, range: Range<usize>, prose: &mut Prose) {
    let mut at = range.start;
    while let Some(open) = src[at..range.end].find("<!--").map(|n| at + n) {
        let body_start = open + 4;
        let close = src[body_start..range.end]
            .find("-->")
            .map_or(range.end, |n| body_start + n);
        let body = src[body_start..close].trim();
        if let Some(d) = body
            .strip_prefix("gramblit-")
            .and_then(|b| directives::parse(b, open))
        {
            prose.directives.push(d);
        }
        at = (close + 3).min(range.end);
    }
}

/// Parses attributes from `from` to the tag's closing `>`. Returns lowercase names with the
/// source range of each value, and the offset just past the `>`.
fn tag_end(src: &str, from: usize) -> (Vec<(String, Range<usize>)>, usize) {
    let b = src.as_bytes();
    let mut attrs = Vec::new();
    let mut i = from;
    loop {
        while i < b.len() && (b[i].is_ascii_whitespace() || b[i] == b'/') {
            i += 1;
        }
        if i >= b.len() {
            return (attrs, b.len());
        }
        if b[i] == b'>' {
            return (attrs, i + 1);
        }
        let name_start = i;
        while i < b.len() && !b[i].is_ascii_whitespace() && !matches!(b[i], b'=' | b'>' | b'/') {
            i += 1;
        }
        let name = src[name_start..i].to_ascii_lowercase();
        if i < b.len() && b[i] == b'=' {
            i += 1;
            let value = match b.get(i) {
                Some(&q @ (b'"' | b'\'')) => {
                    let end = src[i + 1..].find(q as char).map_or(b.len(), |n| i + 1 + n);
                    let v = i + 1..end;
                    i = (end + 1).min(b.len());
                    v
                }
                _ => {
                    let start = i;
                    while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'>' {
                        i += 1;
                    }
                    start..i
                }
            };
            attrs.push((name, value));
        } else if name.is_empty() {
            i += 1;
        }
    }
}

/// The first case-insensitive match of ASCII `needle` at or after `from`.
fn find_ci(src: &str, from: usize, needle: &str) -> Option<usize> {
    let hay = src.as_bytes();
    let n = needle.as_bytes();
    (from..hay.len().saturating_sub(n.len() - 1))
        .find(|&i| hay[i..i + n.len()].eq_ignore_ascii_case(n))
}

/// Appends `src[range]`, decoding character references. Each one maps to its whole source.
fn push_text(src: &str, range: Range<usize>, prose: &mut Prose) {
    let mut from = range.start;
    let mut i = range.start;
    while let Some(amp) = src[i..range.end].find('&').map(|n| i + n) {
        let semi = src[amp..range.end]
            .find(';')
            .map(|n| amp + n)
            .filter(|&s| s - amp <= 32);
        match semi.and_then(|s| decode(&src[amp + 1..s])) {
            Some(c) => {
                prose.push_source(src, from..amp);
                let mut buf = [0; 4];
                prose.push_replaced(c.encode_utf8(&mut buf), amp..semi.unwrap_or(amp) + 1);
                from = semi.unwrap_or(amp) + 1;
                i = from;
            }
            None => i = amp + 1,
        }
    }
    prose.push_source(src, from..range.end);
}

/// A character reference's text (between `&` and `;`) as a character.
pub(super) fn decode(name: &str) -> Option<char> {
    if let Some(num) = name.strip_prefix('#') {
        let code = match num.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => num.parse().ok()?,
        };
        return char::from_u32(code);
    }
    let c = match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        "ndash" => '–',
        "mdash" => '—',
        "hellip" => '…',
        "lsquo" => '‘',
        "rsquo" => '’',
        "ldquo" => '“',
        "rdquo" => '”',
        "copy" => '©',
        "reg" => '®',
        "trade" => '™',
        "eacute" => 'é',
        "egrave" => 'è',
        "aacute" => 'á',
        "agrave" => 'à',
        "uuml" => 'ü',
        "ouml" => 'ö',
        "auml" => 'ä',
        "ccedil" => 'ç',
        "ntilde" => 'ñ',
        _ => return None,
    };
    Some(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostic::Span;
    use crate::markup::PLACEHOLDER;

    #[test]
    fn keeps_text_and_attributes_and_drops_tags_and_hidden_elements() {
        let src = "<html><head><title>My page</title><style>p{}</style></head>\
                   <body><p>Run <code>ls -l</code> now.</p><script>x()</script>\
                   <p>A <img src=\"c.png\" alt=\"black cat\"> <a href=\"/x\" title=\"More info\">here</a>.</p></body></html>";
        let p = filter(src);
        assert_eq!(
            p.text,
            format!("My page\n\nRun {PLACEHOLDER} now.\n\nA black cat \n\nMore info\n\nhere.\n\n")
        );
    }

    #[test]
    fn entities_decode_and_map_as_a_unit() {
        let src = "<p>Fish &amp; chips &#8212; &bogus; ok</p>";
        let p = filter(src);
        assert_eq!(p.text, "Fish & chips — &bogus; ok\n\n");
        assert_eq!(p.map.to_source(5..6), Span::new(8, 13));
        let ok = p.text.find("ok").unwrap();
        assert_eq!(p.map.to_source(ok..ok + 2), Span::new(36, 38));
    }

    #[test]
    fn comments_hold_directives_and_pre_is_hidden() {
        let src = "<!-- gramblit-disable-next-line a-an -->\n<p>Text</p>\n<PRE>a apple</PRE><!-- just a note -->";
        let p = filter(src);
        assert_eq!(p.directives.len(), 1);
        assert_eq!(p.directives[0].names, ["a-an"]);
        assert!(
            !p.text.contains("apple") && !p.text.contains("note"),
            "{:?}",
            p.text
        );
    }
}
