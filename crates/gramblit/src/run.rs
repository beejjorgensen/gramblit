//! Orchestration: build the checker, read inputs, check, print.

use std::env;
use std::fs;
use std::io::{self, BufWriter, IsTerminal, Read, Write};

use std::path::PathBuf;

use gramblit_core::{Checker, InputFormat, LineIndex, ResolvedConfig, Settings};

use crate::cli::Args;
use crate::config_discovery as disc;
use crate::output::{FileOutcome, FileReport, Format, Options, formatter};
use crate::print_config;
use crate::setup::Setup;

/// Exit status values from `docs/cli.md` § Exit status. Higher values take priority.
pub(crate) const EXIT_OK: u8 = 0;
pub(crate) const EXIT_FOUND: u8 = 1;
pub(crate) const EXIT_ERROR: u8 = 2;

/// Runs one invocation and returns its exit status.
pub(crate) fn run(args: &Args, cli: Settings) -> u8 {
    let mut setup = match Setup::new(args, cli) {
        Ok(s) => s,
        Err(errors) => return report_errors(&errors),
    };
    let inputs: Vec<String> = if args.files.is_empty() {
        vec!["-".to_owned()]
    } else {
        args.files.clone()
    };
    if args.check_config {
        return check_config(args, &mut setup, &inputs);
    }
    let first = setup.project_for(&disc::start_dir(input_name(args, &inputs[0])));
    let built = match setup.get(first) {
        Ok(b) => b,
        Err(errors) => return report_errors(errors),
    };
    let mut out = BufWriter::new(io::stdout().lock());
    let result = if args.print_config {
        print_config::print(built, &mut out).map(|()| EXIT_OK)
    } else if args.test_rules {
        test_rules(&built.checker, &mut out)
    } else {
        let opts = output_options(args, &built.config);
        check_inputs(args, &mut setup, &inputs, opts, &mut out)
    };
    match result.and_then(|code| out.flush().map(|()| code)) {
        Ok(code) => code,
        // The reader went away (`gramblit … | head`): stop quietly.
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => EXIT_FOUND,
        Err(e) => {
            eprintln!("gramblit: error writing output: {e}");
            EXIT_ERROR
        }
    }
}

fn report_errors(errors: &[String]) -> u8 {
    for e in errors {
        eprintln!("{e}");
    }
    EXIT_ERROR
}

/// `--check-config`: build the checker for every input's project and report every error.
fn check_config(args: &Args, setup: &mut Setup, inputs: &[String]) -> u8 {
    let mut projects: Vec<Option<PathBuf>> = Vec::new();
    for path in inputs {
        let p = setup.project_for(&disc::start_dir(input_name(args, path)));
        if !projects.contains(&p) {
            projects.push(p);
        }
    }
    let mut code = EXIT_OK;
    for p in projects {
        if let Err(errors) = setup.get(p) {
            code = report_errors(errors);
        }
    }
    code
}

/// The name an input is reported under: `--stdin-filename` stands in for `-`.
fn input_name<'a>(args: &'a Args, path: &'a str) -> &'a str {
    match (&args.stdin_filename, path) {
        (Some(name), "-") => name,
        _ => path,
    }
}

/// Format, color, and suggestion limit. A pipe gets `gnu` unless `-o` or `GRAMBLIT_FORMAT` says otherwise.
fn output_options(args: &Args, cfg: &ResolvedConfig) -> (Format, Options) {
    let tty = io::stdout().is_terminal();
    let named = |f: &str| match f {
        "human" => Format::Human,
        "json" => Format::Json,
        "jsonl" => Format::Jsonl,
        _ => Format::Gnu,
    };
    let format = match (args.format, cfg.last(|s| s.format.clone())) {
        (Some(f), _) => f.into(),
        (None, Some((f, "environment"))) => named(&f),
        (None, Some((f, _))) if tty => named(&f),
        (None, _) if tty => Format::Human,
        (None, _) => Format::Gnu,
    };
    let no_color = env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
    let color = match cfg.last(|s| s.color.clone()).map(|(c, _)| c).as_deref() {
        Some("always") => true,
        Some("never") => false,
        _ => tty && !no_color,
    };
    let max_suggestions = cfg.last(|s| s.max_suggestions).map_or(3, |(n, _)| n);
    (
        format,
        Options {
            color,
            context: 0,
            max_suggestions,
        },
    )
}

fn test_rules(checker: &Checker, out: &mut dyn Write) -> io::Result<u8> {
    let failures = checker.test_rules();
    for f in &failures {
        writeln!(out, "{f}")?;
    }
    Ok(if failures.is_empty() {
        EXIT_OK
    } else {
        EXIT_FOUND
    })
}

fn check_inputs(
    args: &Args,
    setup: &mut Setup,
    inputs: &[String],
    (format, opts): (Format, Options),
    out: &mut dyn Write,
) -> io::Result<u8> {
    let mut fmt = formatter(format, opts);
    let mut code = EXIT_OK;
    let mut failed_projects = Vec::new();
    for path in inputs {
        let name = input_name(args, path);
        let project = setup.project_for(&disc::start_dir(name));
        let checker = match setup.get(project.clone()) {
            Ok(b) => &b.checker,
            Err(errors) => {
                if !failed_projects.contains(&project) {
                    report_errors(errors);
                    failed_projects.push(project);
                }
                code = EXIT_ERROR;
                continue;
            }
        };
        match read_input(path) {
            Err(error) => {
                eprintln!("gramblit: {name}: {error}");
                code = code.max(EXIT_ERROR);
                fmt.file(
                    out,
                    &FileOutcome::Failed {
                        path: name,
                        error: &error,
                    },
                )?;
            }
            Ok(src) => {
                let diags = checker.check(&src, InputFormat::Text);
                if !diags.is_empty() {
                    code = code.max(EXIT_FOUND);
                }
                let lines = LineIndex::new(&src);
                let located: Vec<_> = diags.iter().map(|d| d.locate(name, &src, &lines)).collect();
                let report = FileReport {
                    path: name,
                    src: &src,
                    lines: &lines,
                    diags: &located,
                };
                fmt.file(out, &FileOutcome::Checked(report))?;
            }
        }
        out.flush()?;
    }
    fmt.finish(out)?;
    Ok(code)
}

/// The text of a file, or of stdin for `-`. Errors are messages for people.
fn read_input(path: &str) -> Result<String, String> {
    let mut bytes = Vec::new();
    let read = if path == "-" {
        io::stdin().lock().read_to_end(&mut bytes).map(|_| ())
    } else {
        fs::read(path).map(|b| bytes = b)
    };
    read.map_err(|e| e.to_string())?;
    String::from_utf8(bytes)
        .map_err(|e| format!("not valid UTF-8 (at byte {})", e.utf8_error().valid_up_to()))
}
