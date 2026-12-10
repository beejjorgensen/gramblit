//! Gramblit checker core.
//!
//! Everything except process I/O and argument parsing lives here.
//! This crate never touches the filesystem, environment, stdout, or child processes.
//! See `docs/architecture.md`.

mod checker;
mod config;
mod diagnostic;
mod directives;
mod error;
mod fix;
mod lexicon;
mod lines;
mod markup;
mod rules;
mod spell;
mod text;

pub use checker::{Checker, Report};
pub use config::{
    Layer, Override, Pos, Profile, ProjectFiles, ResolvedConfig, Select, Settings, parse_config,
};
pub use diagnostic::{Category, Diagnostic, LocatedDiagnostic, Severity, Span, Suggestion};
pub use directives::Warning;
pub use error::DataError;
pub use fix::apply_fixes;
pub use lexicon::{Lexicon, LexiconBuilder};
pub use lines::LineIndex;
pub use markup::{InputFormat, LatexCommands};
pub use rules::{Example, RuleSet, RuleSetBuilder, TestFailure};
pub use spell::{Misspelling, SpellChecker};
