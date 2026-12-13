//! Message and suggestion templates (see `docs/rules.md` § Suggestions and messages).

use crate::lexicon::Lexicon;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Template {
    parts: Vec<Part>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Part {
    Lit(String),
    Group(usize, Option<Op>),
    Name(String, Option<Op>),
    Suggestion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    Lower,
    Upper,
    Capitalize,
    /// Inflect to the word with this Penn tag.
    Inflect(&'static str),
    /// Personal pronoun case: `true` for subject (`me` → `I`), `false` for object.
    Case(bool),
    /// A finite verb in the other number: `true` for singular (`are` → `is`), `false`
    /// for plural (`goes` → `go`).
    VerbNumber(bool),
}

/// Subject and object forms of the personal pronouns, for the `subject` and `object`
/// transforms. `you` and `it` are the same in both cases.
const PRONOUN_CASES: &[(&str, &str)] = &[
    ("I", "me"),
    ("he", "him"),
    ("she", "her"),
    ("we", "us"),
    ("they", "them"),
    ("who", "whom"),
    ("you", "you"),
    ("it", "it"),
];

/// Singular and plural finite forms of *be*, *have*, and *do* that `inflect` can't pair up
/// (the plural ones share a tag with the base form or the past), for `singular_verb` and
/// `plural_verb`.
const VERB_NUMBERS: &[(&str, &str)] = &[
    ("is", "are"),
    ("was", "were"),
    ("isn't", "aren't"),
    ("wasn't", "weren't"),
    ("has", "have"),
    ("hasn't", "haven't"),
    ("does", "do"),
    ("doesn't", "don't"),
];

/// What a placeholder can refer to, for checking a template when its rule loads.
pub(crate) struct Scope<'a> {
    /// Highest `{N}` allowed (`{0}` always is).
    pub(crate) groups: usize,
    pub(crate) names: &'a [String],
    pub(crate) suggestion: bool,
}

/// Values for rendering.
pub(crate) struct Ctx<'a> {
    /// `{0}`, `{1}`, …; missing ones render empty.
    pub(crate) groups: &'a [&'a str],
    /// Named regex groups and rule params, searched in order.
    pub(crate) names: &'a [(String, String)],
    pub(crate) suggestion: &'a str,
    pub(crate) lexicon: &'a Lexicon,
}

impl Template {
    pub(crate) fn parse(s: &str, scope: &Scope) -> Result<Self, String> {
        let mut parts = Vec::new();
        let mut lit = String::new();
        let mut rest = s;
        while let Some(i) = rest.find(['{', '}']) {
            lit.push_str(&rest[..i]);
            let tail = &rest[i..];
            if let Some(after) = tail.strip_prefix("{{") {
                lit.push('{');
                rest = after;
            } else if let Some(after) = tail.strip_prefix("}}") {
                lit.push('}');
                rest = after;
            } else if tail.starts_with('}') {
                return Err(format!(
                    "unmatched \"}}\" in \"{s}\" (write \"}}}}\" for a literal brace)"
                ));
            } else {
                let end = tail
                    .find('}')
                    .ok_or_else(|| format!("unclosed \"{{\" in \"{s}\""))?;
                if !lit.is_empty() {
                    parts.push(Part::Lit(std::mem::take(&mut lit)));
                }
                parts.push(placeholder(&tail[1..end], scope)?);
                rest = &tail[end + 1..];
            }
        }
        lit.push_str(rest);
        if !lit.is_empty() {
            parts.push(Part::Lit(lit));
        }
        Ok(Self { parts })
    }

    /// Renders the template. `None` if an inflection isn't in the lexicon and `strict` is set;
    /// otherwise a failed inflection leaves the text unchanged.
    pub(crate) fn render(&self, ctx: &Ctx, strict: bool) -> Option<String> {
        let mut out = String::new();
        for part in &self.parts {
            match part {
                Part::Lit(s) => out.push_str(s),
                Part::Suggestion => out.push_str(ctx.suggestion),
                Part::Group(n, op) => {
                    let text = ctx.groups.get(*n).copied().unwrap_or("");
                    out.push_str(&apply(*op, text, ctx.lexicon, strict)?);
                }
                Part::Name(name, op) => {
                    let text = ctx
                        .names
                        .iter()
                        .find(|(n, _)| n == name)
                        .map_or("", |(_, v)| v.as_str());
                    out.push_str(&apply(*op, text, ctx.lexicon, strict)?);
                }
            }
        }
        Some(out)
    }
}

