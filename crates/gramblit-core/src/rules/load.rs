//! Parsing and validating rule files, and compiling them into a [`RuleSet`].

use std::collections::HashSet;

use super::compile::compile_rule;
use super::schema::RuleFile;
use super::{Rule, RuleSet};
use crate::error::DataError;
use crate::lines::LineIndex;

/// The bundled rule files, one per category.
const BUNDLED: &[(&str, &str)] = &[
    (
        "grammar.toml",
        include_str!("../../../../data/en/rules/grammar.toml"),
    ),
    (
        "punctuation.toml",
        include_str!("../../../../data/en/rules/punctuation.toml"),
    ),
    (
        "typo.toml",
        include_str!("../../../../data/en/rules/typo.toml"),
    ),
];

/// Collects rule files in load order. A rule whose id is already loaded replaces it.
#[derive(Debug, Default)]
pub struct RuleSetBuilder {
    rules: Vec<Rule>,
}

impl RuleSetBuilder {
    /// A builder holding the bundled rules.
    pub fn bundled() -> Self {
        let mut b = Self::default();
        for (name, text) in BUNDLED {
            b.add(name, text)
                .unwrap_or_else(|e| panic!("bundled rules are valid (checked by a test): {e}"));
        }
        b
    }

    /// Adds a rule file. `name` is used in error messages and as the rules' source.
    pub fn add(&mut self, name: &str, text: &str) -> Result<(), DataError> {
        let lines = LineIndex::new(text);
        let error = |offset: usize, message: String| {
            let (line, column) = lines.position(text, offset);
            DataError {
                file: name.to_owned(),
                line,
                column,
                message,
            }
        };
        let file: RuleFile = toml::from_str(text)
            .map_err(|e| error(e.span().map_or(0, |s| s.start), e.message().to_owned()))?;
        if *file.meta.format.get_ref() != 1 {
            return Err(error(
                file.meta.format.span().start,
                "unsupported rule-file format (expected 1)".into(),
            ));
        }
        if file.meta.language.get_ref() != "en" {
            return Err(error(
                file.meta.language.span().start,
                "unsupported language (expected \"en\")".into(),
            ));
        }
        let mut seen = HashSet::new();
        let mut compiled = Vec::new();
        for def in file.rule {
            let start = def.span().start;
            let def = def.into_inner();
            if !seen.insert(def.id.get_ref().clone()) {
                let msg = format!("duplicate rule id \"{}\" in this file", def.id.get_ref());
                return Err(error(def.id.span().start, msg));
            }
            let rule =
                compile_rule(name, def).map_err(|(at, msg)| error(at.unwrap_or(start), msg))?;
            compiled.push(rule);
        }
        for rule in compiled {
            match self.rules.iter_mut().find(|r| r.info.id == rule.info.id) {
                Some(old) => *old = rule,
                None => self.rules.push(rule),
            }
        }
        Ok(())
    }

