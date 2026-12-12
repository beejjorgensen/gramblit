# Rules

Grammar, usage, style, and typography checks are **data**: TOML rule files that Gramblit loads at startup.
The bundled rules are compiled into the binary.
Users add or replace rules with their own files (see [config.md](config.md) for where those go).

* [Rule files](#rule-files)
* [Rule fields](#rule-fields)
* [Matchers](#matchers)
* [Token patterns and suggestions](#token-patterns-and-suggestions)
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
| `message` | yes | string | Short diagnostic text. It may use [placeholders](rule-patterns.md#suggestions-and-messages). |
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

`pattern` is an array of [token elements](rule-patterns.md#token-patterns).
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

## Token patterns and suggestions

The pattern language and the templates for messages and suggestions are in [rule-patterns.md](rule-patterns.md).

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
