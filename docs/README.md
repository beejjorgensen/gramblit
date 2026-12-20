# Gramblit Specification

Gramblit is a standalone English grammar, style, and spelling checker for the command line, written in Rust.

This directory is the authoritative specification.
If the code and these docs disagree, it's a bug in one or the other.
Decide which one and fix it.

## Contents

| Document | Covers |
|---|---|
| [cli.md](cli.md) | Invocation, switches, stdin/stdout, exit codes |
| [output.md](output.md) | Diagnostic data model, output formats, fix/diff output |
| [config.md](config.md) | Config file locations, precedence, schema, profiles, inline suppression |
| [rules.md](rules.md) | Rule file format (TOML), matchers, examples |
| [rule-patterns.md](rule-patterns.md) | Token-pattern language, message and suggestion templates |
| [text-model.md](text-model.md) | Sentences, tokens, POS tags, lexicon, disambiguation |
| [spelling.md](spelling.md) | Spell checking through hunspell/aspell |
| [architecture.md](architecture.md) | Pipeline, crate and module layout, code organization, editor-integration constraints |
| [rule-catalog.md](rule-catalog.md) | The starter set of built-in rules |

Project tracking (not spec):

| Document | Covers |
|---|---|
| [status.md](status.md) | What's implemented, open to-dos |
| [decisions/](decisions/README.md) | Log of spec changes made during implementation, and why, split by area |

## Where to look

Open only the docs for the area you're working on.
Module paths are from [architecture.md](architecture.md#crate-layout).

| Working on | Read |
|---|---|
| `markup/`, `directives.rs`, `data/latex.toml` | [architecture.md](architecture.md#markup-filters), [config.md](config.md#inline-directives) |
| `text/`, `lexicon/`, `data/en/{lexicon.txt,inflections.txt,abbreviations.txt,guess.toml}`, `tools/lexicon/` | [text-model.md](text-model.md) |
| `rules/` | [rules.md](rules.md), [rule-patterns.md](rule-patterns.md) |
| `data/en/rules/` | [rules.md](rules.md), [rule-patterns.md](rule-patterns.md), [rule-catalog.md](rule-catalog.md) |
| `spell.rs`, `spell_process.rs`, `spell_cache.rs` | [spelling.md](spelling.md) |
| `config.rs`, `config_discovery.rs` | [config.md](config.md) |
| `cli.rs`, `run.rs`, `main.rs`, `input.rs`, `fixing.rs`, `introspect.rs`, `stats.rs`, `print_config.rs`, `setup.rs` | [cli.md](cli.md) |
| `diagnostic.rs`, `fix.rs`, `lines.rs`, `output/` | [output.md](output.md) |
| `checker.rs`, `error.rs`, crate boundaries, new files | [architecture.md](architecture.md) |

## Goals

* **Offline.** No network access at build time or run time.
  Every data file ships with the binary or lives on the local disk.
* **Free.** No commercial or paid dependencies, services, or data.
  Every crate and data source is MIT, Apache-2.0, BSD, or public domain.
* **Self-built.** No existing grammar-checker library or engine (such as LanguageTool, Harper, or Vale).
  General-purpose crates for parsing, regex, and CLI are fine.
* **Unix-friendly.** Reads files or stdin.
  Writes diagnostics to stdout and complaints to stderr.
  Exit codes carry meaning.
  Output can be parsed by grep, vim, emacs, and `jq`.
  Fixes come out as a diff you can pipe to `patch`.
* **Data-driven.** Grammar and style rules live in TOML data files, not in code.
  Users add and override rules under `~/.config/gramblit/`.
* **Tunable.** Every rule can be turned on or off, have its severity changed, or have its parameters adjusted, globally, per project, per invocation, or per region of a document.
* **Editor-ready.** Nothing in the design may make a later editor or LSP integration hard.
  See [architecture.md](architecture.md).

## Non-goals (v1)

* Interactive or TUI correction mode.
* An LSP server.
  The design leaves room for one, but v1 doesn't ship it.
* Languages other than English.
  `en` is the only language, though the rule and config formats carry a language field so more can be added.
* Statistical or machine-learned models.
  Everything is rules plus a lexicon.
* Checking rich formats beyond plain text, Markdown, LaTeX, and HTML.

## Glossary

* **Diagnostic:** One reported problem: a span of the source, a rule id, a severity, a message, and zero or more suggestions.
* **Rule:** A named, data-defined check that produces diagnostics.
* **Category:** A group of rules, such as `grammar` or `style` (full list in [rules.md](rules.md#rule-fields)).
  Wherever a rule id is accepted, a category name is accepted too.
* **Severity:** `error`, `warning`, or `info`.
* **Profile:** A named bundle of enable/disable settings, such as `minimal`, `default`, or `strict`.
* **Prose:** The checkable text left after a markup filter removes code, markup, math, and the like.
* **Span:** A half-open byte range `[start, end)` into the original source buffer.
* **Lexicon:** The word list that maps each word to its lemma and possible part-of-speech tags.
* **Suggestion:** A replacement string for a span.
  Applying it is an edit.
* **Fixable:** A rule whose first suggestion is safe to apply without a human looking at it (`--diff` / `--write`).
