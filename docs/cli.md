# Command Line Interface

```
gramblit [OPTIONS] [FILE...]
gramblit --list-rules | --explain ID | --test-rules | --check-config | --print-config
```

## Input

* Gramblit checks each `FILE` in order.
  With no files, or when a file is `-`, it reads stdin.
* Input must be UTF-8.
  A leading BOM is ignored.
  If a file isn't valid UTF-8, Gramblit reports an I/O error for it (exit 2) and moves on to the next file.
* Files are checked and their results printed one at a time, so the output of one file appears before the next one is read.
  The `json` format is the exception (see [output.md](output.md)).

| Switch | Meaning |
|---|---|
| `-f`, `--input-format FMT` | `auto` (default), `text`, `markdown`, `latex`, `html` |
| `--stdin-filename NAME` | Treat stdin as if it were the file `NAME`. Its name sets the input format under `auto`, picks the project config, and shows up in the output. Nothing is read from `NAME`. |

With `auto`, the format comes from the file extension:

| Extensions | Format |
|---|---|
| `.md`, `.markdown`, `.mdown`, `.mkd` | markdown |
| `.tex`, `.latex`, `.ltx`, `.sty`, `.cls` | latex |
| `.html`, `.htm`, `.xhtml` | html |
| anything else, or stdin without `--stdin-filename` | text |

You can extend this map in config (see [config.md](config.md)).

## Rule selection

| Switch | Meaning |
|---|---|
| `-e`, `--enable LIST` | Turn on rules or categories. Repeatable, and comma-separated lists work. |
| `-d`, `--disable LIST` | Turn off rules or categories. Repeatable, and comma-separated lists work. |
| `--only LIST` | Turn off everything, then turn on only `LIST`. |
| `-p`, `--profile NAME` | Use a profile: `minimal`, `default`, `strict`, or one defined in your config. |
| `-s`, `--min-severity SEV` | Report only diagnostics at `SEV` or above: `error`, `warning`, or `info` (default `info`). |
| `--set ID.PARAM=VALUE` | Override one rule parameter, e.g. `--set long-sentence.max_words=25`. Repeatable. The value is read as a TOML value. |

On the command line, rule settings are applied from left to right.
A specific rule id wins over a category when both appear at the same precedence level.
So `-d style -e passive-voice` turns on `passive-voice` and turns off the rest of `style`.

## Rule and config sources

| Switch | Meaning |
|---|---|
| `-r`, `--rules FILE` | Load an extra rule file after all other rule sources. Repeatable. |
| `--no-builtin-rules` | Don't load the bundled rules. You still get the bundled lexicon. |
| `-c`, `--config FILE` | Use `FILE` in place of the user config file. |
| `--no-user-config` | Ignore `~/.config/gramblit/` entirely (config, `rules.d`, dictionary, lexicon). |
| `--no-project-config` | Don't search for `.gramblit.toml`. |

## Spelling

| Switch | Meaning |
|---|---|
| `--spell` / `--no-spell` | Turn spell checking on or off (default: on). This is the same as `-e spelling` / `-d spelling`. |
| `--spell-backend B` | `auto` (default), `hunspell`, `aspell`, `none` |
| `--lang LANG` | Dictionary language passed to the backend (default `en_US`) |
| `--dict FILE` | Extra personal word list. Repeatable. |

See [spelling.md](spelling.md).

## Output

| Switch | Meaning |
|---|---|
| `-o`, `--format FMT` | `human`, `gnu`, `json`, `jsonl`. Defaults to `human` when stdout is a TTY and `gnu` otherwise. |
| `--color WHEN` | `auto` (default), `always`, `never`. If `NO_COLOR` is set, `auto` means `never`. |
| `-C`, `--context N` | Lines of source context to show around each diagnostic in `human` format (default 0, which shows only the offending line). |
| `--max-suggestions N` | Show at most N suggestions per diagnostic (default 3, 0 = no limit). |
| `-q`, `--quiet` | Print no diagnostics. Only the exit code reports the result. |
| `--stats` | After all files, print a summary to stderr with counts per file, severity, and rule. |

