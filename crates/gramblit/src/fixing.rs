//! `--diff` and `--write`: apply the first suggestion of every fixable diagnostic.
//! See `docs/cli.md` § Fixing and `docs/output.md` § Diff output.

use std::fs;
use std::io::{self, Write};

use gramblit_core::{Checker, Diagnostic, InputFormat, LineIndex, SpellChecker, apply_fixes};

use crate::output::{FileOutcome, FileReport, Format, Options, diff, formatter};
use crate::run::{EXIT_ERROR, EXIT_FOUND, EXIT_OK};

/// One checked input, ready to fix.
pub(crate) struct Input<'a> {
    /// The path as given (`-` for stdin).
    pub(crate) path: &'a str,
    /// The name it's reported under.
    pub(crate) name: &'a str,
    pub(crate) src: &'a str,
    pub(crate) diags: &'a [Diagnostic],
}

/// Prints the unified diff for one input. Returns 1 if there was anything to fix.
pub(crate) fn diff(input: &Input, out: &mut dyn Write) -> io::Result<u8> {
    let fixed = apply_fixes(input.src, input.diags);
    let (old, new) = if input.path == "-" {
        (input.name.to_owned(), input.name.to_owned())
    } else {
        (format!("a/{}", input.name), format!("b/{}", input.name))
    };
    let d = diff::unified_diff(&old, &new, input.src, &fixed);
    out.write_all(d.as_bytes())?;
    Ok(if d.is_empty() { EXIT_OK } else { EXIT_FOUND })
}

/// Fixes one input in place (stdin goes to `out`), then checks the result again and reports
/// what's left on stderr in `gnu` format. Returns the exit status for this input.
pub(crate) fn write(
    input: &Input,
    checker: &Checker,
    format: InputFormat,
    spell: Option<&mut dyn SpellChecker>,
    out: &mut dyn Write,
) -> io::Result<u8> {
    let fixed = apply_fixes(input.src, input.diags);
    if input.path == "-" {
        out.write_all(fixed.as_bytes())?;
    } else if fixed != input.src
        && let Err(e) = fs::write(input.path, &fixed)
    {
        eprintln!("gramblit: {}: {e}", input.name);
        return Ok(EXIT_ERROR);
    }
    let left = checker.check_full(&fixed, format, spell).diagnostics;
    if left.is_empty() {
        return Ok(EXIT_OK);
    }
    let lines = LineIndex::new(&fixed);
    let located: Vec<_> = left
        .iter()
        .map(|d| d.locate(input.name, &fixed, &lines))
        .collect();
    let opts = Options {
        color: false,
        context: 0,
        max_suggestions: 3,
    };
    let report = FileReport {
        path: input.name,
        src: &fixed,
        lines: &lines,
        diags: &located,
    };
    let mut err = io::stderr().lock();
    formatter(Format::Gnu, opts).file(&mut err, &FileOutcome::Checked(report))?;
    Ok(EXIT_FOUND)
}
