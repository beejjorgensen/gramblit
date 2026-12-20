//! Gramblit command-line entry point: parse args, run, map the result to an exit code.

mod cli;
mod config_discovery;
mod fixing;
mod input;
mod introspect;
mod output;
mod print_config;
mod run;
mod setup;
mod spell_cache;
mod spell_process;
mod stats;

use std::process::ExitCode;

fn main() -> ExitCode {
    let (args, steps) = cli::parse();
    match cli::settings(&args, steps) {
        Ok(settings) => ExitCode::from(run::run(&args, settings)),
        Err(e) => {
            eprintln!("gramblit: {e}");
            ExitCode::from(run::EXIT_ERROR)
        }
    }
}
