# Rule patterns and suggestions

The token-pattern language used by `pattern`, `patterns`, and `antipatterns`, and the templates used by `message` and `suggest`.
The rule file format around them is in [rules.md](rules.md).

* [Token patterns](#token-patterns)
* [Suggestions and messages](#suggestions-and-messages)

## Token patterns

A pattern is a sequence of **elements**.
Each element matches a single token unless `min`/`max` say otherwise.
Every condition in an element must hold for the element to match (they're ANDed).

| Key | Type | Matches when… |
|---|---|---|
| `word` | string | The token's text equals this string (ignoring case unless `case_sensitive`) |
| `words` | array of strings | The token's text equals any of them |
| `regex` | string | The token's text fully matches this regex (anchored, case-insensitive unless `case_sensitive`) |
| `lemma` | string or array | Any of the token's lemmas matches |
| `pos` | string | Any of the token's [POS tags](text-model.md#part-of-speech-tags) fully matches this regex, e.g. `"VB[DN]"` or `"NNS?"` |
| `pos_not` | string | None of the token's tags fully matches this regex. With `pos`, `{ pos = "VBD", pos_not = "VBN" }` matches *went* but not *made*, which can be either. |
| `same_as` | int | The token's text equals the text of the last token matched by element N (1-based, ignoring case). N must be an earlier element. |
| `sentence_start` | bool | The token is (or isn't) the first word of its sentence |
| `clause_start` | bool | The token is (or isn't) the first word of a clause: of its sentence, or after `;` or `:`, after *because, although, though, when, whenever, while, whereas, if, unless, that, which, who,* or *whom*, or after a comma and *but*, *yet*, or *so*, or after a comma that ends an introductory phrase (*Yesterday, the students…*): one with no word since the clause started that could be a finite verb, counting a past tense only when it can't also be a participle (*Tired and hungry, the dogs…*), and not counting a word right after a determiner, a possessive, or a preposition that can't be a verb (*After the long meeting with the clients from Japan, the managers…*). Not after *, and* (it may end a list) nor after words that are also prepositions (*since, after, before, until, as*). |
| `sentence_end` | bool | The token is (or isn't) the last word of its sentence, not counting punctuation after it |
| `verb_number` | string | The token is a finite verb whose form shows this number, `singular` or `plural`. Singular: an `VBZ` or `VBZ+RB` tag (*is, has, goes, doesn't*), or *was*/*wasn't*. Plural: *were*/*weren't*, or a `VBP` or `VBP+RB` tag on a word that can't also be a past tense or participle (*are, have, go, don't*, but not *put* or *come*). *Am* has neither. |
| `case_sensitive` | bool | Turns off case folding for `word`, `words`, and `regex` (default `false`) |
| `not` | bool | Negates the whole element. It then matches any single token that *fails* the conditions. |

Quantity and reporting:

| Key | Type | Meaning |
|---|---|---|
| `min`, `max` | int | Repeat count (default 1, 1). `min = 0` makes the element optional. |
| `skip` | int | Allow up to N arbitrary tokens just before this element |
| `mark` | bool | Include this element in the reported span |

* An empty element `{}` matches any one token.
* Matching is greedy and backtracks.
  For a given start position, the longest match wins.
  Matches that overlap for the same rule (across its variants and alternatives) are dropped, keeping the earliest.
* **Reported span:** it runs from the first `mark`ed token to the last `mark`ed token.
  If nothing is marked, it's the whole match.
* **Antipatterns:** after a rule matches, Gramblit tries each antipattern over the same sentence.
  If an antipattern match overlaps the rule's matched tokens, the diagnostic is thrown away.
* **Normalization:** for matching, curly quotes (`‘ ’ “ ”`) are treated as straight quotes (`' "`).
  The original text is still what gets reported and replaced.

## Suggestions and messages

Templates in `message` and `suggest` can use these placeholders:

| Placeholder | Value |
|---|---|
| `{0}` | All of the matched text |
| `{N}` | Text matched by element N (patterns) or capture group N (regex). Empty if that element or group matched nothing. |
| `{name}` | A named regex capture group, or a rule param (e.g. `{max_words}`) |
| `{suggestion}` | `message` only: the first suggestion, after filling it in. Empty if there are no suggestions. |
| `{N:op}` | Element or group N with a transform applied |

Transforms:

| op | Effect |
|---|---|
| `lower`, `upper`, `capitalize` | Change the letter case |
| `plural`, `singular` | Noun inflection, using the [lexicon](text-model.md#lexicon) |
| `base`, `past`, `past_participle`, `present_3s`, `gerund` | Verb inflection, using the lexicon |
| `singular_verb`, `plural_verb` | A finite verb in that number: *are* → *is*, *don't* → *doesn't*, *goes* → *go*. A verb already in that number stays as it is. |
| `subject`, `object` | Personal pronoun case: *me* → *I*, *him* → *he*, *whom* → *who*, and back (*you* and *it* stay as they are) |

An inflection uses the word's readings of the same part of speech first, so the verb *saw* inflects as *see* and the noun as *saw*.
If an inflection can't be found in the lexicon, or a case transform is given a word that isn't a personal pronoun, that suggestion is dropped.
The diagnostic is still reported.

A suggestion replaces the **reported span**.
Use `""` to delete.
To write a literal brace, double it: `{{`.

**Deletions in pattern rules:** when a pattern or phrase rule suggests `""`, the suggestion's span is the reported span plus the horizontal whitespace just before it.
If there's none (the match starts a line), it takes the whitespace just after it instead.
That way, deleting a word doesn't leave a double space behind.
The diagnostic's own span stays on the word.
Regex rules get no such adjustment, since they control their spans exactly.

**Case handling** (`case = "preserve"`, the default): when the first letter of the matched text is uppercase, the suggestion's first letter is made uppercase.
When the matched text is all uppercase and longer than one letter, the whole suggestion is made uppercase.
With `case = "exact"`, suggestions are used exactly as written.
