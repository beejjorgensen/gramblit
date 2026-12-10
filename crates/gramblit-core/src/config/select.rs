//! Applying a [`ResolvedConfig`] to the loaded rules: profile, enable/disable steps, and
//! overrides. See `docs/config.md` § Precedence, § Profiles, and § Overrides.

use super::{Layer, Pos, Profile, ResolvedConfig, Select};
use crate::diagnostic::{Category, Severity};
use crate::error::DataError;
use crate::rules::template::{Scope, Template};
use crate::rules::{Matcher, Rule};

/// What the config decided: which rules are on, and the severity floor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Selection {
    pub(crate) enabled: Vec<bool>,
    pub(crate) min_severity: Severity,
}

const BUILT_IN_PROFILES: &[&str] = &["minimal", "default", "strict"];

/// Applies overrides to `rules` in place and works out which are enabled.
pub(crate) fn apply(cfg: &ResolvedConfig, rules: &mut [Rule]) -> Result<Selection, DataError> {
    let profiles = user_profiles(cfg)?;
    let chosen = cfg.layers.iter().enumerate().rev().find_map(|(i, l)| {
        l.settings
            .profile
            .as_ref()
            .map(|p| (p.clone(), i, l.source.as_str()))
    });
    let (name, profile_level, source) = chosen.unwrap_or(("default".into(), 0, "built-in default"));
    let (mut enabled, profile_min) =
        resolve_profile(rules, &profiles, &name, source, &mut Vec::new())?;

    for layer in &cfg.layers {
        override_rules(layer, rules)?;
        let mut steps = layer.settings.select.clone();
        for o in &layer.settings.overrides {
            match o.enabled {
                Some(true) => steps.push(Select::Enable(o.id.clone(), o.pos)),
                Some(false) => steps.push(Select::Disable(o.id.clone(), o.pos)),
                None => {}
            }
        }
        run_steps(rules, &mut enabled, &steps, &layer.source)?;
    }

    let explicit = cfg
        .layers
        .iter()
        .enumerate()
        .rev()
        .find_map(|(i, l)| l.settings.min_severity.map(|s| (s, i)));
    let min_severity = match (explicit, profile_min) {
        (Some((_, i)), Some(p)) if i < profile_level => p,
        (Some((s, _)), _) => s,
        (None, Some(p)) => p,
        (None, None) => Severity::Info,
    };
    Ok(Selection {
        enabled,
        min_severity,
    })
}

/// User profiles from every layer; a later layer's profile replaces an earlier one's.
fn user_profiles(cfg: &ResolvedConfig) -> Result<Vec<(Profile, &str)>, DataError> {
    let mut out: Vec<(Profile, &str)> = Vec::new();
    for layer in &cfg.layers {
        for p in &layer.settings.profiles {
            if BUILT_IN_PROFILES.contains(&p.name.as_str()) {
                return Err(error(
                    &layer.source,
                    p.pos,
                    format!("\"{}\" is a built-in profile", p.name),
                ));
            }
            out.retain(|(q, _)| q.name != p.name);
            out.push((p.clone(), layer.source.as_str()));
        }
    }
    Ok(out)
}

fn resolve_profile(
    rules: &[Rule],
    profiles: &[(Profile, &str)],
    name: &str,
    source: &str,
    visiting: &mut Vec<String>,
) -> Result<(Vec<bool>, Option<Severity>), DataError> {
    let defaults = || rules.iter().map(|r| r.info.enabled).collect::<Vec<bool>>();
    let in_cats = |r: &Rule, cats: &[Category]| cats.contains(&r.info.category);
    match name {
        "default" => return Ok((defaults(), None)),
        "minimal" => {
            let on = rules
                .iter()
                .map(|r| r.info.enabled && in_cats(r, &[Category::Grammar, Category::Typo]));
            return Ok((on.collect(), Some(Severity::Error)));
        }
        "strict" => {
            let on = rules
                .iter()
                .map(|r| r.info.enabled || in_cats(r, &[Category::Style, Category::Typography]));
            return Ok((on.collect(), None));
        }
        _ => {}
    }
    let Some((p, psource)) = profiles.iter().find(|(p, _)| p.name == name) else {
        return Err(DataError::new(
            source,
            format!("unknown profile \"{name}\""),
        ));
    };
    if visiting.iter().any(|v| v == name) {
        visiting.push(name.to_owned());
        return Err(error(
            psource,
            p.pos,
            format!("profile cycle: {}", visiting.join(" → ")),
        ));
    }
    visiting.push(name.to_owned());
    let base = p.extends.as_deref().unwrap_or("default");
    let (mut enabled, base_min) = resolve_profile(rules, profiles, base, psource, visiting)?;
    let steps: Vec<Select> = p
        .enable
        .iter()
        .map(|n| Select::Enable(n.clone(), p.pos))
        .chain(p.disable.iter().map(|n| Select::Disable(n.clone(), p.pos)))
        .collect();
    run_steps(rules, &mut enabled, &steps, psource)?;
    Ok((enabled, p.min_severity.or(base_min)))
}

