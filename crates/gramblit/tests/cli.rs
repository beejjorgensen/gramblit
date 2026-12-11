//! End-to-end CLI tests: exit codes, stdin, switches. See `docs/cli.md`.

use std::process::Command;

fn gramblit() -> Command {
    Command::new(env!("CARGO_BIN_EXE_gramblit"))
}

#[test]
fn version_prints_name_and_exits_zero() {
    let out = gramblit().arg("--version").output().unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert_eq!(stdout, format!("gramblit {}\n", env!("CARGO_PKG_VERSION")));
}

#[test]
fn unknown_switch_is_a_usage_error() {
    let out = gramblit().arg("--no-such-switch").output().unwrap();
    assert_eq!(out.status.code(), Some(2));
}

/// Runs gramblit with `args` and `stdin`; returns (exit code, stdout, stderr).
fn run(args: &[&str], stdin: &str) -> (i32, String, String) {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = gramblit()
        .args(args)
        .env_remove("NO_COLOR")
        .env("XDG_CONFIG_HOME", env!("CARGO_TARGET_TMPDIR"))
        .env_remove("GRAMBLIT_CONFIG")
        .env_remove("GRAMBLIT_PROFILE")
        .env_remove("GRAMBLIT_FORMAT")
        .env("GRAMBLIT_SPELL_BACKEND", "none")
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

/// A file in this test binary's temp directory.
fn temp_file(name: &str, contents: &[u8]) -> String {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, contents).unwrap();
    path.to_str().unwrap().to_owned()
}

#[test]
fn a_leading_bom_takes_no_column() {
    let (code, out, _) = run(
        &["-o", "gnu"],
        "\u{feff}It was a apple.\r\nCafé is a apple.\r\n",
    );
    assert_eq!(code, 1);
    assert!(out.contains("-:1:8:"), "{out}");
    assert!(out.contains("-:2:9:"), "{out}");
}

#[test]
fn stdin_with_problems_prints_gnu_and_exits_one() {
    let (code, out, err) = run(&[], "It was a apple.\n");
    assert_eq!(code, 1);
    assert_eq!(out, "-:1:8: error: Use \"an\" before \"apple\". [a-an]\n");
    assert_eq!(err, "");
}

#[test]
fn clean_input_exits_zero_with_no_output() {
    assert_eq!(
        run(&["-"], "It was an apple.\n"),
        (0, String::new(), String::new())
    );
}

#[test]
fn files_are_checked_in_order_and_io_errors_win() {
    let bad = temp_file("order-bad.txt", b"I could of gone.\n");
    let latin1 = temp_file("order-latin1.txt", b"caf\xe9\n");
    let (code, out, err) = run(&["/no/such/file", &bad, &latin1], "");
    assert_eq!(code, 2);
    assert_eq!(
        out,
        format!("{bad}:1:3: error: \"could of\" should be \"could have\". [could-of]\n")
    );
    assert!(err.starts_with("gramblit: /no/such/file: "), "{err}");
    assert!(
        err.contains(&format!("gramblit: {latin1}: not valid UTF-8 (at byte 3)")),
        "{err}"
    );
}

#[test]
fn json_lists_every_file() {
    let clean = temp_file("json-clean.txt", b"Fine.\n");
    let (code, out, _) = run(&["-o", "json", &clean, "-"], "The the end.\n");
    assert_eq!(code, 1);
    let doc: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(doc["files"][0]["diagnostics"], serde_json::json!([]));
    assert_eq!(doc["files"][1]["path"], "-");
    assert_eq!(doc["files"][1]["diagnostics"][0]["rule"], "repeated-word");
    assert_eq!(
        doc["files"][1]["diagnostics"][0]["suggestions"][0]["start"],
        3
    );
}

#[test]
fn human_format_when_asked_has_no_color_on_a_pipe() {
    let (_, out, _) = run(&["-o", "human"], "It was a apple.\n");
    assert_eq!(
        out,
        "-:1:8: error: Use \"an\" before \"apple\". [a-an]\n   1 | It was a apple.\n     |        ^ → an\n"
    );
}

#[test]
fn test_rules_passes_for_bundled_rules() {
    assert_eq!(
        run(&["--test-rules"], ""),
        (0, String::new(), String::new())
    );
}

