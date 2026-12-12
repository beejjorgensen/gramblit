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
- [x] 8. The rest of the CLI switches and exit codes ([cli.md](cli.md))
- [x] 9. Inline directives ([config.md](config.md#inline-directives))
- [x] 10. Markup filters: markdown, html, latex ([architecture.md](architecture.md#markup-filters))
- [x] 11. Spelling backend ([spelling.md](spelling.md))
- [x] 12. `--diff` / `--write` ([cli.md](cli.md#fixing))
- [x] 13. Lexicon generator from Moby POS and WordNet (`tools/`)
- [x] 14. Golden tests for every format, and the performance targets ([architecture.md](architecture.md#performance-targets))
- [x] 15. Rule coverage: broad tag-driven rules for common errors ([rule-catalog.md](rule-catalog.md))
  - [x] a. Regression guard: all-rules example test, `errors.txt` and `clean.txt` golden cases ([architecture.md](architecture.md#testing))
  - [x] b. Pattern language: `pos_not`, `subject`/`object` transforms
  - [x] c. Lexicon: regular comparatives, indefinite pronouns, noun-reading gaps
  - [x] d. Pronoun case: `object-pronoun-subject` broadened, `subject-pronoun-object`, `who-whom`
  - [x] e. Agreement: `subject-verb-basic` broadened, `noun-verb-agreement`, `determiner-noun-agreement`, `there-is-are`, `less-fewer`
  - [x] f. Verb forms: `verb-form`, `double-comparative`, generated `irregular-forms`
  - [x] g. Confusables: broadened possessive/contraction rules, `whose-whos`, `to-too`, `supposed-to`, `double-negative`, common misspellings
- [x] 16. Rule coverage, round 2: misses found in sample paragraphs
  - [x] a. Pattern language: `clause_start`, `sentence_end`; agreement rules check every clause, not just sentence starts ([rule-patterns.md](rule-patterns.md#token-patterns))
  - [x] b. Broader existing rules: a pronoun subject starting a new clause after a comma; *it's*/*its*, possessive + adverb, *there* + noun, *too ADJ to*, gerund subjects, *peoples*
  - [x] c. New rules: `despite-of`, `compound-verb`, `if-would-have`, `resumptive-pronoun`, `unclosed-relative-clause`, `dangling-modifier`, `comma-splice`, `missing-final-period`
  - [x] d. Spelling suggestions try regular-inflection repairs first (*technologys* → *technologies*)

## Open to-dos

* *affect*/*effect*: tags can't tell the noun *affect* or the verb *effect* from the errors, so there's no rule yet.
