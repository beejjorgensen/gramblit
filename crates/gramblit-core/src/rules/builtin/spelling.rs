//! `spelling`: unknown words, from the caller's [`SpellChecker`](crate::spell::SpellChecker).
//! The checker supplies the hits (see `rules/run.rs`), so `run` here finds nothing.

use super::Builtin;

pub(super) const BUILTIN: Builtin = Builtin {
    name: "spelling",
    names: &[],
    check_params: |_| Ok(()),
    run: |_, _, _| Vec::new(),
};
