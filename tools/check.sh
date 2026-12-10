#!/bin/sh
# Runs every check AGENTS.md requires before finishing a change.
set -eu
cd "$(dirname "$0")/.."
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo run --quiet -- --test-rules
cargo deny check
