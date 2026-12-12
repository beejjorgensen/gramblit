# Rules

Grammar, usage, style, and typography checks are **data**: TOML rule files that Gramblit loads at startup.
The bundled rules are compiled into the binary.
Users add or replace rules with their own files (see [config.md](config.md) for where those go).

* [Rule files](#rule-files)
* [Rule fields](#rule-fields)
* [Matchers](#matchers)
* [Token patterns](#token-patterns)
* [Suggestions and messages](#suggestions-and-messages)
* [Examples and testing](#examples-and-testing)

What rules match against (sentences, tokens, POS tags, the lexicon, and `[[disambiguate]]` tables) is in [text-model.md](text-model.md).

## Rule files

A rule file has a `[meta]` table and any number of `[[rule]]` and `[[disambiguate]]` tables ([text-model.md](text-model.md#disambiguation-rules)).

```toml
[meta]
name = "my-rules"        # used in error messages
format = 1               # rule-file format version (must be 1)
language = "en"         # must be "en"
```

Rules are loaded in this order: bundled rules, user `rules.d/`, project rules, then `--rules` files.
If a rule has the same `id` as one already loaded, it **replaces** that rule.
Rule ids must be unique within a single file.

An unknown key anywhere is an error.
That catches typos, and `--check-config` reports it with its file:line:col.

## Rule fields

| Field | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | Unique kebab-case id (`[a-z0-9]+(-[a-z0-9]+)*`). It can't match a category name. |
| `category` | yes | string | `grammar`, `typo`, `punctuation`, `style`, `usage`, `typography` (this is the authoritative list) |
| `severity` | no | string | `error`, `warning` (default), `info` |
| `enabled` | no | bool | On in the `default` profile (default `true`) |
| `fixable` | no | bool | `suggestions[0]` is safe for `--diff`/`--write` (default `false`) |
| `message` | yes | string | Short diagnostic text. It may use [placeholders](#suggestions-and-messages). |
| `description` | no | string | A longer explanation, printed by `--explain` |
| `url` | no | string | A reference link, printed by `--explain` |
| `tags` | no | array of strings | Free-form labels, e.g. `["confused-words"]` |
| `params` | no | table | Tunable values with their defaults. Users override them per key. |
| `suggest` | no | array of strings | Suggestion templates, in priority order |
| `case` | no | string | `preserve` (default) or `exact`. See below. |
| `antipatterns` | no | array of patterns | Exceptions. See below. |
| `examples` | no | array of tables | Test cases. See [below](#examples-and-testing). |
| *matcher* | yes | — | Exactly one of `pattern`, `patterns`, `regex`, `phrases`, `builtin`, or one or more `[[rule.variant]]` tables |

### Variants

Sometimes one logical rule needs different matchers with different suggestions.
For example, `a-an` covers both *a → an* and *an → a*.
In that case, leave the matcher off the rule and give it `[[rule.variant]]` tables instead.
Each variant has its own matcher, and it may also set `suggest`, `message`, `antipatterns`, `fixable`, or `examples`.
Anything a variant doesn't set comes from the rule.
A rule with variants can't have a matcher of its own.
The variants all share the rule's id, so users enable, disable, and override them as one rule.

```toml
[[rule]]
id = "a-an"
category = "grammar"
severity = "error"
fixable = true
message = "Use \"{suggestion}\" before \"{2}\"."

[[rule.variant]]
pattern = [ { word = "a", mark = true }, { regex = "[aeiou].*" } ]
suggest = ["an"]
antipatterns = [ [ { word = "a" }, { regex = "(uni|use|usu|uti|eu|one|once|ure).*" } ] ]
examples = [ { bad = "It was a apple.", fix = "It was an apple." }, { good = "a university" } ]

[[rule.variant]]
pattern = [ { word = "an", mark = true }, { regex = "[b-df-hj-np-tv-z].*" } ]
suggest = ["a"]
antipatterns = [ [ { word = "an" }, { regex = "(hour|honest|honou?r|heir).*" } ] ]
examples = [ { bad = "an banana", fix = "a banana" }, { good = "an hour" } ]
```

## Matchers

Each rule (or variant) has exactly one matcher.

### 1. `pattern` / `patterns`: token sequences

`pattern` is an array of [token elements](#token-patterns).
`patterns` is an array of such arrays, any one of which can match.
Token patterns are the main way to write grammar and usage rules, because they can use word, lemma, and part-of-speech constraints.
A pattern never crosses a sentence boundary.

```toml
[[rule]]
id = "passive-voice"
category = "style"
severity = "info"
enabled = false
message = "Passive voice: \"{0}\". Consider an active construction."
pattern = [
  { lemma = "be", mark = true },
  { pos = "RB", min = 0, max = 2, mark = true },
  { pos = "VBN", mark = true },
]
antipatterns = [
  [ { lemma = "be" }, { words = ["born", "supposed", "used"] } ],
]
examples = [
  { bad = "The ball was thrown by Sam.", good = "Sam threw the ball." },
]
```

### 2. `regex`: raw text

`regex` is a regular expression run over each paragraph of prose (markup already removed).
It's meant for spacing, punctuation, and typography, where tokens get in the way.

* The dialect is Rust's `regex` crate: no lookaround, no backreferences.
  Inline flags such as `(?i)` work.
* The reported span is the whole match.
  If the regex has a capture group named `mark`, the span is that group instead.
  An empty `mark` group reports an insertion point; an empty match is skipped.
* Capture groups can be used in messages and suggestions as `{N}` or `{name}`.
* Use TOML literal strings (`'…'`) so backslashes don't need escaping.

```toml
[[rule]]
id = "space-before-punct"
category = "punctuation"
severity = "warning"
fixable = true
message = "Remove the space before \"{p}\"."
regex = '(?P<mark>[ \t]+)(?P<p>[,.;:!?])'
suggest = [""]
examples = [
  { bad = "Hello , world.", good = "Hello, world.", fix = "Hello, world." },
]
```

### 3. `phrases`: bulk lists

`phrases` is a short way to write many fixed-phrase rules that share one message.
Each entry is `[phrase, suggestion, suggestion…]`.
The phrase is split on whitespace, and each word becomes a case-insensitive `word` element.
A word with punctuation inside it (such as `e.g.`) becomes one element per token.
A phrase can also include `{pos=…}` or `{lemma=…}` elements in braces.

```toml
[[rule]]
id = "could-of"
category = "grammar"
severity = "error"
fixable = true
message = "\"{0}\" should be \"{suggestion}\"."
phrases = [
  ["could of",  "could have"],
  ["would of",  "would have"],
  ["should of", "should have"],
  ["must of",   "must have"],
  ["might of",  "might have"],
]
antipatterns = [
  [ { word = "of" }, { word = "course" } ],
]
examples = [
  { bad = "I could of gone.", good = "I could have gone.", fix = "I could have gone." },
  { good = "We could of course leave early." },
]
```

In a phrase entry, the suggestions are literal text.
They don't go through `suggest`, and `case = "preserve"` still applies.
A `phrases` rule can't also set `suggest`.

### 4. `builtin`: checks implemented in code

Some checks can't reasonably be written as patterns.
`builtin` names a check written in Rust and configured with `params`.
The rule's id, category, severity, message, and examples still come from the data file, so these rules are tuned the same way as any other.

| Builtin | Params | What it does |
|---|---|---|
| `sentence-length` | `max_words` (int, at least 1) | Flags sentences with more than `max_words` word and number tokens. The message can use `{count}` and `{max_words}`. |
| `oxford-comma` | `prefer` (`always`/`never`) | Finds lists of three or more items (each up to three words) and flags whether the final comma is there or not, depending on `prefer`. It reports the last item's final word through the conjunction, suggests the text with the comma added or removed, and fills `{conj}`. |
| `spelling` | — | The spell checker. See [spelling.md](spelling.md). |

A builtin's params are checked when the rule loads.
A builtin rule takes its suggestions from the builtin, so it can't set `suggest`.

```toml
[[rule]]
id = "long-sentence"
category = "style"
severity = "info"
enabled = false
message = "Sentence is {count} words long (max {max_words})."
builtin = "sentence-length"
params = { max_words = 35 }
```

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

## Examples and testing

Each entry in `examples` is a table with any of these keys:

| Key | Meaning |
|---|---|
| `bad` | Text that must produce at least one diagnostic from this rule |
| `good` | Text that must produce none from this rule |
| `fix` | Requires `bad`: the text that results from applying `suggestions[0]` of every diagnostic this rule reports on `bad` |

`gramblit --test-rules` runs the examples of every rule that's loaded, including user rules, with only that one rule enabled.
Every bundled rule must have at least one `bad` and one `good` example.
CI enforces this.