#[test]
fn list_rules_table_and_records_follow_the_config() {
    let (code, out, _) = run(&["--list-rules", "-d", "a-an"], "");
    assert_eq!(code, 0);
    assert!(out.starts_with("ID "), "{out}");
    let a_an = out.lines().find(|l| l.starts_with("a-an ")).unwrap();
    assert_eq!(
        a_an.split_whitespace().collect::<Vec<_>>(),
        ["a-an", "grammar", "error", "no", "yes"]
    );
    let (_, out, _) = run(&["--list-rules", "-o", "json"], "");
    let rules: serde_json::Value = serde_json::from_str(&out).unwrap();
    let pv = rules
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == "passive-voice")
        .unwrap();
    assert_eq!(
        (pv["category"].as_str(), pv["enabled"].as_bool()),
        (Some("style"), Some(false))
    );
}

#[test]
fn explain_shows_current_params_and_examples() {
    let (code, out, _) = run(
        &[
            "--explain",
            "long-sentence",
            "--set",
            "long-sentence.max_words=20",
        ],
        "",
    );
    assert_eq!(code, 0);
    assert!(
        out.starts_with("long-sentence (style, info, off)\n"),
        "{out}"
    );
    assert!(
        out.contains("\n  max_words = 20\n")
            && out.contains("\n  good: \"This sentence is short.\"\n"),
        "{out}"
    );
    let (code, _, err) = run(&["--explain", "nope"], "");
    assert_eq!(
        (code, err.as_str()),
        (2, "gramblit: unknown rule \"nope\"\n")
    );
}

#[test]
fn quiet_and_stats() {
    let (code, out, err) = run(&["-q", "--stats"], "It was a apple. Its a dog dog.\n");
    assert_eq!((code, out.as_str()), (1, ""));
    assert!(
        err.starts_with("gramblit: 3 diagnostics in 1 file: 3 error, 0 warning, 0 info\n"),
        "{err}"
    );
    assert!(err.contains("gramblit:   a-an: 1\n"), "{err}");
}

#[test]
fn human_context_color_and_suggestion_limit() {
    let src = "One.\nIt was a apple.\nThree.\n";
    let (_, out, _) = run(&["-o", "human", "-C", "1", "--color", "always"], src);
    assert!(
        out.contains("\x1b[31merror\x1b[0m")
            && out.contains("   1 | One.\n")
            && out.contains("   3 | Three.\n"),
        "{out}"
    );
    let (_, out, _) = run(&["-o", "human", "--color", "always"], src);
    assert!(out.contains('\x1b') && !out.contains("One."), "{out}");
    let (_, out, _) = run(&["-o", "json", "--max-suggestions", "1"], src);
    assert!(out.contains("\"an\""), "{out}");
}

#[test]
fn stdin_filename_names_the_input_and_picks_its_format() {
    let (code, out, err) = run(&["--stdin-filename", "notes.txt"], "It was a apple.\n");
    assert_eq!((code, err.as_str()), (1, ""));
    assert!(out.starts_with("notes.txt:1:8: "), "{out}");
    let md = "Run `a apple` now.\n";
    let (code, _, _) = run(&["--stdin-filename", "notes.md"], md);
    assert_eq!(code, 0, "inline code isn't prose in markdown");
    let (code, _, _) = run(&["-f", "text", "--stdin-filename", "notes.md"], md);
    assert_eq!(code, 1);
}

#[test]
fn markup_formats_check_only_prose_and_honor_comment_directives() {
    let md = "# Notes\n\n<!-- gramblit-disable a-an -->\n\nIt was a apple.\n\n```\nit was a apple\n```\n";
    assert_eq!(run(&["-f", "markdown"], md).0, 0);
    let tex = "\\begin{document}\nIt was \\emph{a apple}. % gramblit-disable-line\nIt was a apple.\n\\end{document}\n";
    let (code, out, _) = run(&["-f", "latex"], tex);
    assert_eq!(code, 1);
    assert!(
        out.starts_with("-:3:8: error: Use \"an\" before \"apple\". [a-an]"),
        "{out}"
    );
    let html = "<p>It was a <b>apple</b> &amp; more.</p><pre>a apple</pre>\n";
    let (code, out, _) = run(&["-f", "html"], html);
    assert_eq!(code, 1);
    assert_eq!(out.lines().count(), 1, "{out}");
}

#[test]
fn directives_in_plain_text_and_unknown_id_warnings() {
    let src = "It was a apple.\ngramblit: disable a-an, nope\nIt was a apple.\n";
    let (code, out, err) = run(&[], src);
    assert_eq!(code, 1);
    assert_eq!(out, "-:1:8: error: Use \"an\" before \"apple\". [a-an]\n");
    assert_eq!(
        err,
        "gramblit: -:2:1: warning: unknown rule or category \"nope\" in directive\n"
    );
}
