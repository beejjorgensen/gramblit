//! Gramblit command-line entry point: parse args, run, map the result to an exit code.

mod cli;
mod output;
mod run;

use std::process::ExitCode;

use clap::Parser;

fn main() -> ExitCode {
    let args = cli::Args::parse();
    ExitCode::from(run::run(&args))
}