/// Applies one level's steps: categories (and `DisableAll`) first, then rule ids, each in
/// order, so a rule id beats a category at the same level.
fn run_steps(
    rules: &[Rule],
    enabled: &mut [bool],
    steps: &[Select],
    source: &str,
) -> Result<(), DataError> {
    for step in steps {
        let (name, on, pos) = match step {
            Select::DisableAll => {
                enabled.iter_mut().for_each(|e| *e = false);
                continue;
            }
            Select::Enable(n, p) => (n, true, *p),
            Select::Disable(n, p) => (n, false, *p),
        };
        match Category::parse(name) {
            Some(cat) => {
                for (r, e) in rules.iter().zip(enabled.iter_mut()) {
                    if r.info.category == cat {
                        *e = on;
                    }
                }
            }
            None if rules.iter().any(|r| r.info.id == *name) => {}
            None => {
                return Err(error(
                    source,
                    pos,
                    format!("unknown rule or category \"{name}\""),
                ));
            }
        }
    }
    for step in steps {
        if let Select::Enable(n, _) | Select::Disable(n, _) = step
            && let Some(i) = rules.iter().position(|r| r.info.id == *n)
        {
            enabled[i] = matches!(step, Select::Enable(..));
        }
    }
    Ok(())
}

/// Applies a layer's `[rules.override.<id>]` severity, fixable, message, and params.
fn override_rules(layer: &Layer, rules: &mut [Rule]) -> Result<(), DataError> {
    for o in &layer.settings.overrides {
        let err = |msg: String| error(&layer.source, o.pos, msg);
        let rule = rules
            .iter_mut()
            .find(|r| r.info.id == o.id)
            .ok_or_else(|| err(format!("unknown rule \"{}\"", o.id)))?;
        if let Some(s) = o.severity {
            rule.info.severity = s;
        }
        if let Some(f) = o.fixable {
            rule.info.fixable = f;
            rule.variants.iter_mut().for_each(|v| v.fixable = f);
        }
        if let Some(msg) = &o.message {
            for v in &mut rule.variants {
                let scope = Scope {
                    groups: v.groups,
                    names: &v.names,
                    suggestion: true,
                };
                v.message = Template::parse(msg, &scope)
                    .map_err(|e| err(format!("{}: message: {e}", o.id)))?;
            }
            rule.info.message = msg.clone();
        }
        for (key, value) in &o.params {
            let Some(old) = rule.info.params.get(key) else {
                return Err(err(format!("rule \"{}\" has no param \"{key}\"", o.id)));
            };
            if !old.same_type(value) {
                return Err(err(format!(
                    "param \"{key}\" of \"{}\" must be of type {}",
                    o.id,
                    old.type_str()
                )));
            }
            rule.info.params.insert(key.clone(), value.clone());
        }
        for v in &rule.variants {
            if let Matcher::Builtin(b) = v.matcher {
                (b.check_params)(&rule.info.params).map_err(|e| err(format!("{}: {e}", o.id)))?;
            }
        }
    }
    Ok(())
}

