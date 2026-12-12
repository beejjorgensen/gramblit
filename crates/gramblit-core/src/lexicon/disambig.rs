//! Disambiguation rules: narrowing tokens' tag sets before any rule runs.
//! See `docs/text-model.md` § Disambiguation rules.

use regex::Regex;

use super::parse_tags;
use crate::rules::TestFailure;
use crate::rules::pattern::{self, Pattern, TokenView, Tokens, compile::anchored};
use crate::rules::schema::DisambigDef;

#[derive(Debug)]
pub(crate) struct Disambiguation {
    pub(crate) id: String,
    pattern: Pattern,
    /// Index of the marked element.
    mark: usize,
    action: Action,
    examples: Vec<Example>,
}

#[derive(Debug)]
enum Action {
    Keep(Regex),
    Remove(Regex),
    Set(Vec<String>),
}

#[derive(Debug)]
struct Example {
    text: String,
    token: String,
    tags: Vec<String>,
}

/// Compiles one `[[disambiguate]]` table. Errors carry a byte offset when one is known.
pub(crate) fn compile(def: DisambigDef) -> Result<Disambiguation, (Option<usize>, String)> {
    let pattern = pattern::compile(&def.pattern).map_err(|e| (None, e))?;
    let marked: Vec<usize> = def
        .pattern
        .iter()
        .enumerate()
        .filter(|(_, e)| e.mark)
        .map(|(i, _)| i)
        .collect();
    let [mark] = marked[..] else {
        return Err((
            None,
            format!(
                "exactly one pattern element needs mark = true (found {})",
                marked.len()
            ),
        ));
    };
    let action = match (def.keep, def.remove, def.set) {
        (Some(k), None, None) => {
            Action::Keep(anchored(k.get_ref(), false).map_err(|e| (Some(k.span().start), e))?)
        }
        (None, Some(r), None) => {
            Action::Remove(anchored(r.get_ref(), false).map_err(|e| (Some(r.span().start), e))?)
        }
        (None, None, Some(s)) => {
            Action::Set(parse_tags(s.get_ref()).map_err(|e| (Some(s.span().start), e))?)
        }
        _ => return Err((None, "needs exactly one of keep, remove, or set".into())),
    };
    let examples = def
        .examples
        .into_iter()
        .map(|e| {
            let tags = parse_tags(&e.tags).map_err(|m| (None, format!("example: {m}")))?;
            Ok(Example {
                text: e.text,
                token: e.token,
                tags,
            })
        })
        .collect::<Result<_, _>>()?;
    Ok(Disambiguation {
        id: def.id.into_inner(),
        pattern,
        mark,
        action,
        examples,
    })
}

/// Applies every rule in order, each once over the sentence.
/// An action that would leave a token with no tags is skipped.
pub(crate) fn apply(rules: &[Disambiguation], toks: &mut Tokens) {
    for rule in rules {
        let targets: Vec<usize> = rule
            .pattern
            .find_all(toks)
            .into_iter()
            .flat_map(|m| m.elements[rule.mark].clone())
            .collect();
        for i in targets {
            let tags = &mut toks.items[i].tags;
            let new: Vec<String> = match &rule.action {
                Action::Keep(re) => tags.iter().filter(|t| re.is_match(t)).cloned().collect(),
                Action::Remove(re) => tags.iter().filter(|t| !re.is_match(t)).cloned().collect(),
                Action::Set(set) => set.clone(),
            };
            if !new.is_empty() {
                *tags = new;
            }
        }
    }
}

/// Checks every rule's examples. `tokens(text)` must tag `text` with all rules applied.
pub(crate) fn run_examples(
    rules: &[Disambiguation],
    tokens: impl Fn(&str) -> Vec<TokenView>,
) -> Vec<TestFailure> {
    let mut failures = Vec::new();
    for rule in rules {
        for ex in &rule.examples {
            let toks = tokens(&ex.text);
            let found = toks
                .iter()
                .find(|t| t.text == ex.token)
                .or_else(|| toks.iter().find(|t| t.lower == ex.token.to_lowercase()));
            let problem = match found {
                None => format!("no token \"{}\"", ex.token),
                Some(t) if t.tags != ex.tags => {
                    format!(
                        "\"{}\" has tags {}, expected {}",
                        ex.token,
                        t.tags.join(","),
                        ex.tags.join(",")
                    )
                }
                Some(_) => continue,
            };
            failures.push(TestFailure {
                rule: rule.id.clone(),
                kind: "disambiguate",
                text: ex.text.clone(),
                problem,
            });
        }
    }
    failures
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(words: &[(&str, &str)]) -> Tokens {
        let items = words
            .iter()
            .enumerate()
            .map(|(i, (w, tags))| TokenView {
                kind: crate::text::token::TokenKind::Word,
                text: (*w).to_owned(),
                lower: w.to_lowercase(),
                tags: tags.split(',').map(String::from).collect(),
                lemmas: vec![w.to_lowercase()],
                first_word: i == 0,
                clause_start: i == 0,
                last_word: false,
                range: i..i + 1,
            })
            .collect();
        Tokens { items }
    }

    fn rule(toml_src: &str) -> Result<Disambiguation, String> {
        let def: DisambigDef = toml::from_str(toml_src).unwrap();
        compile(def).map_err(|e| e.1)
    }

    fn tags(t: &Tokens) -> Vec<String> {
        t.items.iter().map(|t| t.tags.join(",")).collect()
    }

    #[test]
    fn keep_remove_and_set() {
        let mut t = toks(&[
            ("to", "TO"),
            ("run", "VB,VBP,NN"),
            ("the", "DT"),
            ("can", "MD,NN,VB"),
        ]);
        let rules = [
            rule("id = \"a\"\npattern = [ { word = \"to\" }, { pos = \"VB\", mark = true } ]\nkeep = \"VB\"").unwrap(),
            rule("id = \"b\"\npattern = [ { pos = \"DT\" }, { pos = \"NN.*\", mark = true } ]\nremove = \"VB.*|MD\"").unwrap(),
            rule("id = \"c\"\npattern = [ { word = \"the\", mark = true } ]\nset = \"PDT,DT\"").unwrap(),
        ];
        apply(&rules, &mut t);
        assert_eq!(tags(&t), ["TO", "VB", "PDT,DT", "NN"]);
    }

    #[test]
    fn later_rules_see_earlier_changes_and_empty_results_are_skipped() {
        let mut t = toks(&[("x", "NN,VB")]);
        let rules = [
            rule("id = \"a\"\npattern = [ { mark = true } ]\nremove = \"NN\"").unwrap(),
            rule("id = \"b\"\npattern = [ { pos = \"NN\", mark = true } ]\nset = \"JJ\"").unwrap(),
            rule("id = \"c\"\npattern = [ { mark = true } ]\nkeep = \"RB\"").unwrap(),
        ];
        apply(&rules, &mut t);
        assert_eq!(tags(&t), ["VB"]);
    }

    #[test]
    fn validation() {
        let e = rule("id = \"a\"\npattern = [ { word = \"x\" } ]\nkeep = \"VB\"").unwrap_err();
        assert!(e.contains("exactly one pattern element needs mark"), "{e}");
        let e = rule("id = \"a\"\npattern = [ { mark = true } ]\nkeep = \"VB\"\nset = \"NN\"")
            .unwrap_err();
        assert!(e.contains("exactly one of keep, remove, or set"), "{e}");
        let e = rule("id = \"a\"\npattern = [ { mark = true } ]\nset = \"XX\"").unwrap_err();
        assert!(e.contains("unknown tag"), "{e}");
    }
}
