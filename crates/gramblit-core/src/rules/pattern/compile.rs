//! Compiling `ElementDef`s from rule files into `Element`s.

use regex::{Regex, RegexBuilder};

use super::{Element, Number, Pattern, normalize_quotes};
use crate::rules::schema::ElementDef;

/// Compiles and checks one pattern. Errors are messages without a location.
pub(crate) fn compile(defs: &[ElementDef]) -> Result<Pattern, String> {
    if defs.is_empty() {
        return Err("a pattern needs at least one element".into());
    }
    let elements = defs
        .iter()
        .enumerate()
        .map(|(i, d)| element(i, d).map_err(|e| format!("pattern element {}: {e}", i + 1)))
        .collect::<Result<_, _>>()?;
    Ok(Pattern { elements })
}

fn element(index: usize, d: &ElementDef) -> Result<Element, String> {
    let fold = |s: &str| {
        let s = normalize_quotes(s);
        if d.case_sensitive {
            s
        } else {
            s.to_lowercase()
        }
    };
    let min = d.min.unwrap_or(1);
    let max = d.max.unwrap_or(min.max(1));
    if max == 0 || min > max {
        return Err(format!(
            "needs 1 <= max and min <= max (min = {min}, max = {max})"
        ));
    }
    let same_as = match d.same_as {
        Some(n) if n == 0 || n > index => {
            return Err(format!("same_as = {n} must name an earlier element"));
        }
        Some(n) => Some(n - 1),
        None => None,
    };
    let verb_number = match d.verb_number.as_deref() {
        None => None,
        Some("singular") => Some(Number::Singular),
        Some("plural") => Some(Number::Plural),
        Some(other) => {
            return Err(format!(
                "verb_number must be \"singular\" or \"plural\", not \"{other}\""
            ));
        }
    };
    Ok(Element {
        word: d.word.as_deref().map(fold),
        words: d
            .words
            .as_ref()
            .map(|ws| ws.iter().map(|w| fold(w)).collect()),
        regex: d
            .regex
            .as_deref()
            .map(|r| anchored(r, !d.case_sensitive))
            .transpose()?,
        lemma: d
            .lemma
            .clone()
            .map(|l| l.into_vec().iter().map(|s| s.to_lowercase()).collect()),
        pos: d.pos.as_deref().map(|r| anchored(r, false)).transpose()?,
        pos_not: d
            .pos_not
            .as_deref()
            .map(|r| anchored(r, false))
            .transpose()?,
        same_as,
        sentence_start: d.sentence_start,
        clause_start: d.clause_start,
        sentence_end: d.sentence_end,
        verb_number,
        case_sensitive: d.case_sensitive,
        not: d.not,
        min,
        max,
        skip: d.skip,
        mark: d.mark,
    })
}

/// A regex that must match the whole string.
pub(crate) fn anchored(re: &str, ignore_case: bool) -> Result<Regex, String> {
    RegexBuilder::new(&format!("^(?:{re})$"))
        .case_insensitive(ignore_case)
        .build()
        .map_err(|e| format!("bad regex \"{re}\": {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn el(f: impl FnOnce(&mut ElementDef)) -> ElementDef {
        let mut d = ElementDef::default();
        f(&mut d);
        d
    }

    #[test]
    fn defaults_and_bounds() {
        let p = compile(&[el(|d| d.min = Some(0))]).unwrap();
        assert_eq!((p.elements[0].min, p.elements[0].max), (0, 1));
        assert!(compile(&[el(|d| d.max = Some(0))]).is_err());
        assert!(compile(&[el(|d| (d.min, d.max) = (Some(3), Some(2)))]).is_err());
        assert!(compile(&[]).is_err());
    }

    #[test]
    fn same_as_must_point_back() {
        assert!(compile(&[el(|_| {}), el(|d| d.same_as = Some(1))]).is_ok());
        let e = compile(&[el(|d| d.same_as = Some(1))]).unwrap_err();
        assert_eq!(
            e,
            "pattern element 1: same_as = 1 must name an earlier element"
        );
    }

    #[test]
    fn bad_regex_is_reported() {
        let e = compile(&[el(|d| d.pos = Some("VB(".into()))]).unwrap_err();
        assert!(e.starts_with("pattern element 1: bad regex \"VB(\""), "{e}");
    }
}