fn error(source: &str, pos: Pos, message: String) -> DataError {
    DataError {
        file: source.to_owned(),
        line: pos.line,
        column: pos.column,
        message,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Override, Settings, parse_config};
    use crate::rules::RuleSetBuilder;

    fn rules() -> Vec<Rule> {
        RuleSetBuilder::bundled().build().rules
    }

    fn cfg(layers: &[(&str, Settings)]) -> ResolvedConfig {
        ResolvedConfig {
            layers: layers
                .iter()
                .map(|(s, l)| Layer {
                    source: (*s).into(),
                    settings: l.clone(),
                })
                .collect(),
            abbreviations: Vec::new(),
        }
    }

    fn file(text: &str) -> Settings {
        parse_config("c.toml", text, false).unwrap()
    }

    fn on(rules: &[Rule], sel: &Selection, id: &str) -> bool {
        sel.enabled[rules.iter().position(|r| r.info.id == id).unwrap()]
    }

    fn select(layers: &[(&str, Settings)]) -> Result<(Vec<Rule>, Selection), DataError> {
        let mut r = rules();
        let s = apply(&cfg(layers), &mut r)?;
        Ok((r, s))
    }

    #[test]
    fn built_in_profiles() {
        let (r, s) = select(&[]).unwrap();
        assert!(on(&r, &s, "a-an") && on(&r, &s, "its-its") && !on(&r, &s, "passive-voice"));
        assert_eq!(s.min_severity, Severity::Info);
        let (r, s) = select(&[("c", file("[general]\nprofile = \"minimal\""))]).unwrap();
        assert!(on(&r, &s, "a-an") && !on(&r, &s, "its-its") && !on(&r, &s, "double-space"));
        assert_eq!(s.min_severity, Severity::Error);
        let (r, s) = select(&[("c", file("[general]\nprofile = \"strict\""))]).unwrap();
        assert!(
            on(&r, &s, "passive-voice")
                && on(&r, &s, "smart-quotes")
                && !on(&r, &s, "oxford-comma")
        );
    }

    #[test]
    fn user_profiles_extend_and_cycles_fail() {
        let text = "[general]\nprofile = \"blog\"\n[profiles.blog]\nextends = \"base\"\nenable = [\"cliches\"]\n\
                    [profiles.base]\nextends = \"strict\"\ndisable = [\"typography\"]\nmin_severity = \"warning\"\n";
        let (r, s) = select(&[("c", file(text))]).unwrap();
        assert!(
            on(&r, &s, "cliches") && on(&r, &s, "passive-voice") && !on(&r, &s, "double-space")
        );
        assert_eq!(s.min_severity, Severity::Warning);
        let cyc = "[general]\nprofile = \"a\"\n[profiles.a]\nextends = \"b\"\n[profiles.b]\nextends = \"a\"\n";
        assert!(
            select(&[("c", file(cyc))])
                .unwrap_err()
                .message
                .contains("profile cycle: a → b → a")
        );
        let e = select(&[("c", file("[general]\nprofile = \"nope\""))]).unwrap_err();
        assert_eq!(e.to_string(), "c: error: unknown profile \"nope\"");
        let e = select(&[("c", file("[profiles.strict]\nenable = []"))]).unwrap_err();
        assert!(e.message.contains("built-in profile"));
    }

    #[test]
    fn levels_apply_in_order_and_ids_beat_categories() {
        let user = file("[rules]\ndisable = [\"style\", \"a-an\"]\n");
        let cli = Settings {
            select: vec![
                Select::Enable("passive-voice".into(), Pos::default()),
                Select::Disable("style".into(), Pos::default()),
                Select::Enable("a-an".into(), Pos::default()),
            ],
            ..Settings::default()
        };
        let (r, s) = select(&[("user", user), ("command line", cli)]).unwrap();
        assert!(on(&r, &s, "passive-voice") && !on(&r, &s, "wordiness") && on(&r, &s, "a-an"));
        let only = Settings {
            select: vec![
                Select::DisableAll,
                Select::Enable("usage".into(), Pos::default()),
            ],
            ..Settings::default()
        };
        let (r, s) = select(&[("cli", only)]).unwrap();
        assert!(on(&r, &s, "its-its") && !on(&r, &s, "a-an"));
        let e = select(&[("c", file("[rules]\nenable = [\"pasive-voice\"]"))]).unwrap_err();
        assert_eq!(
            e.to_string(),
            "c:2:11: error: unknown rule or category \"pasive-voice\""
        );
    }

    #[test]
    fn overrides() {
        let text = "[rules.override.long-sentence]\nenabled = true\nseverity = \"warning\"\nparams = { max_words = 20 }\n\
                    [rules.override.a-an]\nmessage = \"Write {suggestion}.\"\nfixable = false\n";
        let (r, s) = select(&[("c", file(text))]).unwrap();
        let ls = r.iter().find(|r| r.info.id == "long-sentence").unwrap();
        assert!(on(&r, &s, "long-sentence"));
        assert_eq!(
            (ls.info.severity, ls.info.params["max_words"].as_integer()),
            (Severity::Warning, Some(20))
        );
        let a = r.iter().find(|r| r.info.id == "a-an").unwrap();
        assert!(!a.info.fixable && a.variants.iter().all(|v| !v.fixable));
        let bad = |t: &str| select(&[("c", file(t))]).unwrap_err().message;
        assert!(bad("[rules.override.nope]\nenabled = true").contains("unknown rule \"nope\""));
        assert!(
            bad("[rules.override.long-sentence]\nparams = { max_wrds = 3 }")
                .contains("has no param \"max_wrds\"")
        );
        assert!(
            bad("[rules.override.long-sentence]\nparams = { max_words = \"3\" }")
                .contains("must be of type integer")
        );
        assert!(
            bad("[rules.override.long-sentence]\nparams = { max_words = 0 }")
                .contains("at least 1")
        );
        assert!(bad("[rules.override.a-an]\nmessage = \"{9}\"").contains("past the last group"));
        let set = Override {
            id: "oxford-comma".into(),
            params: toml::toml! { prefer = "never" },
            ..Override::default()
        };
        let cli = Settings {
            overrides: vec![set],
            ..Settings::default()
        };
        let (r, _) = select(&[("cli", cli)]).unwrap();
        let ox = r.iter().find(|r| r.info.id == "oxford-comma").unwrap();
        assert_eq!(ox.info.params["prefer"].as_str(), Some("never"));
    }

    #[test]
    fn min_severity_follows_the_highest_level() {
        let user = file("[general]\nmin_severity = \"info\"\n");
        let cli = Settings {
            profile: Some("minimal".into()),
            ..Settings::default()
        };
        let (_, s) = select(&[("user", user.clone()), ("cli", cli.clone())]).unwrap();
        assert_eq!(
            s.min_severity,
            Severity::Error,
            "profile chosen at a higher level wins"
        );
        let (_, s) = select(&[("cli-profile", cli), ("cli-sev", user)]).unwrap();
        assert_eq!(s.min_severity, Severity::Info);
    }
}
