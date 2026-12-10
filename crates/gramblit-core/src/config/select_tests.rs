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
        words: Vec::new(),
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
        on(&r, &s, "passive-voice") && on(&r, &s, "smart-quotes") && !on(&r, &s, "oxford-comma")
    );
}

#[test]
fn user_profiles_extend_and_cycles_fail() {
    let text = "[general]\nprofile = \"blog\"\n[profiles.blog]\nextends = \"base\"\nenable = [\"cliches\"]\n\
                [profiles.base]\nextends = \"strict\"\ndisable = [\"typography\"]\nmin_severity = \"warning\"\n";
    let (r, s) = select(&[("c", file(text))]).unwrap();
    assert!(on(&r, &s, "cliches") && on(&r, &s, "passive-voice") && !on(&r, &s, "double-space"));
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
        bad("[rules.override.long-sentence]\nparams = { max_words = 0 }").contains("at least 1")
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
