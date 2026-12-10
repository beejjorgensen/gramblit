//! Gramblit checker core.
//!
//! Everything except process I/O and argument parsing lives here.
//! This crate never touches the filesystem, environment, stdout, or child processes.
//! See `docs/architecture.md`.

mod diagnostic;
mod fix;
mod lines;

pub use diagnostic::{Category, Diagnostic, LocatedDiagnostic, Severity, Span, Suggestion};
pub use fix::apply_fixes;
pub use lines::LineIndex;
