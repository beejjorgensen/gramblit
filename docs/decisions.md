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

## 2026-12-10: Penn punctuation tags, and lexicon details

Decision: punctuation tokens get Penn's punctuation tags (`!` and `?` are `.`, `;` and dashes are `:`, every quote is `"`, and so on), not the mark itself.
Lexicon files allow `#` comments, treat `’` as `'`, and reject unknown tags.
A hyphenated word found by its last part gets the earlier parts back on its lemma.
The lexicon is parsed when the `Checker` is built rather than lazily; the 50 ms startup target is rechecked with the full lexicon in stage 13.
Why: tagging `!` as `.` lets one `pos` condition match every sentence end.
The other points were unspecified, and building eagerly lets data errors surface when files load.
Docs: text-model.md (part-of-speech tags, lexicon), architecture.md (crate layout, performance targets).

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

## 2026-12-10: The bundled lexicon is searched in place

Decision: the generated lexicon and a generated inflection index are sorted text files that Gramblit binary-searches where they sit in the binary, instead of parsing them into a hash map or using `fst`.
Curated words keep only their curated readings.
Inflection transforms take the bundled form first, the first in byte order, and only then forms from added files, instead of the first in load order.
Why: parsing the 344,000-line lexicon took about 900 ms at startup, against a 50 ms target; searching in place starts in under 10 ms with no new dependency, and the files stay plain text that diffs well.
Curated entries are checked by hand, and Moby's coarse tags for closed-class words (`that`, `be`) would otherwise add wrong readings and forms such as `bes`.
Docs: text-model.md (lexicon), architecture.md (crate layout).

## 2026-12-11: Block-initial alt text is a fragment

Decision: in HTML, `alt` text that starts a block is a fragment block, like a list item.
Why: alt text is usually a caption such as "a owl on a branch", and flagging its lowercase start as a sentence start was a false positive.
Docs: architecture.md (markup filters).

## 2026-12-11: Capitalized words also get their lowercase readings

Decision: lookup combines a word's readings as written with its lowercase form's readings, instead of trying lowercase only when the word as written isn't found.
Why: the generated lexicon has about 40,000 capitalized entries, mostly names, so a sentence-initial `Me`, `He`, or `May` got only `NNP` and lost `PRP` or `MD`, which hid it from POS-based rules.
Docs: text-model.md (lexicon).

## 2026-12-12: `pos_not` and pronoun-case transforms

Decision: a token-pattern element can set `pos_not`, a tag regex that no tag of the token may match.
Templates gain the `subject` and `object` transforms for personal pronouns.
Why: broad grammar rules need "a past tense that can't be a participle" (*has went*), which `not` can't say inside one element, and pronoun-case rules otherwise need one variant per pronoun.
The case table is fixed in code: the pronouns are a closed set, and the lexicon doesn't link *me* to *I*.
Docs: rules.md (token patterns, suggestions and messages).

## 2026-12-12: A generated rule file, and spelling yields to other rules

Decision: `data/en/rules/irregular-forms.toml` is generated by `tools/lexicon/generate.py` and is the one bundled rule file that isn't a category file.
A `spelling` diagnostic is dropped when another rule reports the same span.
Inflection transforms use the word's readings of the target's part of speech first.
Why: the over-regularized forms (*runned*, *catched*) must be exactly the ones the lexicon doesn't know, so they come from the same generator, and a hand-kept list would drift.
Those words are also unknown to the spell checker, and "irregular: use *ran*" says more than "unknown word".
The verb *saw* inflected through the noun *saw* gave *sawn*.
Docs: architecture.md (crate layout), output.md (ordering and deduplication), rules.md (suggestions and messages), tools/lexicon/README.md.

## 2026-12-12: Tests for rules working together

Decision: a unit test runs every bundled rule's examples with all default rules on, and the golden cases `errors.txt` and `clean.txt` track what common errors are caught and which correct prose must stay clean.
A rule change that alters either golden file explains the diff in its commit message.
Why: `--test-rules` runs each rule alone, so it can't see one rule breaking another, and new broad rules made that easy to do.
Docs: architecture.md (testing).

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

## 2026-12-12: Spelling suggestions start with inflection repairs

Decision: a misspelling's suggestions start with regular-inflection repairs of the word that the lexicon knows (*technologys* → *technologies*, *stoped* → *stopped*), ahead of the backend's.
Why: backends rank by edit distance, so *technologys* got *technology* first; the repair is almost always what the writer meant.
Generating every wrong *-ys* plural into `irregular-forms` was the alternative, at over 6,000 entries.
Docs: spelling.md (diagnostics).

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

