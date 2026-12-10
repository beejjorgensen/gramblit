//! The `phrases` matcher: each entry becomes a pattern with literal suggestions.

use super::pattern::{self, Pattern};
use super::schema::{ElementDef, OneOrMany};
use crate::text::token::tokenize;

/// Compiles `[phrase, suggestion, …]` into a pattern and its suggestions.
/// Each word of the phrase becomes a case-insensitive `word` element (punctuation inside a
/// word, as in `e.g.`, makes several), and `{pos=…}` or `{lemma=…}` makes that element instead.
pub(super) fn compile(entry: &[String]) -> Result<(Pattern, Vec<String>), String> {
    let Some((phrase, suggestions)) = entry.split_first() else {
        return Err("a phrase entry needs a phrase".into());
    };
    let mut defs = Vec::new();
    for word in phrase.split_whitespace() {
        match word.strip_prefix('{').and_then(|w| w.strip_suffix('}')) {
            Some(inner) => defs.push(braced(inner)?),
            None => defs.extend(tokenize(word, 0).iter().map(|t| ElementDef {
                word: Some(t.text(word).to_owned()),
                ..ElementDef::default()
            })),
        }
    }
    let pattern = pattern::compile(&defs).map_err(|e| format!("phrase \"{phrase}\": {e}"))?;
    Ok((pattern, suggestions.to_vec()))
}

fn braced(inner: &str) -> Result<ElementDef, String> {
    let mut def = ElementDef::default();
    match inner.split_once('=') {
        Some(("pos", v)) => def.pos = Some(v.to_owned()),
        Some(("lemma", v)) => def.lemma = Some(OneOrMany::One(v.to_owned())),
        _ => {
            return Err(format!(
                "\"{{{inner}}}\" should be {{pos=…}} or {{lemma=…}}"
            ));
        }
    }
    Ok(def)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn words_and_braced_elements() {
        let (p, s) = compile(&entry(&["could of", "could have"])).unwrap();
        assert_eq!(p.elements.len(), 2);
        assert_eq!(p.elements[1].word.as_deref(), Some("of"));
        assert_eq!(s, ["could have"]);
        let (p, s) = compile(&entry(&["{lemma=be} e.g. {pos=VB}"])).unwrap();
        assert_eq!(p.elements.len(), 6);
        assert!(p.elements[5].pos.is_some());
        assert!(s.is_empty());
    }

    #[test]
    fn errors() {
        assert!(compile(&[]).is_err());
        assert!(
            compile(&entry(&["{tag=VB}"]))
                .unwrap_err()
                .contains("{pos=…}")
        );
        assert!(compile(&entry(&["{pos=VB(}"])).is_err());
    }
}
