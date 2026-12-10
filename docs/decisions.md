# Decisions

Project tracking, not spec.
An append-only log of spec changes made once implementation started: what changed and why.
Add new entries at the bottom.
Don't edit old ones; if one is reversed, add a new entry.

Entry format:

```
## YYYY-MM-DD: short title

Decision: what the spec now says.
Why: the reason (what didn't work, what was learned).
Docs: the files and sections changed.
```

## 2026-12-10: Split the text model out of rules.md

Decision: sentences, tokens, POS tags, the lexicon, and disambiguation rules move to `text-model.md`.
`rules.md` keeps the rule file format.
Why: they serve different modules (`text/` and `lexicon/` versus `rules/`), so each reader loads only what it needs.
Docs: rules.md, text-model.md, README.md, config.md.

## 2026-12-10: Diagnostic holds offsets; LocatedDiagnostic is the JSON schema

Decision: the core `Diagnostic` stores byte spans only.
`Diagnostic::locate` produces a `LocatedDiagnostic` with the file, line and column, and matched text, and that type is the serialized schema.
Why: the spec said both that line and column are never stored as the main form and that `Diagnostic` is the JSON schema, which includes them.
Splitting the type satisfies both, and an LSP server can compute UTF-16 positions from the same offsets.
Docs: architecture.md (crate layout, public core API).

## 2026-12-10: Fix the human output example and define deletion display

Decision: the `human` and `gnu` examples now show columns 8 and 30, which is where the underlines point.
A deletion suggestion is shown as `""` in `human` output.
Why: the old columns (14 and 38) didn't match the text, and the display of an empty replacement wasn't defined.
Docs: output.md (human, gnu).

## 2026-12-10: One prose string per document, with token spans in prose offsets

Decision: a markup filter produces one prose string with an offset map and a list of block-start offsets, not a list of prose segments.
Tokens and sentences carry prose offsets, and the offset map turns them into source spans when a diagnostic is made.
Why: regex rules run over paragraph text and token rules over tokens, so both need one coordinate system.
Mapping once, at the end, matches the pipeline diagram and keeps decoded entities covering their whole source text.
Docs: architecture.md (crate layout, pipeline, markup filters), text-model.md (sentences and tokens).
