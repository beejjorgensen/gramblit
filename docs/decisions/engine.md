# Decisions: engine

Append-only log of spec changes about the text model and rule engine: sentences, tokens, tags, disambiguation, and the pattern language.
See [README.md](README.md) for how to use the log and the entry format.

## 2026-12-10: Split the text model out of rules.md

Decision: sentences, tokens, POS tags, the lexicon, and disambiguation rules move to `text-model.md`.
`rules.md` keeps the rule file format.
Why: they serve different modules (`text/` and `lexicon/` versus `rules/`), so each reader loads only what it needs.
Docs: rules.md, text-model.md, README.md, config.md.

## 2026-12-10: One prose string per document, with token spans in prose offsets

Decision: a markup filter produces one prose string with an offset map and a list of block-start offsets, not a list of prose segments.
Tokens and sentences carry prose offsets, and the offset map turns them into source spans when a diagnostic is made.
Why: regex rules run over paragraph text and token rules over tokens, so both need one coordinate system.
Mapping once, at the end, matches the pipeline diagram and keeps decoded entities covering their whole source text.
Docs: architecture.md (crate layout, pipeline, markup filters), text-model.md (sentences and tokens).

## 2026-12-10: Rule-engine details settled during implementation

Decision: `{suggestion}` renders empty when there are no suggestions, and `{N}` renders empty when element or group N matched nothing.
`same_as` compares with the last token of an earlier element.
Overlapping matches are dropped across all of a rule's variants and alternatives.
A `phrases` rule can't set `suggest`, and a rule with variants can't have its own matcher.
An empty regex match is skipped, while an empty `mark` group reports an insertion.
`[meta]` must say `format = 1` and `language = "en"`.
Why: the spec left these open, and each choice is the one that keeps rule files unambiguous.
Docs: rules.md (rule files, variants, matchers, token patterns, suggestions and messages), architecture.md (crate layout), status.md.

## 2026-12-10: Disambiguation details

Decision: bundled `[[disambiguate]]` tables live in their own file, `data/en/rules/disambiguation.toml`, loaded before the category files.
Their ids are kebab-case.
A marked element that takes several tokens has the action applied to each.
Examples are checked with every disambiguation rule applied, comparing the exact tag list.
Why: disambiguation tables belong to no category, so a category file would be the wrong home.
Examples run the way real checking does, so they catch interactions between tables.
Docs: text-model.md (disambiguation rules), architecture.md (crate layout).

## 2026-12-10: Split sentences before lowercase words; drop the smart-quotes param

Decision: a paragraph is also split before a lowercase word after `.`, `!`, or `?`, except after an ellipsis or when a single `.` follows a one-letter word or a word with periods inside it.
`smart-quotes` has no `style` param.
Builtin params are validated at load, and builtin rules can't set `suggest`.
Why: with splits only before capitals, "The end. then we left." was one sentence, so `sentence-capital` (a `sentence_start` pattern) could never see "then".
A `style` param can't change what a regex matches, so it would have done nothing.
Docs: text-model.md (sentences and tokens), rule-catalog.md (off by default), rules.md (builtin).

## 2026-12-12: `pos_not` and pronoun-case transforms

Decision: a token-pattern element can set `pos_not`, a tag regex that no tag of the token may match.
Templates gain the `subject` and `object` transforms for personal pronouns.
Why: broad grammar rules need "a past tense that can't be a participle" (*has went*), which `not` can't say inside one element, and pronoun-case rules otherwise need one variant per pronoun.
The case table is fixed in code: the pronouns are a closed set, and the lexicon doesn't link *me* to *I*.
Docs: rules.md (token patterns, suggestions and messages).

## 2026-12-12: `clause_start` and `sentence_end` pattern keys

Decision: two element keys.
`clause_start` holds for a sentence's first word and for a word after `;`, `:`, a subordinator, or a comma plus *but*/*yet*/*so*; the word lists are fixed in code.
`sentence_end` holds for a sentence's last word.
`noun-verb-agreement` and the *it*/*you* checks in `subject-verb-basic` now use `clause_start` instead of `sentence_start`.
Why: those rules only saw subjects at the start of a sentence, so they missed the one after *but* in a sentence like *It was late, but the ducks is happy*.
Listing clause openers in every variant would have doubled the variants.
A comma plus *and* is left out because it can end a list, and preposition-like openers (*since*, *after*) are left out because English inverts after them.
`sentence_end` lets a rule require that a word ends its sentence, as in *which it was delicious*.
Also, `rules.md` was split: the pattern language and templates moved to `rule-patterns.md`.
Docs: rule-patterns.md (token patterns).

## 2026-12-13: `verb_number` pattern key and verb-number transforms

Decision: an element key `verb_number` (`singular` or `plural`) matches a finite verb by the number its form shows, and the transforms `singular_verb` and `plural_verb` turn it into the other number.
*be*, *have*, and *do* use a fixed table (*were* → *was*, *haven't* → *hasn't*); other verbs inflect through the lexicon.
A `VBP` word that can also be a past tense or participle (*put*, *come*) shows no number, which keeps the old rules' `pos_not = "VBD|VBN"` behavior.
Why: agreement rules repeated each variant once per verb form (*is, was, isn't, wasn't, doesn't, hasn't, VBZ*, and the plural set), 25 variants in `noun-verb-agreement` alone.
Every new subject shape, such as a noun followed by a prepositional phrase, would have had to be copied that many times.
The rewrite left the golden output unchanged.
Docs: rule-patterns.md (token patterns, transforms).

## 2026-12-13: `clause_start` after an introductory phrase

Decision: a word after a comma is also a clause start when nothing since the clause began could be a finite verb, and the word isn't a coordinator.
Why: *Yesterday, the students was late* went unchecked, because agreement rules only look at clause starts.
Treating an ambiguous word (*end* in *In the end,*) as a verb only costs a miss, never a false alarm.
Docs: rule-patterns.md (token patterns).

## 2026-12-13: Dialogue doesn't split before a lowercase word

Decision: a `?` or `!` inside closing quotes doesn't end a sentence before a lowercase word (*"Where?" he asked*).
This refines the 2026-12-10 entry on splitting before lowercase words, which still holds for `.` and for unquoted `?` and `!`.
Why: every dialogue attribution after a quoted question or exclamation was flagged by `sentence-capital`.
A `."` before a lowercase word still splits, because dialogue puts a comma there.
Docs: text-model.md (sentences and tokens).

## 2026-12-13: Relative pronouns open a clause

Decision: `clause_start` also holds after *which*, *who*, and *whom*.
This adds to the 2026-12-12 openers list; prepositions such as *since* and *after* are still left out.
Why: *The old house, which nobody have lived in* went unchecked, because the relative clause's subject wasn't a clause start.
A verb right after the pronoun (*who runs*) is guarded by antipatterns in the rules that look for bare subjects.
Docs: rule-patterns.md (token patterns).

## 2026-12-20: `clause_start` skips verb readings after a determiner or preposition

Decision: when looking for a finite verb in an introductory phrase, a word right after a determiner, a possessive, or a preposition that can't be a verb doesn't count.
This refines the 2026-12-13 entry "`clause_start` after an introductory phrase": *In the end, the dogs* now starts a clause at *the*, where the old rule read *end* as a possible verb and gave up.
Why: *After the long meeting with the clients from Japan, the managers was exhausted* went unchecked because *long* and *japan* are also verbs.
A word after *the* or *from* is the start of a noun phrase, so reading it as a verb only ever cost misses.
Docs: rule-patterns.md (token patterns).
