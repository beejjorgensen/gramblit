# Decisions: platform

Append-only log of spec changes about output, config, directives, the CLI, markup filters, and spelling.
See [README.md](README.md) for how to use the log and the entry format.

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

## 2026-12-10: Config details settled in stage 7

Decision: `minimal` is the default-on rules in `grammar` and `typo` (which includes `spelling`), with `min_severity = "error"`.
`[project]` also takes `lexicon` globs, and globs support `*` and `?` in any path part.
`--test-rules` loads every rule source and validates the config, but runs examples without overrides.
Output settings come from the current directory's project config.
Why: "only error severity" was ambiguous about rules versus diagnostics; a severity floor matches the profile's `min_severity` key.
A project that adds rules usually needs words the bundled lexicon lacks.
An example such as `long-sentence`'s good sentence would fail under a lowered `max_words`.
One output stream can't switch format per file.
Docs: config.md (files and locations, overrides, profiles).

## 2026-12-10: Directive details settled in stage 9

Decision: `gramblit-enable` with no ids returns every rule to its config state rather than turning every rule on.
A plain-text directive line ends the paragraph before it.
Why: turning on every off-by-default style rule would surprise anyone who only meant to undo an earlier `gramblit-disable`.
Without the break, the lines on either side of a removed directive would join into one sentence.
Docs: config.md (inline directives).

## 2026-12-10: Markup filter details settled in stage 10

Decision: inline code, inline math, and LaTeX references leave a U+FFFC placeholder in the prose instead of nothing.
List items and table cells are fragment blocks whose first sentence has no sentence start.
The HTML filter is hand-written rather than built on `html5ever`.
`[input.latex]` takes the same seven lists as `data/latex.toml`.
Why: removing inline code entirely left double spaces and broken sentences ("Run  now."), and a word after a removed piece at a sentence start looked like a lowercase sentence start.
Lowercase list items and table cells are normal style, not errors.
`html5ever` builds a tree that doesn't keep byte offsets for text, and a tag stripper does.
Docs: architecture.md (markup filters), config.md (schema).

## 2026-12-10: Spelling details settled in stage 11

Decision: `--test-rules` runs `spelling`'s examples against the Gramblit lexicon instead of a backend.
Gramblit sends the backend one sentence per line, not one prose line, and starts it only when a sentence has a word to check.
`camelCase` means a lowercase first letter, so `GitHub` goes to the backend.
Why: every bundled rule needs examples, and they must pass on machines without hunspell.
Sentences are the unit the rest of the checker works in, so a misspelling maps straight to a token.
Words like `GitHub` and `PayPal` are names that personal dictionaries are meant to settle, as the case rule's own example shows.
Docs: spelling.md (backend selection, protocol, what gets checked).

## 2026-12-11: Block-initial alt text is a fragment

Decision: in HTML, `alt` text that starts a block is a fragment block, like a list item.
Why: alt text is usually a caption such as "a owl on a branch", and flagging its lowercase start as a sentence start was a false positive.
Docs: architecture.md (markup filters).

## 2026-12-12: Spelling suggestions start with inflection repairs

Decision: a misspelling's suggestions start with regular-inflection repairs of the word that the lexicon knows (*technologys* → *technologies*, *stoped* → *stopped*), ahead of the backend's.
Why: backends rank by edit distance, so *technologys* got *technology* first; the repair is almost always what the writer meant.
Generating every wrong *-ys* plural into `irregular-forms` was the alternative, at over 6,000 entries.
Docs: spelling.md (diagnostics).

## 2026-12-13: Spelling yields before duplicates are dropped

Decision: a `spelling` diagnostic on the same span as another rule's is dropped first, and only then are same-span, same-suggestion duplicates removed.
Why: a rule with no suggestion (`apostrophe-plural` on *apple's*) and a misspelling with none counted as duplicates, so the more severe misspelling won and the rule that knew what was wrong vanished.
Docs: output.md (ordering and deduplication).

## 2026-12-20: Misspellings are remembered for the run

Decision: a word the backend reports as misspelled isn't sent again in the same run; it's reported from a cache with the same suggestions.
Why: hunspell spends about 20 ms finding suggestions for each unknown word, which was nearly all of a run's time, and the same unknown words (names, jargon) repeat.
On a 4,200-word changelog the time went from 4.2 s to 1.9 s, with identical output.
Docs: spelling.md (backend protocol), architecture.md (crate layout), status.md.
