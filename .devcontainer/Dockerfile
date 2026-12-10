FROM mcr.microsoft.com/devcontainers/rust:1-1-bookworm

# cargo-deny enforces the license and dependency policy (tools/check.sh).
RUN cargo install --locked cargo-deny

# A system spell checker for the spelling rule (docs/spelling.md).
RUN apt-get update \
 && apt-get install -y --no-install-recommends hunspell hunspell-en-us \
 && rm -rf /var/lib/apt/lists/*
