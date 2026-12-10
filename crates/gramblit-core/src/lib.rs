//! Gramblit checker core.
//!
//! Everything except process I/O and argument parsing lives here.
//! This crate never touches the filesystem, environment, stdout, or child processes.
//! See `docs/architecture.md`.