fn placeholder(inner: &str, scope: &Scope) -> Result<Part, String> {
    let (name, op) = match inner.split_once(':') {
        Some((n, o)) => (n, Some(parse_op(o)?)),
        None => (inner, None),
    };
    if name == "suggestion" {
        return match (scope.suggestion, op) {
            (true, None) => Ok(Part::Suggestion),
            (true, Some(_)) => Err("{suggestion} doesn't take a transform".into()),
            (false, _) => Err("{suggestion} can only be used in a message".into()),
        };
    }
    if let Ok(n) = name.parse::<usize>() {
        if n > scope.groups {
            return Err(format!("{{{n}}} is past the last group ({})", scope.groups));
        }
        return Ok(Part::Group(n, op));
    }
    if scope.names.iter().any(|n| n == name) {
        return Ok(Part::Name(name.to_owned(), op));
    }
    Err(format!("unknown placeholder {{{inner}}}"))
}

fn parse_op(op: &str) -> Result<Op, String> {
    Ok(match op {
        "lower" => Op::Lower,
        "upper" => Op::Upper,
        "capitalize" => Op::Capitalize,
        "plural" => Op::Inflect("NNS"),
        "singular" => Op::Inflect("NN"),
        "base" => Op::Inflect("VB"),
        "past" => Op::Inflect("VBD"),
        "past_participle" => Op::Inflect("VBN"),
        "present_3s" => Op::Inflect("VBZ"),
        "gerund" => Op::Inflect("VBG"),
        "subject" => Op::Case(true),
        "object" => Op::Case(false),
        "singular_verb" => Op::VerbNumber(true),
        "plural_verb" => Op::VerbNumber(false),
        _ => return Err(format!("unknown transform \"{op}\"")),
    })
}

fn apply(op: Option<Op>, text: &str, lex: &Lexicon, strict: bool) -> Option<String> {
    Some(match op {
        None => text.to_owned(),
        Some(Op::Lower) => text.to_lowercase(),
        Some(Op::Upper) => text.to_uppercase(),
        Some(Op::Capitalize) => capitalize(text),
        Some(Op::Inflect(tag)) => match inflect(lex, text, tag) {
            Some(w) => w,
            None if strict => return None,
            None => text.to_owned(),
        },
        Some(Op::Case(subject)) => match pronoun_case(text, subject) {
            Some(w) => w.to_owned(),
            None if strict => return None,
            None => text.to_owned(),
        },
        Some(Op::VerbNumber(singular)) => match verb_number(lex, text, singular) {
            Some(w) => w,
            None if strict => return None,
            None => text.to_owned(),
        },
    })
}

/// The finite verb `text` in the singular (`true`) or plural: from [`VERB_NUMBERS`] for
/// *be*, *have*, and *do*, otherwise by inflection (`go` ↔ `goes`). Curly apostrophes count
/// as straight ones.
fn verb_number(lex: &Lexicon, text: &str, singular: bool) -> Option<String> {
    let straight = text.replace('’', "'");
    let fixed = VERB_NUMBERS.iter().find_map(|&(sg, pl)| {
        let (from, to) = if singular { (pl, sg) } else { (sg, pl) };
        from.eq_ignore_ascii_case(&straight).then_some(to)
    });
    if let Some(w) = fixed {
        return Some(w.to_owned());
    }
    if VERB_NUMBERS
        .iter()
        .any(|&(sg, pl)| [sg, pl].iter().any(|w| w.eq_ignore_ascii_case(&straight)))
    {
        // Already in the number asked for.
        return Some(text.to_owned());
    }
    inflect(lex, text, if singular { "VBZ" } else { "VB" })
}

/// `text` (a personal pronoun in either case, any letter case) in the subject or object case.
fn pronoun_case(text: &str, subject: bool) -> Option<&'static str> {
    PRONOUN_CASES
        .iter()
        .find(|(s, o)| s.eq_ignore_ascii_case(text) || o.eq_ignore_ascii_case(text))
        .map(|&(s, o)| if subject { s } else { o })
}

/// The word sharing a lemma with `text` and having `tag`. Readings of the same part of
/// speech as `tag` are tried first: the verb "saw" inflects as "see", not as the noun.
fn inflect(lex: &Lexicon, text: &str, tag: &str) -> Option<String> {
    let readings = lex.lookup(text)?;
    let class = &tag[..2];
    let same = |r: &&crate::lexicon::Reading| r.tags.iter().any(|t| t.starts_with(class));
    readings
        .iter()
        .filter(same)
        .chain(readings.iter().filter(|r| !same(r)))
        .find_map(|r| lex.inflect(&r.lemma, tag))
        .map(str::to_owned)
}

