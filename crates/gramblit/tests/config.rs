//! End-to-end config tests: user config, project discovery, `[project]` files, the
//! environment, `--check-config`, and `--print-config`. See `docs/config.md`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A fresh directory tree for one test: `xdg/gramblit/` is the user config dir.
fn tree(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("config-tests")
        .join(name);
    let _ = fs::remove_dir_all(&root);
    for (path, text) in files {
        let p = root.join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }
    fs::create_dir_all(root.join("xdg")).unwrap();
    root
}

/// Runs gramblit in `root` with `args`; returns (exit code, stdout, stderr).
fn run(root: &Path, args: &[&str], env: &[(&str, &str)]) -> (i32, String, String) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_gramblit"));
    cmd.current_dir(root)
        .args(args)
        .env("XDG_CONFIG_HOME", root.join("xdg"));
    for var in [
        "GRAMBLIT_CONFIG",
        "GRAMBLIT_PROFILE",
        "GRAMBLIT_FORMAT",
        "NO_COLOR",
    ] {
        cmd.env_remove(var);
    }
    cmd.env("GRAMBLIT_SPELL_BACKEND", "none");
    cmd.envs(env.iter().copied()).stdin(Stdio::null());
    let out = cmd.output().unwrap();
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
    (
        out.status.code().unwrap(),
        text(out.stdout),
        text(out.stderr),
    )
}

const APPLE: &str = "It was a apple.\n";
const RULE: &str = "[meta]\nname = \"x\"\nformat = 1\nlanguage = \"en\"\n[[rule]]\nid = \"no-apple\"\n\
                    category = \"style\"\nmessage = \"No apples.\"\nphrases = [[\"apple\", \"pear\"]]\n\
                    examples = [{ bad = \"An apple.\" }, { good = \"A pear.\" }]\n";

#[test]
fn user_config_then_project_config_per_file() {
    let root = tree(
        "layers",
        &[
            (
                "xdg/gramblit/config.toml",
                "[rules]\ndisable = [\"a-an\"]\n",
            ),
            ("a.txt", APPLE),
            (
                "p/.gramblit.toml",
                "[rules]\nenable = [\"a-an\"]\n[project]\nrules = [\"r/*.toml\"]\n",
            ),
            ("p/r/x.toml", RULE),
            ("p/sub/b.txt", APPLE),
        ],
    );
    let (code, out, err) = run(&root, &["a.txt", "p/sub/b.txt"], &[]);
    assert_eq!((code, err.as_str()), (1, ""));
    assert_eq!(
        out,
        "p/sub/b.txt:1:8: error: Use \"an\" before \"apple\". [a-an]\n\
         p/sub/b.txt:1:10: warning: No apples. [no-apple]\n"
    );
    let (code, out, _) = run(&root, &["--no-project-config", "p/sub/b.txt"], &[]);
    assert_eq!((code, out.as_str()), (0, ""));
    let (code, _, _) = run(&root, &["--no-user-config", "a.txt"], &[]);
    assert_eq!(code, 1);
}

#[test]
fn rules_d_lexical_order_and_explicit_config() {
    let root = tree(
        "rules-d",
        &[
            (
                "xdg/gramblit/rules.d/b.toml",
                &RULE.replace("No apples.", "B wins."),
            ),
            ("xdg/gramblit/rules.d/a.toml", RULE),
            ("other.toml", "[rules]\ndisable = [\"grammar\"]\n"),
            ("a.txt", APPLE),
        ],
    );
    let (_, out, _) = run(&root, &["a.txt"], &[]);
    assert!(out.contains("B wins. [no-apple]"), "{out}");
    let (_, out, _) = run(&root, &["-c", "other.toml", "a.txt"], &[]);
    assert!(
        !out.contains("[a-an]") && out.contains("[no-apple]"),
        "{out}"
    );
    let (code, _, err) = run(&root, &["-c", "missing.toml", "a.txt"], &[]);
    assert_eq!(
        (code, err.as_str()),
        (2, "missing.toml: error: file not found\n")
    );
}

#[test]
fn environment_and_command_line_levels() {
    let root = tree("env", &[("a.txt", "It was a apple. I like foo foo.\n")]);
    let (code, out, _) = run(
        &root,
        &["a.txt"],
        &[
            ("GRAMBLIT_PROFILE", "minimal"),
            ("GRAMBLIT_FORMAT", "jsonl"),
        ],
    );
    assert_eq!(code, 1);
    assert_eq!(out.lines().count(), 2, "{out}");
    assert!(out.starts_with('{'));
    let (_, out, _) = run(&root, &["-d", "grammar", "-e", "a-an", "a.txt"], &[]);
    assert!(
        out.contains("[a-an]") && out.contains("[repeated-word]"),
        "{out}"
    );
    let (_, out, _) = run(&root, &["--only", "typo", "a.txt"], &[]);
    assert_eq!(out.lines().count(), 1, "{out}");
    let (code, _, err) = run(&root, &["a.txt"], &[("GRAMBLIT_FORMAT", "xml")]);
    assert_eq!(code, 2);
    assert!(err.contains("GRAMBLIT_FORMAT=xml"), "{err}");
}

