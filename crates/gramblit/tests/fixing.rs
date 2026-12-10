//! End-to-end `--diff` and `--write` tests. See `docs/cli.md` § Fixing.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn dir(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("fixing-tests")
        .join(name);
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("xdg")).unwrap();
    for (path, text) in files {
        let p = root.join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }
    root
}

fn run(root: &Path, args: &[&str], stdin: &str) -> (i32, String, String) {
    use std::io::Write;
    let mut child = Command::new(env!("CARGO_BIN_EXE_gramblit"))
        .current_dir(root)
        .args(args)
        .env("XDG_CONFIG_HOME", root.join("xdg"))
        .env("GRAMBLIT_SPELL_BACKEND", "none")
        .env_remove("GRAMBLIT_FORMAT")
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

const BAD: &str = "It was a apple.\nI could of gone.\nHe don't care.\n";
const FIXED: &str = "It was an apple.\nI could have gone.\nHe don't care.\n";

#[test]
fn diff_applies_with_patch_and_skips_clean_files() {
    let root = dir(
        "diff",
        &[("docs/a.txt", BAD), ("clean.txt", "All good here.\n")],
    );
    let (code, out, err) = run(&root, &["--diff", "docs/a.txt", "clean.txt"], "");
    assert_eq!((code, err.as_str()), (1, ""));
    assert!(
        out.starts_with("--- a/docs/a.txt\n+++ b/docs/a.txt\n"),
        "{out}"
    );
    assert!(!out.contains("clean.txt"));
    let mut patch = Command::new("patch")
        .args(["-p1", "--quiet"])
        .current_dir(&root)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write;
    patch
        .stdin
        .take()
        .unwrap()
        .write_all(out.as_bytes())
        .unwrap();
    assert!(patch.wait().unwrap().success());
    assert_eq!(fs::read_to_string(root.join("docs/a.txt")).unwrap(), FIXED);
    let (code, out, _) = run(&root, &["--diff", "clean.txt"], "");
    assert_eq!((code, out.as_str()), (0, ""));
}

#[test]
fn diff_of_stdin_uses_the_stdin_name_and_honors_min_severity() {
    let root = dir("diff-stdin", &[]);
    let (_, out, _) = run(&root, &["--diff"], BAD);
    assert!(out.starts_with("--- -\n+++ -\n"), "{out}");
    let (_, out, _) = run(&root, &["--diff", "--stdin-filename", "x.txt"], BAD);
    assert!(out.starts_with("--- x.txt\n+++ x.txt\n"), "{out}");
    let (code, out, _) = run(
        &root,
        &["--diff", "-s", "error", "-d", "a-an,could-of"],
        BAD,
    );
    assert_eq!((code, out.as_str()), (0, ""));
}

#[test]
fn write_fixes_in_place_and_reports_what_is_left() {
    let root = dir("write", &[("a.txt", BAD)]);
    let (code, out, err) = run(&root, &["--write", "-e", "subject-verb-basic", "a.txt"], "");
    assert_eq!(fs::read_to_string(root.join("a.txt")).unwrap(), FIXED);
    assert_eq!((code, out.as_str()), (1, ""));
    assert_eq!(
        err,
        "a.txt:3:4: error: \"don't\" doesn't agree with \"He\". [subject-verb-basic]\n"
    );
    fs::write(root.join("b.txt"), "Its a dog dog.\n").unwrap();
    let (code, _, err) = run(
        &root,
        &["-w", "-d", "its-its", "-e", "passive-voice", "b.txt"],
        "",
    );
    assert_eq!(
        fs::read_to_string(root.join("b.txt")).unwrap(),
        "Its a dog.\n"
    );
    assert_eq!(code, 0, "{err}");
    let (code, out, err) = run(
        &root,
        &["-w", "-e", "subject-verb-basic"],
        "It was a apple. He don't care.\n",
    );
    assert_eq!(out, "It was an apple. He don't care.\n");
    assert_eq!(code, 1);
    assert!(
        err.starts_with("-:1:21: error: ") && err.ends_with("[subject-verb-basic]\n"),
        "{err}"
    );
}