pub(crate) fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// `case = "preserve"`: follow the matched text's capitalization.
pub(crate) fn preserve_case(matched: &str, suggestion: &str) -> String {
    let letters: Vec<char> = matched.chars().filter(|c| c.is_alphabetic()).collect();
    if letters.len() > 1 && letters.iter().all(|c| c.is_uppercase()) {
        suggestion.to_uppercase()
    } else if matched.chars().next().is_some_and(char::is_uppercase) {
        capitalize(suggestion)
    } else {
        suggestion.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexicon::LexiconBuilder;

    const SCOPE: Scope = Scope {
        groups: 2,
        names: &[],
        suggestion: true,
    };

    fn render(
        t: &str,
        groups: &[&str],
        names: &[(String, String)],
        strict: bool,
    ) -> Option<String> {
        let names_list: Vec<String> = names.iter().map(|(n, _)| n.clone()).collect();
        let scope = Scope {
            names: &names_list,
            groups: groups.len().saturating_sub(1).max(SCOPE.groups),
            ..SCOPE
        };
        let lex = LexiconBuilder::bundled().build();
        let ctx = Ctx {
            groups,
            names,
            suggestion: "an",
            lexicon: &lex,
        };
        Template::parse(t, &scope).unwrap().render(&ctx, strict)
    }

    #[test]
    fn groups_names_suggestion_and_braces() {
        let names = [("max_words".to_owned(), "35".to_owned())];
        assert_eq!(
            render(
                "Use \"{suggestion}\" before \"{2}\" ({0}, {max_words}) {{x}}",
                &["a apple", "a", "apple"],
                &names,
                true
            )
            .unwrap(),
            "Use \"an\" before \"apple\" (a apple, 35) {x}"
        );
    }

    #[test]
    fn transforms() {
        let g = ["", "went", "child"];
        assert_eq!(
            render(
                "{1:base} {2:plural} {1:upper} {2:capitalize}",
                &g,
                &[],
                true
            )
            .unwrap(),
            "go children WENT Child"
        );
        assert_eq!(
            render(
                "{1:gerund} {1:present_3s} {1:past_participle}",
                &g,
                &[],
                true
            )
            .unwrap(),
            "going goes gone"
        );
        assert_eq!(render("{2:past}", &g, &[], true), None, "no past of a noun");
        let saw = ["", "saw"];
        assert_eq!(
            render("{1:past_participle} {1:plural}", &saw, &[], true).unwrap(),
            "seen saws",
            "a verb transform uses the verb reading, a noun one the noun"
        );
        let p = ["", "Me", "him", "she", "I", "you", "Whom"];
        assert_eq!(
            render(
                "{1:subject} {2:subject} {3:subject} {4:object} {5:object} {6:subject}",
                &p,
                &[],
                true
            )
            .unwrap(),
            "I he she me you who"
        );
        assert_eq!(render("{1:object}", &p, &[], true).unwrap(), "me");
        let caps = ["", "HIM", "WE"];
        assert_eq!(
            render("{1:subject} {2:object}", &caps, &[], true).unwrap(),
            "he us",
            "any letter case is recognized; case is restored for the whole suggestion later"
        );
        assert_eq!(render("{1:subject}", &g, &[], true), None, "not a pronoun");
        let v = ["", "are", "goes", "don’t", "were", "have"];
        assert_eq!(
            render(
                "{1:singular_verb} {2:plural_verb} {3:singular_verb} {4:singular_verb} {5:singular_verb}",
                &v,
                &[],
                true
            )
            .unwrap(),
            "is go doesn't was has"
        );
        assert_eq!(
            render("{1:plural_verb} {2:singular_verb}", &v, &[], true).unwrap(),
            "are goes",
            "a verb already in that number stays"
        );
        assert_eq!(
            render("{2:past}", &g, &[], false).unwrap(),
            "child",
            "lenient keeps the text"
        );
    }

    #[test]
    fn parse_errors() {
        let err = |t: &str, scope: &Scope| Template::parse(t, scope).unwrap_err();
        assert!(err("{3}", &SCOPE).contains("past the last group"));
        assert!(err("{nope}", &SCOPE).contains("unknown placeholder"));
        assert!(err("{1:shout}", &SCOPE).contains("unknown transform"));
        assert!(err("a } b", &SCOPE).contains("unmatched"));
        assert!(err("a { b", &SCOPE).contains("unclosed"));
        let no_sugg = Scope {
            suggestion: false,
            ..SCOPE
        };
        assert!(err("{suggestion}", &no_sugg).contains("only be used in a message"));
    }

    #[test]
    fn case_preservation() {
        assert_eq!(preserve_case("A", "an"), "An");
        assert_eq!(preserve_case("a", "an"), "an");
        assert_eq!(preserve_case("COULD OF", "could have"), "COULD HAVE");
        assert_eq!(preserve_case("Could of", "could have"), "Could have");
        assert_eq!(preserve_case(" ", ""), "");
    }
}
