//! Orchestration: discover config, read inputs, check, print.

use crate::cli::Args;

/// Exit status values from `docs/cli.md` § Exit status.
pub(crate) const EXIT_OK: u8 = 0;

/// Runs one invocation and returns its exit status.
pub(crate) fn run(args: &Args) -> u8 {
    if args.test_rules {
        // No rules are bundled yet, so there's nothing to test.
        return EXIT_OK;
    }
    EXIT_OK
}
