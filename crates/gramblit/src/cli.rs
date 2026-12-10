//! Command-line definitions (clap only). See `docs/cli.md`.

use clap::{Parser, ValueEnum};

use crate::output::Format;

/// Offline English grammar, style, and spelling checker.
#[derive(Debug, Parser)]
#[command(name = "gramblit", version)]
pub(crate) struct Args {
    /// Files to check. With none, or `-`, reads stdin.
    pub(crate) files: Vec<String>,

    /// Output format [default: human on a terminal, gnu otherwise]
    #[arg(short = 'o', long = "format", value_enum)]
    pub(crate) format: Option<FormatArg>,

    /// Run every loaded rule's examples and report failures.
    #[arg(long)]
    pub(crate) test_rules: bool,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum FormatArg {
    Human,
    Gnu,
    Json,
    Jsonl,
}

impl From<FormatArg> for Format {
    fn from(f: FormatArg) -> Self {
        match f {
            FormatArg::Human => Format::Human,
            FormatArg::Gnu => Format::Gnu,
            FormatArg::Json => Format::Json,
            FormatArg::Jsonl => Format::Jsonl,
        }
    }
}
