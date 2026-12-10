//! Gramblit command-line entry point: parse args, run, map the result to an exit code.

mod cli;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "run.rs prints diagnostics from stage 4")
)]
mod output;
mod run;

use std::process::ExitCode;

use clap::Parser;

fn main() -> ExitCode {
    let args = cli::Args::parse();
    ExitCode::from(run::run(&args))
}