## 2026-12-13: Spelling yields before duplicates are dropped

Decision: a `spelling` diagnostic on the same span as another rule's is dropped first, and only then are same-span, same-suggestion duplicates removed.
Why: a rule with no suggestion (`apostrophe-plural` on *apple's*) and a misspelling with none counted as duplicates, so the more severe misspelling won and the rule that knew what was wrong vanished.
Docs: output.md (ordering and deduplication).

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

## 2026-12-20: Regular plurals for WordNet exception nouns, and no plural for uncountable ones

Decision: a noun in WordNet's `noun.exc` also gets its regular plural, unless its exception plural is a native irregular one (*calves*, *men*, *analyses*, *feet*, *children*).
Uncountable and zero-plural nouns (*information*, *sheep*) get no plural, and their regular plural goes in `irregular-forms`.
Inflection transforms prefer a noun's regular plural over its other ones.
This refines the 2026-12-10 entry on searching the lexicon in place, whose first-in-byte-order choice still holds for every other form.
Why: 1,726 nouns had only their exception plural, so *brothers*, *cameras*, and *antennas* weren't plural nouns at all, and "two brother" suggested *brethren*.
Meanwhile Moby's nouns gave *informations*, *sheeps*, and *womens* readings, which hid those common learner errors.
Docs: text-model.md (lexicon), tools/lexicon/README.md.

## 2026-12-20: Common errors win over rare correct readings in confusable rules

Decision: `then-than` flags *more expensive then*, `their-there-theyre` flags *Their coming over* and a sentence-final *their*, and `noun-and-verb` flags a clause that opens with a noun phrase, then *and* and a past-tense verb (*The dog and went shopping*).
Why: each pattern has a rare correct reading (*it was more expensive then*, the possessive gerund *their coming over was a surprise*), but the error is far more common in real writing.
Where the correct reading is cheap to spot, an antipattern keeps it: a verb after the *-ing* word (*Their coming was*), a noun after it (*their remaining bits*), or a preposition before *their*.
*These kind of things* stays a `good` example of `determiner-noun-agreement`, as before.
Docs: rule-catalog.md (on by default).

## 2026-12-20: Misspellings are remembered for the run

Decision: a word the backend reports as misspelled isn't sent again in the same run; it's reported from a cache with the same suggestions.
Why: hunspell spends about 20 ms finding suggestions for each unknown word, which was nearly all of a run's time, and the same unknown words (names, jargon) repeat.
On a 4,200-word changelog the time went from 4.2 s to 1.9 s, with identical output.
Docs: spelling.md (backend protocol), architecture.md (crate layout), status.md.

## 2026-12-20: "your back" is the noun unless a cue says "returned"

Decision: *back* has noun, adjective, and verb readings as well as the adverb, so the possessive + adverb variants of `its-its`, `your-youre`, and `their-there-theyre` no longer fire on it.
A narrower variant flags *your/their/its back* only before a cue such as *soon*, *again*, or *from* (*I hope your back soon*), or at a sentence end after *glad*, *hope*, or *hear* (*So glad your back!*).
It never fires after a preposition or a verb like *watch* or *turn*.
This refines the 2026-12-20 entry "Common errors win over rare correct readings": here the correct reading (*behind your back*, *arched its back*) is the common one, so it wins.
"I see your back." is ambiguous and is left alone.
Why: *back* was curated as an adverb only, so "He talked behind your back" was flagged as *you're*.
Docs: rule-catalog.md (on by default).

## 2026-12-20: "There's a lot of" + a plural, and "left there" + a noun

Decision: `there-is-are` flags *there is*, *there was*, and *there's* before *a lot of*, *a couple of*, or *a number of* and a plural noun (*There's a lot of reasons* → *There are*).
*leave* is dropped from the verbs after which `their-there-theyre` reads *there* as a place, so *The students left there backpacks* is flagged.
Why: *there's a lot of* + plural is common in speech, but in writing it's one of the most frequent agreement slips, and the mass-noun reading (*There's a lot of work*) stays clean because the noun must be plural.
After *left*, *there* + a plural noun is almost always *their*; the place reading is followed by a time word (*left there early*, *left there years ago*), a preposition, or a name (*left there on Tuesday*), which the existing antipatterns and `pos_not` keep clean.
This refines the 2026-12-20 entry "Common errors win over rare correct readings in confusable rules".
Docs: rule-catalog.md (on by default).

## 2026-12-20: Classical-only plurals, and narrower confusable frames

Decision: nouns in `CLASSICAL_ONLY_PLURAL` (*criterion*, *phenomenon*, *stimulus*, *matrix*) get no regular plural, and their regular one (*criterions*) is an `irregular-forms` error.
This refines the 2026-12-20 entry on regular plurals for WordNet exception nouns, which assumed the regular forms were also right; for these nouns they aren't.
Nouns whose regular plural is also standard (*formulas*, *cactuses*, *indexes*) still get it.
`their-there-theyre` reads *their* + an *-ing* word as *they're* only at a clause start or after a verb like *think* or *hope*, so the possessive gerund after other verbs (*I enjoyed their singing*) stays clean.
This refines the 2026-12-20 entry "Common errors win over rare correct readings", which covered only the clause start.
`lose-loose` reads *to loose* + a noun as *lose* only after a verb like *want* or *try*, because *switch to loose clothing* is common.
Why: a review found "two criterion" suggesting *criterions*, and false positives on common correct frames (*took its time to load*, *affect that decision*, *discussed about twenty proposals*).
Docs: tools/lexicon/README.md, status.md.

## 2026-12-20: Moby's inflected forms aren't base verbs

Decision: a Moby verb ending in *-ed* or *-ing* that's a regular or WordNet form of another verb gets no base-verb readings, so *canceled* is only the past of *cancel*.
A verb WordNet treats as irregular because of British doubling (*cancelled*), a second regular past (*burned*, *dreamed*), or an archaic spelling (*addrest*) also gets its regular forms.
An `adj.exc` line whose form is its own lemma is skipped.
This refines the 2026-12-10 entry on the generated lexicon; curated words still keep exactly their readings.
Why: about 12,000 words such as *canceled* and *addressed* had a base-verb reading, so *The game was canceled* and *is addressed* were flagged as *be* + a plain verb, with *canceleding* as the fix.
Meanwhile *spelled*, *spilled*, and *spoiled* weren't in the lexicon at all, and *customer*, *number*, and *interest* were comparative or superlative adjectives.
On 99,000 words of license text and crate READMEs the change removes seven false positives and adds none.
Docs: text-model.md (lexicon), tools/lexicon/README.md.

## 2026-12-20: `clause_start` skips verb readings after a determiner or preposition

Decision: when looking for a finite verb in an introductory phrase, a word right after a determiner, a possessive, or a preposition that can't be a verb doesn't count.
This refines the 2026-12-13 entry "`clause_start` after an introductory phrase": *In the end, the dogs* now starts a clause at *the*, where the old rule read *end* as a possible verb and gave up.
Why: *After the long meeting with the clients from Japan, the managers was exhausted* went unchecked because *long* and *japan* are also verbs.
A word after *the* or *from* is the start of a noun phrase, so reading it as a verb only ever cost misses.
Docs: rule-patterns.md (token patterns).

## 2026-12-20: The collective-noun guard applies only to subjects

Decision: `noun-verb-agreement` leaves a plural verb after a collective noun (*The team are*) alone only when the collective noun starts the clause, alone or after a determiner, not when it's inside a prepositional phrase.
Why: the old guard matched anywhere, so *Everyone on the team agree* went unchecked; there the subject is *everyone*, which is always singular.
British usage (*The team are playing well*) stays clean.
Docs: rule-catalog.md (on by default).

## 2026-12-20: `missing-be` and `missing-to`

Decision: two new default-on, fixable grammar rules.
`missing-be` flags a subject pronoun at a clause start followed straight by an *-ing* verb or by *very*/*so*/*too* and an adjective (*He going home*, *She very busy*), leaving *being* and *having* alone (*It being late, we left*).
`missing-to` flags *go* + *the* + a common place (*go the park*) and *explain*/*describe* + an object pronoun + a clause or noun phrase (*explained me how*).
`subject-verb-basic` no longer reads *She very busy* as *he go* (it suggested *busies*).
Why: both are frequent learner errors, and the frames are narrow enough to keep correct text clean: questions invert the pronoun (*Is he going?*), and only listed places and pronouns are checked (*go the distance*, *explain the rules*).
Docs: rule-catalog.md (on by default).
