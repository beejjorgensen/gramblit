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
