//! Orchestration: build the checker, read inputs, check, print.

use std::env;
use std::io::{self, BufWriter, IsTerminal, Write};
use std::path::PathBuf;

use gramblit_core::{Checker, LineIndex, ResolvedConfig, Settings, SpellChecker};

use crate::cli::Args;
use crate::config_discovery as disc;
use crate::fixing;
use crate::input;
use crate::introspect;
use crate::output::{FileOutcome, FileReport, Format, Options, formatter};
use crate::print_config;
use crate::setup::Setup;
use crate::spell_cache::SpellCache;
use crate::spell_process::LazySpeller;
use crate::stats::Stats;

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
    let (format, opts) = output_options(args, &built.config);
    let mut out = BufWriter::new(io::stdout().lock());
    let result = if args.print_config {
        print_config::print(built, &mut out).map(|()| EXIT_OK)
    } else if args.list_rules {
        introspect::list_rules(&built.checker, format, &mut out).map(|()| EXIT_OK)
    } else if let Some(id) = &args.explain {
        introspect::explain(&built.checker, id, &mut out).map(|found| {
            if found {
                EXIT_OK
            } else {
                eprintln!("gramblit: unknown rule \"{id}\"");
                EXIT_ERROR
            }
        })
    } else if args.test_rules {
        test_rules(&built.checker, &mut out)
    } else {
        check_inputs(args, &mut setup, &inputs, (format, opts), &mut out)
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

/// Format, color, context, and suggestion limit. A pipe gets `gnu` unless the command line
/// or `GRAMBLIT_FORMAT` says otherwise; a config file's `format` applies only on a TTY.
fn output_options(args: &Args, cfg: &ResolvedConfig) -> (Format, Options) {
    let tty = io::stdout().is_terminal();
    let named = |f: &str| match f {
        "human" => Format::Human,
        "json" => Format::Json,
        "jsonl" => Format::Jsonl,
        _ => Format::Gnu,
    };
    let format = match cfg.last(|s| s.format.clone()) {
        Some((f, "environment" | "command line")) => named(&f),
        Some((f, _)) if tty => named(&f),
        _ if tty => Format::Human,
        _ => Format::Gnu,
    };
    let no_color = env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
    let color = match cfg.last(|s| s.color.clone()).map(|(c, _)| c).as_deref() {
        Some("always") => true,
        Some("never") => false,
        _ => tty && !no_color,
    };
    let max_suggestions = cfg.last(|s| s.max_suggestions).map_or(3, |(n, _)| n);
    let opts = Options {
        color,
        context: args.context,
        max_suggestions,
    };
    (format, opts)
}

/// The spell checker, from the first input's config. It starts on first use, so nothing runs
/// unless the `spelling` rule is on somewhere.
fn spell_backend(
    setup: &mut Setup,
    args: &Args,
    inputs: &[String],
) -> Option<SpellCache<LazySpeller>> {
    let project = setup.project_for(&disc::start_dir(input_name(args, &inputs[0])));
    let cfg = &setup.get(project).ok()?.config;
    let backend = cfg
        .last(|s| s.spell_backend.clone())
        .map_or("auto".to_owned(), |(b, _)| b);
    let lang = cfg
        .last(|s| s.spell_lang.clone())
        .map_or("en_US".to_owned(), |(l, _)| l);
    (backend != "none").then(|| SpellCache::new(LazySpeller::new(&backend, &lang)))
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
    let fixing = args.diff || args.write;
    let mut fmt = (!args.quiet && !fixing).then(|| formatter(format, opts));
    let mut stats = Stats::default();
    let mut speller = spell_backend(setup, args, inputs);
    let mut code = EXIT_OK;
    let mut failed_projects = Vec::new();
    for path in inputs {
        let name = input_name(args, path);
        let project = setup.project_for(&disc::start_dir(name));
        let built = match setup.get(project.clone()) {
            Ok(b) => b,
            Err(errors) => {
                if !failed_projects.contains(&project) {
                    report_errors(errors);
                    failed_projects.push(project);
                }
                code = EXIT_ERROR;
                continue;
            }
        };
        let format_name = input::format_name(args.input_format, name, &built.config);
        let filter = input::filter(&format_name);
        let src = match input::read_input(path) {
            Ok(src) => src,
            Err(error) => {
                eprintln!("gramblit: {name}: {error}");
                code = code.max(EXIT_ERROR);
                if let Some(fmt) = &mut fmt {
                    fmt.file(
                        out,
                        &FileOutcome::Failed {
                            path: name,
                            error: &error,
                        },
                    )?;
                    out.flush()?;
                }
                continue;
            }
        };
        let spell = speller.as_mut().map(|s| s as &mut dyn SpellChecker);
        let report = built.checker.check_full(&src, filter, spell);
        if let Some(e) = &report.spell_error {
            eprintln!("gramblit: spelling disabled: {e}");
            speller = None;
        }
        let diags = report.diagnostics;
        let lines = LineIndex::new(&src);
        for w in &report.warnings {
            let (line, col) = lines.position(&src, w.span.start);
            eprintln!("gramblit: {name}:{line}:{col}: warning: {}", w.message);
        }
        let located: Vec<_> = diags.iter().map(|d| d.locate(name, &src, &lines)).collect();
        stats.add(name, &located);
        if fixing {
            let input = fixing::Input {
                path,
                name,
                src: &src,
                diags: &diags,
            };
            let c = if args.diff {
                fixing::diff(&input, out)?
            } else {
                let spell = speller.as_mut().map(|s| s as &mut dyn SpellChecker);
                fixing::write(&input, &built.checker, filter, spell, out)?
            };
            code = code.max(c);
            out.flush()?;
            continue;
        }
        if !diags.is_empty() {
            code = code.max(EXIT_FOUND);
        }
        if let Some(fmt) = &mut fmt {
            let report = FileReport {
                path: name,
                src: &src,
                lines: &lines,
                diags: &located,
            };
            fmt.file(out, &FileOutcome::Checked(report))?;
            out.flush()?;
        }
    }
    if let Some(fmt) = &mut fmt {
        fmt.finish(out)?;
    }
    if args.stats {
        out.flush()?;
        stats.print(&mut io::stderr().lock())?;
    }
    Ok(code)
}
