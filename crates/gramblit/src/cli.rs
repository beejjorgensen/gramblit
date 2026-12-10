//! Command-line definitions (clap only). See `docs/cli.md`.

use clap::Parser;

/// Offline English grammar, style, and spelling checker.
#[derive(Debug, Parser)]
#[command(name = "gramblit", version)]
pub(crate) struct Args {
    /// Run every loaded rule's examples and report failures.
    #[arg(long)]
    pub(crate) test_rules: bool,
}
