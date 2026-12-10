# Spelling

Gramblit doesn't ship its own spell checker.
It uses whichever system spell checker is installed, **hunspell** or **aspell**.
Both speak the ispell pipe protocol (`-a`), which keeps the integration small and lets users rely on dictionaries they already have.

## Backend selection

| `--spell-backend` | Behavior |
|---|---|
| `auto` (default) | Look for `hunspell` on `PATH`, then `aspell`. Use the first one found. |
| `hunspell` | Run `hunspell -a -d <lang>` |
| `aspell` | Run `aspell -a --lang=<lang> --encoding=utf-8` |
| `none` | No spell checking |

* `<lang>` comes from `--lang` / `[spelling].lang` (default `en_US`).
* If no backend is found, or the one chosen fails to start, or its dictionary is missing, Gramblit prints **one** warning to stderr (`gramblit: spelling disabled: …`) and keeps going without spell checking.
  That doesn't change the exit code.
* If spelling is turned off (`--no-spell`, `-d spelling`, a profile, or config), no process is started.

## Protocol

There's one long-running child process per Gramblit invocation.

1. Read the banner line the backend prints when it starts.
2. Send `!` to put it in terse mode, so it only reports misspellings.
3. For each prose line, send `^` + the line, with spell-ignored tokens replaced by spaces of the same width.
   The `^` prefix stops the backend from reading the line as a command, and the padding keeps offsets lined up.
4. Read responses until a blank line comes back:
   * `& word count offset: s1, s2, …` → misspelled, with suggestions
   * `# word offset` → misspelled, no suggestions
5. Turn the offsets (counted in characters, minus 1 for the `^`) back into byte spans in the source using the prose offset map.

The child process is behind a `SpellChecker` trait (see [architecture.md](architecture.md)), so that tests can use a fake, and so that a future editor server can keep one process alive across checks.

## What gets checked

The spell checker only sees **prose** tokens.
These are skipped:

* Anything the markup filter removes (code, math, tags, URLs in link targets, etc.)
* Opaque tokens: URLs, email addresses, `@handles`, paths
* Tokens that look like code: `camelCase`, `snake_case`, `ALLCAPS123`, tokens containing digits, tokens with `.` inside them (`file.txt`)
* Words in the personal dictionaries: `$CONF/dictionary.txt`, project `dictionary` files, `[spelling].dictionaries`, and `--dict`.
  These comparisons ignore case unless the dictionary entry itself has uppercase letters.
  In that case the match must be exact, so `GitHub` doesn't also allow `github`.
* Words in the Gramblit lexicon that are tagged `NNP`/`NNPS` aren't skipped.
  The backend gets the final say on those.

Gramblit doesn't use the backend's own personal dictionary files (`~/.hunspell_en_US`, `~/.aspell.en.pws`).
Personal words are filtered out in Gramblit **before** anything is sent, so the result is the same whichever backend is used.

## Diagnostics

Misspellings are reported by the built-in rule `spelling`:

| Field | Value |
|---|---|
| `rule` | `spelling` |
| `category` | `typo` |
| `severity` | `error` (can be overridden) |
| `message` | `Unknown word "{0}".` (can be overridden) |
| `suggestions` | The backend's suggestions in its order, capped by `--max-suggestions` |
| `fixable` | `false`. Spelling suggestions are never applied automatically. |

Because spelling is a normal rule, inline directives, profiles, and overrides all work on it.
For example: `<!-- gramblit-disable-next-line spelling -->`.
