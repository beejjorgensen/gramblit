# Decisions

Project tracking, not spec.
An append-only log of spec changes made once implementation started: what changed and why.
It's split by topic, not by date, because an earlier choice that a change might undo is almost always in the same area.

| File | Spec changes about |
|---|---|
| [lexicon.md](lexicon.md) | The lexicon and its generator: Moby and WordNet handling, curated words, lookup, the generated `irregular-forms` rule |
| [engine.md](engine.md) | The text model and rule engine: sentences, tokens, tags, disambiguation, the pattern language |
| [rules.md](rules.md) | The behavior of bundled rules, and the trade-offs between errors that they settle |
| [platform.md](platform.md) | Output, config, directives, the CLI, markup filters, spelling |

## Reading

* Before changing an area, read its file in full, then check the index below for entries in other files that also touch it.
* `auto-fix` reads `rules.md`, `lexicon.md`, and `engine.md` in full, since a round touches all three.
* `add-rule` reads `rules.md`, and `engine.md` too when a pattern key or the tagger is involved.
* Entries cite each other by date and title ("refines the 2026-12-13 entry …"); find them in the index.

## Writing

* Append the entry to the end of its topic file, and add its row to the end of the index in the same change.
* An entry that spans areas goes in its main file; list the others in the index's last column.
* Don't edit old entries; if one is reversed or refined, add a new entry that names it.
* If a topic file nears 300 lines, split it by subtopic (for example `rules.md` into agreement and confusables) and update this file. Never split by date.

Entry format:

```
## YYYY-MM-DD: short title

Decision: what the spec now says.
Why: the reason (what didn't work, what was learned).
Docs: the files and sections changed.
```

## Index

| Date | Title | File | Also touches |
|---|---|---|---|
| 2026-12-10 | Split the text model out of rules.md | [engine](engine.md) | |
| 2026-12-10 | Diagnostic holds offsets; LocatedDiagnostic is the JSON schema | [platform](platform.md) | |
| 2026-12-10 | Fix the human output example and define deletion display | [platform](platform.md) | |
| 2026-12-10 | One prose string per document, with token spans in prose offsets | [engine](engine.md) | |
| 2026-12-10 | Penn punctuation tags, and lexicon details | [lexicon](lexicon.md) | engine |
| 2026-12-10 | Rule-engine details settled during implementation | [engine](engine.md) | |
| 2026-12-10 | Disambiguation details | [engine](engine.md) | |
| 2026-12-10 | Split sentences before lowercase words; drop the smart-quotes param | [engine](engine.md) | |
| 2026-12-10 | Config details settled in stage 7 | [platform](platform.md) | |
| 2026-12-10 | Directive details settled in stage 9 | [platform](platform.md) | |
| 2026-12-10 | Markup filter details settled in stage 10 | [platform](platform.md) | |
| 2026-12-10 | Spelling details settled in stage 11 | [platform](platform.md) | |
| 2026-12-10 | The bundled lexicon is searched in place | [lexicon](lexicon.md) | |
| 2026-12-11 | Block-initial alt text is a fragment | [platform](platform.md) | |
| 2026-12-11 | Capitalized words also get their lowercase readings | [lexicon](lexicon.md) | engine |
| 2026-12-12 | `pos_not` and pronoun-case transforms | [engine](engine.md) | |
| 2026-12-12 | A generated rule file, and spelling yields to other rules | [lexicon](lexicon.md) | platform, rules |
| 2026-12-12 | Tests for rules working together | [rules](rules.md) | |
| 2026-12-12 | `clause_start` and `sentence_end` pattern keys | [engine](engine.md) | |
| 2026-12-12 | Spelling suggestions start with inflection repairs | [platform](platform.md) | |
| 2026-12-13 | `verb_number` pattern key and verb-number transforms | [engine](engine.md) | |
| 2026-12-13 | `clause_start` after an introductory phrase | [engine](engine.md) | |
| 2026-12-13 | Spelling yields before duplicates are dropped | [platform](platform.md) | |
| 2026-12-13 | Dialogue doesn't split before a lowercase word | [engine](engine.md) | |
| 2026-12-13 | Relative pronouns open a clause | [engine](engine.md) | |
| 2026-12-20 | Regular plurals for WordNet exception nouns, and no plural for uncountable ones | [lexicon](lexicon.md) | |
| 2026-12-20 | Common errors win over rare correct readings in confusable rules | [rules](rules.md) | |
| 2026-12-20 | Misspellings are remembered for the run | [platform](platform.md) | |
| 2026-12-20 | "your back" is the noun unless a cue says "returned" | [rules](rules.md) | |
| 2026-12-20 | "There's a lot of" + a plural, and "left there" + a noun | [rules](rules.md) | |
| 2026-12-20 | Classical-only plurals, and narrower confusable frames | [lexicon](lexicon.md) | rules |
| 2026-12-20 | Moby's inflected forms aren't base verbs | [lexicon](lexicon.md) | |
| 2026-12-20 | `clause_start` skips verb readings after a determiner or preposition | [engine](engine.md) | |
| 2026-12-20 | The collective-noun guard applies only to subjects | [rules](rules.md) | |
| 2026-12-20 | `missing-be` and `missing-to` | [rules](rules.md) | |
| 2026-12-26 | Six new confusable rules, `ing-ed-adjective`, and where each stops | [rules](rules.md) | |
| 2026-12-26 | Narrower frames for verbs that are also nouns, and `will-in-time-clause` | [rules](rules.md) | |
| 2026-12-26 | Question phrases, "lots of", and a comparative before a time word | [rules](rules.md) | |
| 2026-12-26 | Curated comparatives that Moby lists as other words | [lexicon](lexicon.md) | |
| 2026-12-27 | Fixable means safe on common correct text | [rules](rules.md) | |
