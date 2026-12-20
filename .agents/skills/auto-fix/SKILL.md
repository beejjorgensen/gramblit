---
name: auto-fix
description: Generate 100 bad-grammar sentences, run Gramblit on them, and fix the misses and false positives in rules, lexicon, or disambiguation. Run only when the user explicitly asks; never start it on your own.
disable-model-invocation: true
---

# Auto-fix round

Generate bad sentences, check them, and improve Gramblit where it falls short.
Run this only when the user asks for it.

The guiding judgment: fix what real writers get wrong most often.
"The dog and went shopping" is a likely slip and worth catching.
"The and but or of" is also wrong, but nobody writes it, so it isn't worth a rule that could misfire.

## 1. Prepare

* Branch from `main` as `auto-fix-<date>`.
* Read the [decisions](../../../docs/decisions/README.md) files `rules.md`, `lexicon.md`, and `engine.md` in full, and skim [rule-catalog.md](../../../docs/rule-catalog.md).
  Refine an earlier decision with a new entry; never silently reverse one.
* The committed `errors.jsonl` and `clean.jsonl` in `crates/gramblit/tests/golden/` are the regression baseline: `cargo test --test golden` fails on any change to them.

## 2. Generate 100 bad sentences

Write them to a scratch file, one per line.

* Weight the mix by how often each error happens in real writing, both native writers' slips and common learner errors.
  Typical areas: subject-verb agreement, verb forms and tense, a/an, confusables (its/it's, your/you're, then/than, to/too), missing or doubled words, pronoun case, determiners, comma splices.
* Use realistic, everyday sentences of varied length.
  Include a few long ones where the error sits far from what triggers it.
* One error per sentence.
* Skip near-duplicates of lines already in `errors.txt`.
* For each, write the corrected sentence too, in a second file on the same line number.
  These probe for false positives.
* Tag each sentence with an estimated frequency: common, occasional, or rare.

## 3. Run the checker

Run both files with all default rules and spelling off.
Sort each pair into one of:

* caught, with the right message and fix;
* caught, but with a wrong message or fix;
* missed;
* false positive on the corrected sentence.

## 4. Triage by frequency

Work in this order:

1. False positives on correct text (they hurt every user).
2. Misses and wrong fixes tagged common.
3. Misses tagged occasional.

Leave rare errors as known misses unless the fix is trivial and safe.

## 5. Fix

* Use the [add-rule](../add-rule/SKILL.md) skill for every rule change.
  Lexicon, inflection, and disambiguation changes go in their usual files under `data/en/`.
* Keep every existing `good` example.

## 6. Resolve conflicts by frequency

A fix often breaks something else: a new failure in `--test-rules`, in the all-rules example test, in `clean.txt`, or a change against the baseline from step 1.
When two behaviors can't both be kept:

* Estimate which error is more common in real writing, and how often each pattern shows up in correct text.
* Keep the behavior that serves the more common case.
  Turn the losing case into a `good` example or a known miss in `errors.txt`.
* If neither can be kept without false positives on common correct text, drop the change.
  Make the rule default-off only if that's the only way to keep it.
* Record each non-obvious trade-off in `docs/decisions/` (usually `rules.md`), with an index row: both errors, and why one won.

## 7. Record in the goldens

* Append all 100 bad sentences to `errors.txt`.
  Misses stay as known misses, so catching them later shows up in the diff.
* Append to `clean.txt` the corrected sentences that probe a risky pattern.
* Bless with `GRAMBLIT_BLESS=1 cargo test --test golden`, then review every line of the diff.

## 8. Verify and commit

* Run `tools/check.sh`.
* Update `docs/status.md` if a to-do changes.
* Check `git status` before staging.
* Commit on the branch.
  The commit message explains the golden diff ([architecture.md § Testing](../../../docs/architecture.md#testing)).
  Merge and push only if the user asks.

## 9. Report

* Caught before and after, out of 100.
* False positives found and fixed.
* Known misses left, by frequency tag.
* Each conflict and how it was settled.
