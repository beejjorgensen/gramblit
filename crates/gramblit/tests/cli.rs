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
