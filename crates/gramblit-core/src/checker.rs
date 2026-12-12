//! `Checker`: compile once, then check many buffers. Wires the pipeline stages together
//! (see `docs/architecture.md` § Pipeline).

use std::cell::RefCell;

use crate::config::ResolvedConfig;
use crate::config::select;
use crate::diagnostic::{Diagnostic, Severity, sort_and_dedup};
use crate::directives::{self, Warning};
use crate::error::DataError;
use crate::lexicon::Lexicon;
use crate::lexicon::disambig::{self, Disambiguation};
use crate::lexicon::tag::tag_sentence;
use crate::markup::{self, InputFormat, LatexCommands};
use crate::rules::pattern::{TokenView, Tokens};
use crate::rules::run::{Env, Spell, pattern_diagnostics, regex_diagnostics};
use crate::rules::{Example, Rule, RuleInfo, RuleSet, TestFailure, examples};
use crate::spell::{Dictionary, LexiconSpeller, SpellChecker};
use crate::text::{self, Abbreviations};

/// Holds compiled rules, the lexicon, and settings. `check` is cheap and takes `&self`.
#[derive(Debug)]
pub struct Checker {
    rules: Vec<Rule>,
    disambig: Vec<Disambiguation>,
    enabled: Vec<bool>,
    min_severity: Severity,
    lexicon: Lexicon,
    abbrevs: Abbreviations,
    latex: LatexCommands,
    dictionary: Dictionary,
}

/// What [`Checker::check_full`] found.
#[derive(Debug, Default)]
pub struct Report {
    /// Sorted, deduplicated, and filtered by severity.
    pub diagnostics: Vec<Diagnostic>,
    /// Problems with inline directives.
    pub warnings: Vec<Warning>,
    /// Why the spell checker failed, if it did. Spelling stopped at that point.
    pub spell_error: Option<String>,
}

impl Checker {
    /// Applies `cfg` (profile, enable/disable, overrides) to `rules`.
    /// Errors name the config source and, when known, the position.
    pub fn new(
        cfg: &ResolvedConfig,
        mut rules: RuleSet,
        lexicon: Lexicon,
    ) -> Result<Self, DataError> {
        let mut abbrevs = Abbreviations::bundled();
        for list in &cfg.abbreviations {
            abbrevs.add(list);
        }
        let selection = select::apply(cfg, &mut rules.rules)?;
        let mut dictionary = Dictionary::default();
        for words in &cfg.words {
            dictionary.add(words);
        }
        let mut latex = LatexCommands::bundled();
        for more in cfg.layers.iter().filter_map(|l| l.settings.latex.as_ref()) {
            latex.extend(more);
        }
        Ok(Self {
            rules: rules.rules,
            disambig: rules.disambig,
            enabled: selection.enabled,
            min_severity: selection.min_severity,
            lexicon,
            abbrevs,
            latex,
            dictionary,
        })
    }

    /// Diagnostics for `src`, sorted and deduplicated, with spans into `src`.
    /// Diagnostics below the configured minimum severity are left out.
    pub fn check(&self, src: &str, format: InputFormat) -> Vec<Diagnostic> {
        self.check_full(src, format, None).diagnostics
    }

    /// Like [`Checker::check`], with spell checking when `spell` is given and the
    /// `spelling` rule is on, plus warnings about the document's inline directives.
    pub fn check_full(
        &self,
        src: &str,
        format: InputFormat,
        spell: Option<&mut dyn SpellChecker>,
    ) -> Report {
        let mut report = self.check_with(src, format, &|i| self.enabled[i], spell);
        report
            .diagnostics
            .retain(|d| d.severity <= self.min_severity);
        report
    }

    /// Whether the `spelling` rule could run: it's loaded and enabled. (A directive can
    /// still turn it on in one document.)
    pub fn wants_spelling(&self) -> bool {
        self.rules
            .iter()
            .zip(&self.enabled)
            .any(|(r, on)| *on && r.info.id == "spelling")
    }

    /// Every loaded rule, with overrides applied, and whether it's enabled.
    pub fn rules(&self) -> impl Iterator<Item = (&RuleInfo, bool)> {
        self.rules
            .iter()
            .map(|r| &r.info)
            .zip(self.enabled.iter().copied())
    }

