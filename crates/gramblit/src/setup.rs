//! Building a [`Checker`] from every config source, once per project. See `docs/config.md`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use gramblit_core::{
    Checker, Layer, LexiconBuilder, ResolvedConfig, RuleSetBuilder, Settings, parse_config,
};

use crate::cli::Args;
use crate::config_discovery::{self as disc, Source, UserFiles};

/// Everything that's the same for every input: user files, environment, command line.
pub(crate) struct Setup {
    user: UserFiles,
    user_settings: Option<Settings>,
    env: Settings,
    cli: Settings,
    extra_rules: Vec<Source>,
    builtin_rules: bool,
    project_search: bool,
    /// `--test-rules`: config files are still validated, but rules keep their own settings,
    /// because examples are written against them.
    test_rules: bool,
    /// Built checkers by project config path (`None`: no project config).
    cache: BTreeMap<Option<PathBuf>, Result<Built, Vec<String>>>,
}

/// A checker and the config it was built from.
pub(crate) struct Built {
    pub(crate) checker: Checker,
    pub(crate) config: ResolvedConfig,
}

impl Setup {
    /// Reads the user files, environment, and `-r` files. Errors are `gramblit`-style lines.
    pub(crate) fn new(args: &Args, cli: Settings) -> Result<Self, Vec<String>> {
        let mut errors = Vec::new();
        let user =
            disc::user_files(args.config.as_deref(), args.no_user_config).unwrap_or_else(|e| {
                errors.extend(e);
                UserFiles::default()
            });
        let user_settings = user.config.as_ref().and_then(|c| {
            parse_config(&c.name, &c.text, false)
                .map_err(|e| errors.push(e.to_string()))
                .ok()
        });
        let env = disc::env_settings().unwrap_or_else(|e| {
            errors.push(e);
            Settings::default()
        });
        let extra_rules = args
            .rules
            .iter()
            .filter_map(|p| disc::read_required(p).map_err(|e| errors.push(e)).ok())
            .collect::<Vec<Source>>();
        if !errors.is_empty() {
            // Report the other user files' problems too, so one run shows them all.
            for f in user.rules.iter().chain(&extra_rules) {
                if let Err(e) = RuleSetBuilder::default().add(&f.name, &f.text) {
                    errors.push(e.to_string());
                }
            }
            if let Some(f) = &user.lexicon
                && let Err(e) = LexiconBuilder::default().add(&f.name, &f.text)
            {
                errors.push(e.to_string());
            }
            return Err(errors);
        }
        Ok(Self {
            user,
            user_settings,
            env,
            cli,
            extra_rules,
            builtin_rules: !args.no_builtin_rules,
            project_search: !args.no_project_config,
            test_rules: args.test_rules,
            cache: BTreeMap::new(),
        })
    }

    /// The project config that applies to files in `dir`, if any.
    pub(crate) fn project_for(&self, dir: &Path) -> Option<PathBuf> {
        self.project_search
            .then(|| disc::find_project(dir))
            .flatten()
    }

    /// The checker for one project (built on first use).
    pub(crate) fn get(&mut self, project: Option<PathBuf>) -> Result<&Built, &[String]> {
        if !self.cache.contains_key(&project) {
            let built = self.build(project.as_deref());
            self.cache.insert(project.clone(), built);
        }
        self.cache[&project].as_ref().map_err(Vec::as_slice)
    }

    fn build(&self, project: Option<&Path>) -> Result<Built, Vec<String>> {
        let mut errors = Vec::new();
        let mut layers = Vec::new();
        let mut rule_files: Vec<Source> = self.user.rules.clone();
        let mut lexicons: Vec<Source> = self.user.lexicon.iter().cloned().collect();
        let mut words: Vec<Source> = self.user.dictionary.iter().cloned().collect();

        if let (Some(c), Some(s)) = (&self.user.config, &self.user_settings) {
            layers.push(Layer {
                source: c.name.clone(),
                settings: s.clone(),
            });
        }
        if let Some(path) = project {
            match disc::read_required(path).and_then(|src| {
                parse_config(&src.name, &src.text, true)
                    .map(|s| (src.name, s))
                    .map_err(|e| e.to_string())
            }) {
                Err(e) => errors.push(e),
                Ok((name, settings)) => {
                    if let Some(p) = &settings.project {
                        let base = path.parent().unwrap_or(Path::new("."));
                        let mut read = |globs: &[String], into: &mut Vec<Source>| {
                            for file in globs.iter().flat_map(|g| disc::glob(base, g)) {
                                match disc::read_required(&file) {
                                    Ok(src) => into.push(src),
                                    Err(e) => errors.push(format!("{e} (from {name} [project])")),
                                }
                            }
                        };
                        read(&p.rules, &mut rule_files);
                        read(&p.lexicon, &mut lexicons);
                        read(&p.dictionary, &mut words);
                    }
                    layers.push(Layer {
                        source: name,
                        settings,
                    });
                }
            }
        }
        layers.push(Layer {
            source: "environment".into(),
            settings: self.env.clone(),
        });
        layers.push(Layer {
            source: "command line".into(),
            settings: self.cli.clone(),
        });
        rule_files.extend(self.extra_rules.iter().cloned());
        for layer in &layers {
            for d in &layer.settings.dictionaries {
                match disc::read_required(&disc::dictionary_path(d, &layer.source)) {
                    Ok(src) => words.push(src),
                    Err(e) => errors.push(format!("{e} (from {})", layer.source)),
                }
            }
        }

        let (rules, rule_errors) = self.rules(&rule_files);
        errors.extend(rule_errors);
        let mut lexicon = LexiconBuilder::bundled();
        for f in &lexicons {
            if let Err(e) = lexicon.add(&f.name, &f.text) {
                errors.push(e.to_string());
            }
        }
        let config = ResolvedConfig {
            layers,
            abbreviations: self
                .user
                .abbreviations
                .iter()
                .map(|a| a.text.clone())
                .collect(),
            words: words.into_iter().map(|w| w.text).collect(),
        };
        if !errors.is_empty() {
            return Err(errors);
        }
        let lexicon = lexicon.build();
        let checker = if self.test_rules {
            // Validate the config against the rules, then test the rules as written.
            Checker::new(
                &config,
                self.rules(&rule_files).0.build(),
                LexiconBuilder::default().build(),
            )
            .map_err(|e| vec![e.to_string()])?;
            let plain = ResolvedConfig {
                layers: Vec::new(),
                ..config.clone()
            };
            Checker::new(&plain, rules.build(), lexicon)
        } else {
            Checker::new(&config, rules.build(), lexicon)
        };
        let checker = checker.map_err(|e| vec![e.to_string()])?;
        Ok(Built { checker, config })
    }

    /// The bundled rules (unless `--no-builtin-rules`) plus `files`, and any errors.
    fn rules(&self, files: &[Source]) -> (RuleSetBuilder, Vec<String>) {
        let mut rules = if self.builtin_rules {
            RuleSetBuilder::bundled()
        } else {
            RuleSetBuilder::default()
        };
        let errors = files
            .iter()
            .filter_map(|f| rules.add(&f.name, &f.text).err().map(|e| e.to_string()))
            .collect();
        (rules, errors)
    }
}