    pub fn build(self) -> RuleSet {
        RuleSet { rules: self.rules }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostic::Severity;

    const HEAD: &str = "[meta]\nname = \"t\"\nformat = 1\nlanguage = \"en\"\n";

    fn load(body: &str) -> Result<RuleSet, DataError> {
        let mut b = RuleSetBuilder::default();
        b.add("t.toml", &format!("{HEAD}{body}"))?;
        Ok(b.build())
    }

    fn err(body: &str) -> String {
        load(body).unwrap_err().to_string()
    }

    const OK: &str = "[[rule]]\nid = \"x\"\ncategory = \"typo\"\nmessage = \"m\"\nregex = 'x'\n";

    #[test]
    fn bundled_rules_load() {
        assert!(RuleSetBuilder::bundled().build().infos().count() > 0);
    }

    #[test]
    fn minimal_rule_and_defaults() {
        let set = load(OK).unwrap();
        let info = set.infos().next().unwrap();
        assert_eq!(
            (info.severity, info.enabled, info.fixable),
            (Severity::Warning, true, false)
        );
        assert_eq!(info.source, "t.toml");
    }

    #[test]
    fn unknown_keys_are_errors_with_position() {
        let e = err(
            "[[rule]]\nid = \"x\"\ncategory = \"typo\"\nmessage = \"m\"\nregex = 'x'\nsevrity = \"error\"\n",
        );
        assert!(
            e.starts_with("t.toml:10:1: error: unknown field `sevrity`"),
            "{e}"
        );
    }

    #[test]
    fn field_validation() {
        assert!(
            err(&OK.replace("id = \"x\"", "id = \"Bad_Id\""))
                .starts_with("t.toml:6:6: error: bad rule id")
        );
        assert!(err(&OK.replace("id = \"x\"", "id = \"style\"")).contains("not a category name"));
        assert!(err(&OK.replace("\"typo\"", "\"typos\"")).contains("unknown category \"typos\""));
        assert!(err(&format!("{OK}severity = \"fatal\"\n")).contains("unknown severity"));
        assert!(err(&format!("{OK}case = \"upper\"\n")).contains("case must be"));
        assert!(err(&format!("{OK}{OK}")).contains("duplicate rule id"));
        assert!(err(&OK.replace("regex = 'x'", "regex = 'x('")).contains("bad regex"));
        assert!(
            err(&format!("{OK}pattern = [{{ word = \"a\" }}]\n")).contains("exactly one matcher")
        );
        assert!(err(&OK.replace("regex = 'x'", "builtin = \"nope\"")).contains("unknown builtin"));
        assert!(err(&OK.replace("\"m\"", "\"{2}\"")).contains("past the last group"));
        assert!(err(&format!("{OK}examples = [{{ fix = \"y\" }}]\n")).contains("fix needs bad"));
        assert!(
            err(&format!("{OK}suggest = [\"{{suggestion}}\"]\n"))
                .contains("only be used in a message")
        );
        assert!(
            err(&format!("{OK}params = {{ n = 1 }}\nmessage2 = 1\n")).contains("unknown field")
        );
        let e = RuleSetBuilder::default()
            .add(
                "t.toml",
                "[meta]\nname = \"t\"\nformat = 2\nlanguage = \"en\"\n",
            )
            .unwrap_err();
        assert_eq!(
            e.to_string(),
            "t.toml:3:10: error: unsupported rule-file format (expected 1)"
        );
    }

    #[test]
    fn variants_inherit_and_may_not_share_a_matcher() {
        let body = "[[rule]]\nid = \"v\"\ncategory = \"grammar\"\nmessage = \"m\"\nfixable = true\nsuggest = [\"z\"]\n\
                    [[rule.variant]]\npattern = [{ word = \"a\" }]\n\
                    [[rule.variant]]\npattern = [{ word = \"b\" }]\nfixable = false\nmessage = \"n {1}\"\n";
        let set = load(body).unwrap();
        let v = &set.rules[0].variants;
        assert_eq!(
            (v.len(), v[0].fixable, v[1].fixable, v[0].suggest.len()),
            (2, true, false, 1)
        );
        let bad = body.replace("suggest = [\"z\"]", "regex = 'q'");
        assert!(err(&bad).contains("can't have its own matcher"));
    }

    #[test]
    fn later_files_replace_rules_by_id() {
        let mut b = RuleSetBuilder::default();
        b.add("a.toml", &format!("{HEAD}{OK}")).unwrap();
        b.add(
            "b.toml",
            &format!("{HEAD}{}", OK.replace("\"m\"", "\"new\"")),
        )
        .unwrap();
        let set = b.build();
        let infos: Vec<_> = set.infos().collect();
        assert_eq!(
            (
                infos.len(),
                infos[0].message.as_str(),
                infos[0].source.as_str()
            ),
            (1, "new", "b.toml")
        );
    }

    #[test]
    fn phrases_take_no_suggest() {
        let body = "[[rule]]\nid = \"p\"\ncategory = \"style\"\nmessage = \"m\"\nsuggest = [\"x\"]\nphrases = [[\"a b\", \"c\"]]\n";
        assert!(err(body).contains("not suggest"));
    }
}
