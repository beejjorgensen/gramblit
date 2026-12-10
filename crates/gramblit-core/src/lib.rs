//! Gramblit checker core.
//!
//! Everything except process I/O and argument parsing lives here.
//! This crate never touches the filesystem, environment, stdout, or child processes.
//! See `docs/architecture.md`.

mod diagnostic;
mod error;
mod fix;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by Checker::check from stage 4")
)]
mod lexicon;
mod lines;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by Checker::check from stage 4")
)]
mod markup;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by Checker::check from stage 4")
)]
mod text;

pub use diagnostic::{Category, Diagnostic, LocatedDiagnostic, Severity, Span, Suggestion};
pub use error::DataError;
pub use fix::apply_fixes;
pub use lexicon::{Lexicon, LexiconBuilder};
pub use lines::LineIndex;
