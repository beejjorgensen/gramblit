# Spelling

Gramblit doesn't ship its own spell checker.
It uses whichever system spell checker is installed, **hunspell** or **aspell**.
Both speak the ispell pipe protocol (`-a`), which keeps the integration small and lets users rely on dictionaries they already have.

## Backend selection

| `--spell-backend` | Behavior |
|---|---|
| `auto` (default) | Look for `hunspell` on `PATH`, then `aspell`. Use the first one found. |
| `hunspell` | Run `hunspell -a -i utf-8 -d <lang>` |
| `aspell` | Run `aspell -a --lang=<lang> --encoding=utf-8` |
| `none` | No spell checking |

* `<lang>` comes from `--lang` / `[spelling].lang` (default `en_US`).
* If no backend is found, or the one chosen fails to start, or its dictionary is missing, Gramblit prints **one** warning to stderr (`gramblit: spelling disabled: …`) and keeps going without spell checking.
  That doesn't change the exit code.
* If spelling is turned off (`--no-spell`, `-d spelling`, a profile, or config), no process is started.
  The process starts when the first sentence with a word to check comes along.
* `--test-rules` never starts a backend.
  For `spelling`'s examples, a word counts as known if it's in the Gramblit lexicon, so the examples give the same result on every machine.

## Protocol

There's one long-running child process per Gramblit invocation.

1. Read the banner line the backend prints when it starts.
2. Send `!` to put it in terse mode, so it only reports misspellings.
3. For each sentence, send `^` + the sentence on one line, with every character that isn't part of a word to check replaced by a space.
   The `^` prefix stops the backend from reading the line as a command, and the padding keeps offsets lined up.
4. Read responses until a blank line comes back:
   * `& word count offset: s1, s2, …` → misspelled, with suggestions
   * `# word offset` → misspelled, no suggestions
5. Turn the offsets (minus 1 for the `^`) back into byte spans in the source using the prose offset map.
   Offsets are read as characters, then as bytes, and the reported word must be at that place; failing both, its first occurrence in the line is used.

Finding suggestions is most of the backend's time (about 20 ms per unknown word with hunspell), so a word reported as misspelled is remembered for the rest of the run, across files.
Before a sentence is sent, remembered words are blanked out of it and reported with their remembered suggestions; a sentence with nothing else left isn't sent at all.
Only ASCII words are blanked, so the rest of the line keeps both its character and byte offsets.

The child process is behind a `SpellChecker` trait (see [architecture.md](architecture.md)), so that tests can use a fake, and so that a future editor server can keep one process alive across checks.

## What gets checked

The spell checker only sees **prose** tokens.
These are skipped:

* Anything the markup filter removes (code, math, tags, URLs in link targets, etc.)
* Opaque tokens: URLs, email addresses, `@handles`, paths
* Tokens that look like code: `camelCase` (a lowercase first letter and an uppercase letter later, so `iPhone` but not `GitHub`), `snake_case`, `ALLCAPS123`, tokens containing digits, tokens with `.` inside them (`file.txt`)
* Words in the personal dictionaries: `$CONF/dictionary.txt`, project `dictionary` files, `[spelling].dictionaries`, and `--dict`.
  In `[spelling].dictionaries`, `~/` means the home directory and a relative path is relative to the config file.
  A named file that's missing is a config error.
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
| `suggestions` | Regular-inflection repairs that the lexicon knows (*technologys* → *technologies*, *stoped* → *stopped*), then the backend's suggestions in its order, capped by `--max-suggestions` |
| `fixable` | `false`. Spelling suggestions are never applied automatically. |

Because spelling is a normal rule, inline directives, profiles, and overrides all work on it.
For example: `<!-- gramblit-disable-next-line spelling -->`.