## Fixing

| Switch | Meaning |
|---|---|
| `--diff` | Print a unified diff (to stdout, in place of diagnostics) that applies the first suggestion of every **fixable** diagnostic. You can pipe it to `patch -p1`. |
| `-w`, `--write` | Apply those same fixes to the files in place. For stdin, write the fixed text to stdout. Diagnostics that remain unfixed are written to stderr in `gnu` format. |

* Only rules marked `fixable = true` take part, and only diagnostics that pass the severity filter.
* If two fixes overlap, the one that starts earlier wins and the other is skipped.
  A later run will report it again.
* With `--diff`, the exit status is 1 if the diff isn't empty and 0 otherwise.
* `--write` checks each fixed text again, so the diagnostics on stderr, and the exit status, are what a fresh run would report.
* Gramblit never prompts.
  Interactive fixing is outside v1's scope.

## Introspection and maintenance

| Switch | Meaning |
|---|---|
| `--list-rules` | List every known rule: id, category, severity, on/off in the current config, and fixable. Honors `--format` (`human`/`gnu` print a table, `json`/`jsonl` print records). |
| `--explain ID` | Print the rule's message, description, parameters with their current values, and good/bad examples. |
| `--test-rules` | Run every loaded rule's `examples` (each `bad` must trigger the rule, each `good` must not), print the failures, and exit 1 if any fail. Rule authors use this. |
| `--check-config` | Parse and validate all config, rule, lexicon, and dictionary files. Print errors as `file:line:col: error: …` and exit 2 if any are invalid. |
| `--print-config` | Print the fully merged effective config as TOML, with a comment on each value saying where it came from. |
| `-V`, `--version` | Print the version and exit. |
| `-h`, `--help` | Print help and exit. |

* The `--list-rules` table has the columns `ID`, `CATEGORY`, `SEVERITY`, `ON` (`yes`/`no`), and `FIXABLE` (`yes`/`no`).
  Its records have the keys `id`, `category`, `severity`, `enabled`, and `fixable`.
* `--list-rules` and `--explain` show the rules as the current config leaves them, overrides included.
  An unknown id for `--explain` is a usage error (exit 2).
* `--stats` prints `gramblit: N diagnostics in N files: N error, N warning, N info`, then one line per file in input order, then one line per rule, most frequent first.

## Exit status

| Code | Meaning |
|---|---|
| 0 | No diagnostics at or above `--min-severity`. |
| 1 | At least one diagnostic was reported (or, with `--test-rules`, a test failed). |
| 2 | A usage error, an invalid config or rule file, or an I/O error. This takes priority over 1. |

A missing spell backend isn't an error.
Gramblit prints one warning to stderr and carries on.

With `--write`, the exit status reflects the diagnostics that are **left** once fixes are applied.

## Streams

* stdout: diagnostics, diffs, or the output of introspection commands.
* stderr: Gramblit's own warnings and errors, and `--stats`.
  Gramblit's own messages start with `gramblit: `.

## Environment

| Variable | Effect |
|---|---|
| `XDG_CONFIG_HOME` | Base directory for user config (default `~/.config`) |
| `GRAMBLIT_CONFIG` | Same as `--config` |
| `GRAMBLIT_PROFILE` | Same as `--profile` |
| `GRAMBLIT_FORMAT` | Same as `--format` |
| `GRAMBLIT_SPELL_BACKEND` | Same as `--spell-backend` |
| `GRAMBLIT_LANG` | Same as `--lang` |
| `NO_COLOR` | Turns off color under `--color auto` |

## Examples

```sh
gramblit README.md                          # check one file
gramblit -p strict docs/*.md                # pickier style
git diff --name-only | xargs gramblit -o gnu
gramblit --diff chapter1.tex | patch -p1    # apply safe fixes
some-tool | gramblit -f markdown -          # check from a pipe
gramblit -o jsonl notes.txt | jq 'select(.severity=="error")'
gramblit --set long-sentence.max_words=25 -e long-sentence essay.txt
```