    /// One rule by id: its info, whether it's enabled, and its examples.
    pub fn rule(&self, id: &str) -> Option<(&RuleInfo, bool, &[Example])> {
        let i = self.rules.iter().position(|r| r.info.id == id)?;
        let r = &self.rules[i];
        Some((&r.info, self.enabled[i], &r.examples))
    }

    pub fn min_severity(&self) -> Severity {
        self.min_severity
    }

    /// Runs every rule's examples with only that rule enabled.
    pub fn test_rules(&self) -> Vec<TestFailure> {
        let mut failures = disambig::run_examples(&self.disambig, |text| self.tokens(text));
        failures.extend(examples::run(&self.rules, |i, text| {
            let mut speller = LexiconSpeller(&self.lexicon);
            self.check_with(text, InputFormat::Text, &|j| j == i, Some(&mut speller))
                .diagnostics
        }));
        failures
    }

    /// Every token of plain `text`, tagged and disambiguated.
    fn tokens(&self, text: &str) -> Vec<TokenView> {
        let prose = markup::filter(text, InputFormat::Text, &self.latex);
        text::analyze(&prose, &self.abbrevs)
            .iter()
            .flat_map(|p| &p.sentences)
            .flat_map(|s| self.tag(&prose.text, s).items)
            .collect()
    }

    fn tag(&self, prose: &str, sentence: &text::Sentence) -> Tokens {
        let analyses = tag_sentence(&self.lexicon, prose, sentence);
        let mut toks = Tokens::new(prose, sentence, analyses);
        disambig::apply(&self.disambig, &mut toks);
        toks
    }

