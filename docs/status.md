# Status

Project tracking, not spec.
The spec describes the target behavior.
This file records how much of it exists.
Update it in the same commit as the work.

## Milestones

Stages are ordered by dependency.
Each one ends with a binary that builds and passes the AGENTS.md checks.

- [x] 0. Workspace skeleton: crates, module stubs, `deny.toml`, `tools/check.sh`, `cargo-deny` in the Dockerfile
- [x] 1. Diagnostic model, line/column, sort/dedup, formatters, `apply_fixes`, diff formatter ([output.md](output.md))
- [x] 2. Text pipeline for plain text: offset map, paragraphs, sentences, tokens ([text-model.md](text-model.md#sentences-and-tokens))
- [x] 3. Hand-curated seed lexicon and tag guessing ([text-model.md](text-model.md#lexicon))
- [x] 4. Rule engine: loading, patterns, phrases, regex, variants, templates, `Checker`, `--test-rules`, first rules, basic CLI ([rules.md](rules.md))
- [x] 5. Disambiguation rules ([text-model.md](text-model.md#disambiguation-rules))
- [x] 6. Starter rule set, builtins, catalog test ([rule-catalog.md](rule-catalog.md))
- [x] 7. Config resolution, profiles, discovery, `--check-config`, `--print-config` ([config.md](config.md))
- [x] 8. The rest of the CLI switches and exit codes ([cli.md](cli.md)), except the spelling switches (stage 11) and `--diff`/`--write` (stage 12)
- [ ] 9. Inline directives ([config.md](config.md#inline-directives))
- [ ] 10. Markup filters: markdown, html, latex ([architecture.md](architecture.md#markup-filters))
- [ ] 11. Spelling backend ([spelling.md](spelling.md))
- [ ] 12. `--diff` / `--write` ([cli.md](cli.md#fixing))
- [ ] 13. Lexicon generator from Moby POS and WordNet (`tools/`)
- [ ] 14. Golden tests for every format, and the performance targets ([architecture.md](architecture.md#performance-targets))

## Open to-dos

- Until stage 10, `markdown`, `latex`, and `html` inputs are checked as plain text, with one warning per format on stderr.
- Add `hunspell hunspell-en-us` (Debian packages) to `.devcontainer/Dockerfile` before the spelling work starts.
- Settle these spec gaps when their stage arrives, and log each in `decisions.md`:
  - `spelling` needs `bad`/`good` examples, but `--test-rules` has no backend. Use a fake checker or exempt it.
