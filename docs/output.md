# Output

Every output format shows the same underlying **diagnostic model**.
That model is the contract between the checker core and anything that consumes it: the CLI formatters now, and an editor integration later.

## Diagnostic model

| Field | Type | Notes |
|---|---|---|
| `file` | string | The path as given on the command line, the `--stdin-filename` name, or `-` |
| `start`, `end` | integer | Byte offsets into the **original** source buffer, as a half-open range |
| `line`, `column` | integer | 1-based position of `start`. Columns count Unicode scalar values. |
| `end_line`, `end_column` | integer | 1-based position of `end` |
| `rule` | string | Rule id, e.g. `a-an` |
| `category` | string | The rule's [category](rules.md#rule-fields) |
| `severity` | string | `error`, `warning`, `info` |
| `message` | string | A short message for people, with placeholders already filled in |
| `matched` | string | The source text covered by `start..end` |
| `suggestions` | array | Ordered from best to worst. Each one is `{ "replacement": string, "start": int, "end": int }`. The suggestion's span is usually the diagnostic's span, but it can be narrower. |
| `fixable` | bool | Whether the rule allows automatic use of `suggestions[0]` |

Severity maps directly onto LSP: `error` → Error, `warning` → Warning, `info` → Information.

An empty `replacement` means "delete this."
A zero-width span (`start == end`) means "insert here."

## Formats

### `human` (default on a TTY)

```
essay.txt:3:8: error: Use "an" before a vowel sound. [a-an]
   3 | It was a honest mistake, and could of been avoided.
     |        ^ → an
essay.txt:3:30: error: "could of" should be "could have". [could-of]
   3 | It was a honest mistake, and could of been avoided.
     |                              ^^^^^^^^ → could have
```

* The header line uses the same layout as `gnu`, so you can still match it with grep.
* `-C N` adds N lines of context above and below the offending line.
* Up to `--max-suggestions` suggestions are joined with ` | `.
  A deletion (empty replacement) is shown as `""`.
* Tabs before the underline are kept, so the underline lines up with the source.
* Color: severity is shown in red, yellow, or blue, the rule id is dimmed, and the underline matches the severity color.
* When an issue spans more than one line, only its first line is underlined, and the underline ends with `…`.

### `gnu` (default when stdout isn't a TTY)

```
essay.txt:3:8: error: Use "an" before a vowel sound. [a-an]
essay.txt:3:30: error: "could of" should be "could have". [could-of]
```

One line per diagnostic in the form `file:line:col: severity: message [rule]`.
This is the GNU error format, so it works unchanged with vim's `:make`/quickfix (`errorformat %f:%l:%c: %t%*[^:]: %m`), emacs `compile-mode`, and similar tools.
Suggestions aren't included.
Newlines in messages become spaces.

### `jsonl`

One JSON object per line, one line per diagnostic, using exactly the fields from the model above plus `"schema_version": 1`.
Diagnostics come out file by file as each file finishes.
If a file has no diagnostics, it produces no lines.

### `json`

One document, written after every file has been checked:

```json
{
  "schema_version": 1,
  "gramblit_version": "0.1.0",
  "files": [
    { "path": "essay.txt", "diagnostics": [ { "rule": "a-an", "...": "..." } ] }
  ]
}
```

Every input file appears, including those with no diagnostics.
A file that failed to read gets `"error": "message"` in place of `diagnostics`.

### Schema stability

`schema_version` changes only when a field is removed or its meaning changes.
Adding fields doesn't change the version, so consumers must ignore fields they don't recognize.

## Ordering and deduplication

* Files appear in the order they were given.
* Within a file, diagnostics are sorted by `start`, then by `end`, then by severity (most severe first), then by rule id.
* If two diagnostics have the **same span and the same first suggestion**, only the more severe one is kept.
  If they're equally severe, the one whose rule id sorts first is kept.
* A `spelling` diagnostic is dropped when another rule reports the same span, since that rule knows what the word is (*runned* is an irregular verb, not a typo).
  This happens before the same-suggestion check, so a rule that gives no suggestion isn't lost to a misspelling that gives none.
* Diagnostics that overlap but aren't identical are all reported.

## Diff output (`--diff`)

A standard unified diff with paths `a/<file>` and `b/<file>` and 3 lines of context, so `patch -p1` applies it from the directory where Gramblit ran.
For stdin, both paths are the `--stdin-filename` name, or `-` if none was given.
Files with no fixes are left out.
When there are no fixes at all, the output is empty and the exit code is 0.