#[test]
fn set_and_min_severity() {
    let root = tree(
        "set",
        &[("a.txt", "One two three four five. It was a apple.\n")],
    );
    let (_, out, _) = run(
        &root,
        &[
            "-e",
            "long-sentence",
            "--set",
            "long-sentence.max_words=4",
            "a.txt",
        ],
        &[],
    );
    assert!(
        out.contains("Sentence is 5 words long (max 4). [long-sentence]"),
        "{out}"
    );
    let (_, out, _) = run(
        &root,
        &[
            "-e",
            "long-sentence",
            "--set",
            "long-sentence.max_words=4",
            "-s",
            "error",
            "a.txt",
        ],
        &[],
    );
    assert!(
        !out.contains("long-sentence") && out.contains("a-an"),
        "{out}"
    );
    let (code, _, err) = run(&root, &["--set", "nope", "a.txt"], &[]);
    assert_eq!(
        (code, err.as_str()),
        (2, "gramblit: --set nope: expected ID.PARAM=VALUE\n")
    );
}

#[test]
fn check_config_reports_every_bad_file() {
    let root = tree(
        "check",
        &[
            ("xdg/gramblit/config.toml", "[general]\nformat = \"xml\"\n"),
            ("xdg/gramblit/rules.d/r.toml", "[meta]\nname = 1\n"),
            ("p/.gramblit.toml", "[rules]\nenable = [\"nope\"]\n"),
        ],
    );
    let (code, out, err) = run(&root, &["--check-config"], &[]);
    assert_eq!((code, out.as_str()), (2, ""));
    assert!(
        err.contains("config.toml:2:10: error: format must be one of"),
        "{err}"
    );
    assert!(err.contains("r.toml:2:8: error:"), "{err}");
    fs::remove_dir_all(root.join("xdg/gramblit")).unwrap();
    let (code, _, err) = run(&root, &["--check-config", "p/x.txt"], &[]);
    assert_eq!(code, 2);
    assert!(
        err.contains(".gramblit.toml:2:11: error: unknown rule or category \"nope\""),
        "{err}"
    );
    assert_eq!(run(&root, &["--check-config"], &[]).0, 0);
}

#[test]
fn print_config_shows_sources() {
    let root = tree(
        "print",
        &[(
            ".gramblit.toml",
            "[general]\nmax_suggestions = 1\n[rules.override.long-sentence]\nparams = { max_words = 9 }\n",
        )],
    );
    let (code, out, _) = run(&root, &["--print-config", "-p", "strict"], &[]);
    assert_eq!(code, 0);
    assert!(
        out.contains("profile = \"strict\"  # command line\n"),
        "{out}"
    );
    let line = out
        .lines()
        .find(|l| l.starts_with("max_suggestions"))
        .unwrap();
    assert!(
        line.starts_with("max_suggestions = 1  # /") && line.ends_with("/print/.gramblit.toml"),
        "{line}"
    );
    assert!(out.contains("[rules.override.long-sentence]  # "), "{out}");
    assert!(out.contains("params = { max_words = 9 }"), "{out}");
    let parsed: toml::Table = toml::from_str(&out).unwrap();
    assert!(
        parsed["rules"]["enable"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v.as_str() == Some("passive-voice"))
    );
}

#[test]
fn test_rules_ignores_overrides_but_loads_project_rules() {
    let root = tree(
        "test-rules",
        &[
            (
                ".gramblit.toml",
                "[rules.override.long-sentence]\nparams = { max_words = 2 }\n[project]\nrules = [\"x.toml\"]\n",
            ),
            ("x.toml", RULE),
        ],
    );
    let (code, out, _) = run(&root, &["--test-rules"], &[]);
    assert_eq!((code, out.as_str()), (0, ""));
    fs::write(
        root.join("x.toml"),
        RULE.replace("A pear.", "An apple again."),
    )
    .unwrap();
    let (code, out, _) = run(&root, &["--test-rules"], &[]);
    assert_eq!(code, 1);
    assert!(out.starts_with("no-apple: good example"), "{out}");
}
