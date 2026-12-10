//! The resolved configuration a `Checker` is built from (see `docs/config.md`).
//! For now it only holds extra abbreviations; profiles, enable/disable lists, and overrides
//! come with config resolution.

/// Settings already merged from every level. Building one does no file I/O.
#[derive(Debug, Clone, Default)]
pub struct ResolvedConfig {
    /// Extra abbreviation files' contents, in `abbreviations.txt` format.
    pub abbreviations: Vec<String>,
}
