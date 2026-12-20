//! End-to-end spelling tests against a fake `hunspell` on `PATH` that flags "teh".
//! See `docs/spelling.md`.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const FAKE: &str = r#"#!/bin/sh
case "$*" in *"-d xx_XX"*) echo "Can't open affix or dictionary files for dictionary named xx_XX." >&2; exit 1;; esac
echo "@(#) fake hunspell"
while IFS= read -r line; do
  case "$line" in
    "!") ;;
    ^*) printf '%s\n' "$line" | awk '{ i = index($0, "teh"); if (i) printf "& teh 2 %d: the, ten\n", i - 1 }'; echo ;;
  esac
done
"#;

/// A directory with the fake backend and the given files; returns its path.
fn setup(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("spelling-tests")
        .join(name);
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("bin")).unwrap();
    fs::create_dir_all(root.join("xdg")).unwrap();
    let fake = root.join("bin/hunspell");
    fs::write(&fake, FAKE).unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    for (path, text) in files {
        let p = root.join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }
    root
}

fn run(root: &Path, args: &[&str], stdin: &str) -> (i32, String, String) {
    use std::io::Write;
    let path = format!(
        "{}:{}",
        root.join("bin").display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let mut child = Command::new(env!("CARGO_BIN_EXE_gramblit"))
        .current_dir(root)
        .args(args)
        .env("PATH", path)
        .env("XDG_CONFIG_HOME", root.join("xdg"))
        .env("HOME", root)
        .env_remove("GRAMBLIT_SPELL_BACKEND")
        .env_remove("GRAMBLIT_LANG")
        .env_remove("GRAMBLIT_CONFIG")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
    (
        out.status.code().unwrap(),
        text(out.stdout),
        text(out.stderr),
    )
}

#[test]
fn misspellings_are_reported_with_suggestions() {
    let root = setup("basic", &[]);
    let (code, out, err) = run(
        &root,
        &["--spell-backend", "hunspell", "-o", "json"],
        "It was teh end.\n",
    );
    assert_eq!((code, err.as_str()), (1, ""));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let d = &v["files"][0]["diagnostics"][0];
    assert_eq!(
        (d["rule"].as_str(), d["column"].as_u64()),
        (Some("spelling"), Some(8))
    );
    assert_eq!(d["message"], "Unknown word \"teh\".");
    assert_eq!(d["suggestions"][0]["replacement"], "the");
    assert_eq!(d["fixable"], false);
}

#[test]
fn a_repeated_misspelling_is_reported_each_time() {
    // The second "teh" comes from the run's cache, not the backend.
    let root = setup("repeat", &[]);
    let (code, out, err) = run(
        &root,
        &["--spell-backend", "hunspell", "-o", "json"],
        "It was teh end.\nThen teh again, and teh.\n",
    );
    assert_eq!((code, err.as_str()), (1, ""));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let got: Vec<_> = v["files"][0]["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| {
            (
                d["rule"].as_str().unwrap().to_string(),
                d["line"].as_u64().unwrap(),
                d["column"].as_u64().unwrap(),
                d["suggestions"][0]["replacement"]
                    .as_str()
                    .unwrap()
                    .to_string(),
            )
        })
        .collect();
    let want: Vec<_> = [(1, 8), (2, 6), (2, 21)]
        .iter()
        .map(|&(l, c)| ("spelling".to_string(), l, c, "the".to_string()))
        .collect();
    assert_eq!(got, want);
}

#[test]
fn spelling_can_be_turned_off_or_told_about_words() {
    let root = setup(
        "off",
        &[
            ("xdg/gramblit/dictionary.txt", "teh\n"),
            ("words.txt", "teh\n"),
        ],
    );
    assert_eq!(run(&root, &["--no-spell"], "It was teh end.\n").0, 0);
    assert_eq!(
        run(&root, &["--spell-backend", "none"], "It was teh end.\n").0,
        0
    );
    assert_eq!(
        run(&root, &[], "It was teh end.\n").0,
        0,
        "user dictionary.txt"
    );
    assert_eq!(run(&root, &["--no-user-config"], "It was teh end.\n").0, 1);
    assert_eq!(
        run(
            &root,
            &["--no-user-config", "--dict", "words.txt"],
            "It was teh end.\n"
        )
        .0,
        0
    );
    let (code, _, _) = run(
        &root,
        &["--no-user-config"],
        "<!-- gramblit-disable-next-line spelling -->\nIt was teh end.\n",
    );
    assert_eq!(code, 1, "plain text doesn't read HTML comments");
    let (code, _, _) = run(
        &root,
        &["--no-user-config", "-f", "markdown"],
        "<!-- gramblit-disable-next-line spelling -->\nIt was teh end.\n",
    );
    assert_eq!(code, 0);
}

#[test]
fn a_missing_dictionary_warns_once_and_carries_on() {
    let root = setup(
        "missing",
        &[("a.txt", "It was teh end.\n"), ("b.txt", "Teh.\n")],
    );
    let (code, out, err) = run(&root, &["--lang", "xx_XX", "a.txt", "b.txt"], "");
    assert_eq!((code, out.as_str()), (0, ""));
    assert_eq!(
        err,
        "gramblit: spelling disabled: hunspell: Can't open affix or dictionary files for dictionary named xx_XX.\n"
    );
}
