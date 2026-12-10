//! Orchestration: build the checker, read inputs, check, print.

use std::env;
use std::fs;
use std::io::{self, BufWriter, IsTerminal, Read, Write};

use gramblit_core::{
    Checker, InputFormat, LexiconBuilder, LineIndex, ResolvedConfig, RuleSetBuilder,
};

use crate::cli::Args;
use crate::output::{FileOutcome, FileReport, Format, Options, formatter};

/// Exit status values from `docs/cli.md` § Exit status. Higher values take priority.
pub(crate) const EXIT_OK: u8 = 0;
pub(crate) const EXIT_FOUND: u8 = 1;
pub(crate) const EXIT_ERROR: u8 = 2;

/// Runs one invocation and returns its exit status.
pub(crate) fn run(args: &Args) -> u8 {
    let checker = Checker::new(
        &ResolvedConfig::default(),
        RuleSetBuilder::bundled().build(),
        LexiconBuilder::bundled().build(),
    );
    let mut out = BufWriter::new(io::stdout().lock());
    let result = if args.test_rules {
        test_rules(&checker, &mut out)
    } else {
        check_inputs(args, &checker, &mut out)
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

fn check_inputs(args: &Args, checker: &Checker, out: &mut dyn Write) -> io::Result<u8> {
    let stdin = ["-".to_owned()];
    let inputs = if args.files.is_empty() {
        &stdin[..]
    } else {
        &args.files[..]
    };
    let tty = io::stdout().is_terminal();
    let format = args
        .format
        .map_or(if tty { Format::Human } else { Format::Gnu }, Into::into);
    let opts = Options {
        color: tty && env::var_os("NO_COLOR").is_none_or(|v| v.is_empty()),
        context: 0,
        max_suggestions: 3,
    };
    let mut fmt = formatter(format, opts);
    let mut code = EXIT_OK;
    for path in inputs {
        match read_input(path) {
            Err(error) => {
                eprintln!("gramblit: {path}: {error}");
                code = code.max(EXIT_ERROR);
                fmt.file(
                    out,
                    &FileOutcome::Failed {
                        path,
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
                let located: Vec<_> = diags.iter().map(|d| d.locate(path, &src, &lines)).collect();
                let report = FileReport {
                    path,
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