    fn check_with(
        &self,
        src: &str,
        format: InputFormat,
        on: &dyn Fn(usize) -> bool,
        speller: Option<&mut dyn SpellChecker>,
    ) -> Report {
        let prose = markup::filter(src, format, &self.latex);
        let directives = directives::resolve(&prose.directives, &self.rules);
        let spell = speller.map(|checker| {
            RefCell::new(Spell {
                checker,
                dict: &self.dictionary,
                error: None,
            })
        });
        let env = Env {
            prose: &prose,
            lexicon: &self.lexicon,
            spell: spell.as_ref(),
        };
        let active: Vec<&Rule> = self
            .rules
            .iter()
            .enumerate()
            .filter(|(i, _)| on(*i) || directives.enables(*i))
            .map(|(_, r)| r)
            .collect();
        let mut out = Vec::new();
        for para in text::analyze(&prose, &self.abbrevs) {
            for rule in &active {
                regex_diagnostics(rule, para.range.clone(), &env, &mut out);
            }
            let fragment = prose.fragments.binary_search(&para.range.start).is_ok();
            for (n, sentence) in para.sentences.iter().enumerate() {
                let mut toks = self.tag(&prose.text, sentence);
                if fragment && n == 0 {
                    // A list item or table cell needn't start like a sentence.
                    toks.items.iter_mut().for_each(|t| t.first_word = false);
                }
                for rule in &active {
                    pattern_diagnostics(rule, &toks, &env, &mut out);
                }
            }
        }
        directives.filter(src, &self.rules, on, &mut out);
        sort_and_dedup(&mut out);
        let spell_error = spell.as_ref().and_then(|s| s.borrow_mut().error.take());
        Report {
            diagnostics: out,
            warnings: directives.warnings,
            spell_error,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexicon::LexiconBuilder;
    use crate::rules::RuleSetBuilder;

    fn bundled() -> Checker {
        let rules = RuleSetBuilder::bundled().build();
        Checker::new(
            &ResolvedConfig::default(),
            rules,
            LexiconBuilder::bundled().build(),
        )
        .unwrap()
    }

    #[test]
    fn bundled_rule_examples_pass() {
        let failures: Vec<String> = bundled()
            .test_rules()
            .iter()
            .map(|f| f.to_string())
            .collect();
        assert!(failures.is_empty(), "{failures:#?}");
    }

    /// `--test-rules` runs each rule alone. This runs every bundled rule's examples with
    /// all default rules on too, to catch one rule breaking another: a `bad` example must
    /// still be flagged by its rule, a `good` one must get nothing from any default
    /// grammar, usage, or typo rule (spelling aside), and no other fixable rule may touch a `bad` example's
    /// reported span (its fix would fight this rule's).
    #[test]
    fn bundled_examples_hold_with_all_default_rules() {
        use crate::diagnostic::Category;
        let c = bundled();
        let serious = |d: &Diagnostic| {
            matches!(
                d.category,
                Category::Grammar | Category::Usage | Category::Typo
            )
        };
        let mut failures = Vec::new();
        for (i, rule) in c.rules.iter().enumerate() {
            let id = &rule.info.id;
            let on = |j: usize| j == i || c.enabled[j];
            let check = |text: &str| {
                let mut speller = LexiconSpeller(&c.lexicon);
                c.check_with(text, InputFormat::Text, &on, Some(&mut speller))
                    .diagnostics
            };
            for ex in &rule.examples {
                if let Some(bad) = &ex.bad {
                    let diags = check(bad);
                    let own: Vec<&Diagnostic> = diags.iter().filter(|d| &d.rule == id).collect();
                    if own.is_empty() {
                        failures.push(format!("{id}: bad \"{bad}\" not flagged with all rules on"));
                    }
                    for d in diags.iter().filter(|d| &d.rule != id && d.fixable) {
                        if own
                            .iter()
                            .any(|o| d.span.start < o.span.end && o.span.start < d.span.end)
                        {
                            failures.push(format!(
                                "{id}: bad \"{bad}\": {} also fixes \"{}\"",
                                d.rule,
                                &bad[d.span.start..d.span.end]
                            ));
                        }
                    }
                }
                if let Some(good) = &ex.good {
                    for d in check(good)
                        .iter()
                        .filter(|d| serious(d) && d.rule != "spelling")
                    {
                        failures.push(format!(
                            "{id}: good \"{good}\" gets {} at \"{}\"",
                            d.rule,
                            &good[d.span.start..d.span.end]
                        ));
                    }
                }
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
    }

    /// Alternatives found through the first-word index and by scanning must resolve the
    /// same way: earliest, then longest, then the first in the rule.
    #[test]
    fn indexed_and_scanned_alternatives_keep_rule_order() {
        let src = "[meta]\nname = \"t\"\nformat = 1\nlanguage = \"en\"\n\n\
                   [[rule]]\nid = \"t\"\ncategory = \"grammar\"\nmessage = \"m\"\n\n\
                   [[rule.variant]]\npattern = [ { pos = \"DT\" }, { word = \"cat\" } ]\nsuggest = [\"scanned\"]\n\n\
                   [[rule.variant]]\nphrases = [ [\"the cat\", \"indexed\"], [\"the cat sat\", \"longer\"] ]\n\n\
                   [[rule.variant]]\npattern = [ { word = \"sat\" } ]\nsuggest = [\"inside\"]\n";
        let mut rules = RuleSetBuilder::default();
        rules.add("t.toml", src).unwrap();
        let c = Checker::new(
            &ResolvedConfig::default(),
            rules.build(),
            LexiconBuilder::bundled().build(),
        )
        .unwrap();
        let got: Vec<String> = c
            .check("The cat sat. The cat ran.", InputFormat::Text)
            .iter()
            .map(|d| d.suggestions[0].replacement.clone())
            .collect();
        // "the cat sat" is the longest at its start, and "sat" overlaps it. In the second
        // sentence the scanned "The cat" and the indexed one tie, and the first variant wins.
        assert_eq!(got, ["Longer", "Scanned"]);
    }

    #[test]
    fn every_bundled_rule_has_bad_and_good_examples() {
        for rule in &bundled().rules {
            let bad = rule.examples.iter().any(|e| e.bad.is_some());
            let good = rule.examples.iter().any(|e| e.good.is_some());
            assert!(
                bad && good,
                "{} needs a bad and a good example",
                rule.info.id
            );
        }
    }

    #[test]
    fn check_maps_spans_to_the_source_and_sorts() {
        let src = "\u{feff}Café: It was a apple , I could of gone.\n";
        let diags = bundled().check(src, InputFormat::Text);
        let got: Vec<(&str, &str, Vec<&str>)> = diags
            .iter()
            .map(|d| {
                let sugg = d
                    .suggestions
                    .iter()
                    .map(|s| s.replacement.as_str())
                    .collect();
                (d.rule.as_str(), &src[d.span.start..d.span.end], sugg)
            })
            .collect();
        assert_eq!(
            got,
            [
                ("a-an", "a", vec!["an"]),
                ("space-before-punct", " ", vec![""]),
                ("could-of", "could of", vec!["could have"]),
            ]
        );
        assert_eq!(diags[0].message, "Use \"an\" before \"apple\".");
        assert_eq!(diags[0].span.start, 3 + "Café: It was ".len());
    }

    #[test]
    fn deletion_suggestion_widens_but_diagnostic_does_not() {
        let src = "It was the the best.";
        let d = &bundled().check(src, InputFormat::Text)[0];
        assert_eq!((d.span.start, d.span.end), (11, 14));
        let s = &d.suggestions[0];
        assert_eq!((s.span.start, s.span.end), (10, 14));
    }

    #[test]
    fn disabled_rules_do_not_run() {
        let mut c = bundled();
        c.enabled.iter_mut().for_each(|e| *e = false);
        assert!(c.check("It was a apple.", InputFormat::Text).is_empty());
    }

    #[test]
    fn disambiguation_runs_before_rules() {
        let mut rules = RuleSetBuilder::bundled();
        let modal = "[meta]\nname = \"t\"\nformat = 1\nlanguage = \"en\"\n\
                     [[rule]]\nid = \"modal\"\ncategory = \"grammar\"\nmessage = \"m\"\npattern = [ { pos = \"MD\" } ]\n";
        rules.add("t.toml", modal).unwrap();
        let c = Checker::new(
            &ResolvedConfig::default(),
            rules.build(),
            LexiconBuilder::bundled().build(),
        )
        .unwrap();
        let hits = |s: &str| {
            c.check(s, InputFormat::Text)
                .iter()
                .filter(|d| d.rule == "modal")
                .count()
        };
        assert_eq!(hits("I can go."), 1);
        assert_eq!(hits("The can is empty."), 0, "det-noun removed MD");
    }

    #[test]
    fn builtin_params_change_behavior_and_are_validated() {
        let head = "[meta]\nname = \"t\"\nformat = 1\nlanguage = \"en\"\n";
        let never = format!(
            "{head}[[rule]]\nid = \"no-serial\"\ncategory = \"punctuation\"\nmessage = \"Drop the comma before {{conj}}.\"\n\
             builtin = \"oxford-comma\"\nparams = {{ prefer = \"never\" }}\nexamples = [\n\
             {{ bad = \"Red, white, or blue.\", fix = \"Red, white or blue.\" }},\n\
             {{ good = \"Red, white or blue.\" }},\n]\n"
        );
        let mut rules = RuleSetBuilder::default();
        rules.add("t.toml", &never).unwrap();
        let c = Checker::new(
            &ResolvedConfig::default(),
            rules.build(),
            LexiconBuilder::bundled().build(),
        )
        .unwrap();
        let failures: Vec<String> = c.test_rules().iter().map(|f| f.to_string()).collect();
        assert!(failures.is_empty(), "{failures:#?}");
        let d = c.check("Red, white, or blue.", InputFormat::Text);
        assert_eq!(d[0].message, "Drop the comma before or.");

        let bad = never.replace("\"never\"", "\"sometimes\"");
        let e = RuleSetBuilder::default().add("t.toml", &bad).unwrap_err();
        assert!(
            e.message
                .contains("params.prefer must be one of: always, never"),
            "{e}"
        );
    }

    #[test]
    fn directives_turn_rules_off_and_on_by_region_and_line() {
        let c = bundled();
        let rules_at = |src: &str| -> Vec<(String, usize)> {
            let lines = crate::lines::LineIndex::new(src);
            c.check(src, InputFormat::Text)
                .iter()
                .map(|d| (d.rule.clone(), lines.position(src, d.span.start).0))
                .collect()
        };
        let src = "A apple.\ngramblit: disable a-an\nA apple.\ngramblit: enable\nA apple.\n";
        assert_eq!(rules_at(src), [("a-an".into(), 1), ("a-an".into(), 5)]);
        let src = "gramblit: disable grammar\nA apple.\ngramblit: enable a-an\nA apple.\n";
        assert_eq!(rules_at(src), [("a-an".into(), 4)]);
        let src = "gramblit: disable-next-line\n\nA apple.\nA apple.\n";
        assert_eq!(rules_at(src), [("a-an".into(), 4)]);
        let src = "gramblit: disable\nA apple.\ngramblit: enable\nA apple.\n";
        assert_eq!(rules_at(src), [("a-an".into(), 4)]);
    }

    #[test]
    fn directives_can_enable_off_rules_and_warn_about_unknown_names() {
        let c = bundled();
        let src = "It is very fine.\ngramblit: enable weasel-words, nope\nIt is very fine.\n";
        let Report {
            diagnostics: diags,
            warnings,
            ..
        } = c.check_full(src, InputFormat::Text, None);
        let rules: Vec<&str> = diags.iter().map(|d| d.rule.as_str()).collect();
        assert_eq!(rules, ["weasel-words"]);
        assert!(diags[0].span.start > 17);
        assert_eq!(warnings.len(), 1);
        assert_eq!(
            warnings[0].message,
            "unknown rule or category \"nope\" in directive"
        );
        assert_eq!(warnings[0].span.start, 17);
    }

    #[test]
    fn list_items_and_cells_need_no_capital_but_later_sentences_do() {
        let c = bundled();
        let md =
            "- an item, lowercase\n- another. then this\n\n| a | b |\n|---|---|\n| cell | x |\n";
        let rules: Vec<(String, usize)> = c
            .check(md, InputFormat::Markdown)
            .iter()
            .map(|d| (d.rule.clone(), d.span.start))
            .collect();
        assert_eq!(
            rules,
            [("sentence-capital".to_owned(), md.find("then").unwrap())]
        );
    }

    /// Flags the words it's told to, at character offsets, and records each line.
    struct Fake {
        bad: &'static [&'static str],
        lines: Vec<String>,
    }

    impl SpellChecker for Fake {
        fn check_line(&mut self, line: &str) -> Result<Vec<crate::spell::Misspelling>, String> {
            self.lines.push(line.to_owned());
            let mut out = Vec::new();
            for w in self.bad {
                if let Some(b) = line.find(w) {
                    out.push(crate::spell::Misspelling {
                        offset: line[..b].chars().count(),
                        word: (*w).to_owned(),
                        suggestions: vec!["fixed".into()],
                    });
                }
            }
            Ok(out)
        }
    }

    #[test]
    fn spelling_pads_skipped_words_and_maps_offsets_back() {
        let mut words = ResolvedConfig::default();
        words.words.push("Gramblit\n".into());
        let c = Checker::new(
            &words,
            RuleSetBuilder::bundled().build(),
            LexiconBuilder::bundled().build(),
        )
        .unwrap();
        let src = "# Café\n\nGramblit uses `snake_case` and fooBar; teh end.\n";
        let mut fake = Fake {
            bad: &["teh", "Café"],
            lines: Vec::new(),
        };
        let r = c.check_full(src, InputFormat::Markdown, Some(&mut fake));
        assert_eq!(fake.lines, ["Café", "         uses   and         teh end "]);
        let spelled: Vec<(&str, &str)> = r
            .diagnostics
            .iter()
            .filter(|d| d.rule == "spelling")
            .map(|d| (&src[d.span.start..d.span.end], d.message.as_str()))
            .collect();
        assert_eq!(
            spelled,
            [
                ("Café", "Unknown word \"Café\"."),
                ("teh", "Unknown word \"teh\".")
            ]
        );
        assert_eq!(
            r.diagnostics
                .iter()
                .find(|d| d.rule == "spelling")
                .unwrap()
                .suggestions[0]
                .replacement,
            "Fixed",
            "the suggestion takes the word's capital"
        );
    }

    #[test]
    fn spelling_errors_stop_spelling_and_are_reported() {
        struct Broken;
        impl SpellChecker for Broken {
            fn check_line(&mut self, _: &str) -> Result<Vec<crate::spell::Misspelling>, String> {
                Err("gone".into())
            }
        }
        let r = bundled().check_full("One. Two.", InputFormat::Text, Some(&mut Broken));
        assert_eq!(r.spell_error.as_deref(), Some("gone"));
    }
}
