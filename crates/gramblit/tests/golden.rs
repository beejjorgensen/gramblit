//! Golden tests: every `golden/<name>.{txt,md,tex,html}` is checked with spelling off and
//! compared with `golden/<name>.jsonl`; `prose.txt` is also compared in every other output
//! format (`prose.{gnu,human,json}`). Set `GRAMBLIT_BLESS=1` to rewrite the expected files.

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

const INPUTS: &[&str] = &["txt", "md", "tex", "html"];

fn golden_dir() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden"))
}

/// Runs gramblit on `file` in the golden directory, with a clean environment.
fn run(file: &str, format: &str) -> String {
    let xdg = Path::new(env!("CARGO_TARGET_TMPDIR")).join("golden-xdg");
    fs::create_dir_all(&xdg).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_gramblit"))
        .current_dir(golden_dir())
        .args([
            "--no-project-config",
            "--spell-backend",
            "none",
            "-o",
            format,
            "--color",
            "never",
            file,
        ])
        .env("XDG_CONFIG_HOME", &xdg)
        .env_remove("GRAMBLIT_FORMAT")
        .env_remove("GRAMBLIT_PROFILE")
        .env_remove("GRAMBLIT_CONFIG")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        out.status.code().is_some_and(|c| c <= 1),
        "{file}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

fn compare(expected_name: &str, actual: &str, failures: &mut Vec<String>) {
    let path = golden_dir().join(expected_name);
    if std::env::var_os("GRAMBLIT_BLESS").is_some() {
        fs::write(&path, actual).unwrap();
        return;
    }
    match fs::read_to_string(&path) {
        Ok(expected) if expected == actual => {}
        Ok(expected) => failures.push(format!(
            "{expected_name} differs:\n--- expected\n{expected}\n--- actual\n{actual}"
        )),
        Err(_) => failures.push(format!(
            "{expected_name} is missing; run with GRAMBLIT_BLESS=1"
        )),
    }
}

#[test]
fn golden_cases_match() {
    let mut names: Vec<String> = fs::read_dir(golden_dir())
        .unwrap()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| {
            n.rsplit_once('.')
                .is_some_and(|(_, ext)| INPUTS.contains(&ext))
        })
        .collect();
    names.sort();
    for ext in INPUTS {
        let suffix = format!(".{ext}");
        assert!(
            names.iter().any(|n| n.ends_with(&suffix)),
            "no golden case for .{ext}: {names:?}"
        );
    }
    let mut failures = Vec::new();
    for name in &names {
        let stem = name.rsplit_once('.').unwrap().0;
        let first = run(name, "jsonl");
        assert_eq!(
            first,
            run(name, "jsonl"),
            "{name}: output differs between runs"
        );
        compare(&format!("{stem}.jsonl"), &first, &mut failures);
    }
    for format in ["gnu", "human", "json"] {
        compare(
            &format!("prose.{format}"),
            &run("prose.txt", format),
            &mut failures,
        );
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}
