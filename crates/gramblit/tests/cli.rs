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
