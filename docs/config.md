# Configuration

## Files and locations

`$CONF` means `$XDG_CONFIG_HOME/gramblit`, which defaults to `~/.config/gramblit`.

| Path | Purpose |
|---|---|
| `$CONF/config.toml` | User settings (schema below) |
| `$CONF/rules.d/*.toml` | User rule files ([rules.md](rules.md)), loaded in lexical filename order |
| `$CONF/dictionary.txt` | Personal word list: one word per line, `#` starts a comment |
| `$CONF/lexicon.txt` | Extra lexicon entries ([text-model.md](text-model.md#lexicon)) |
| `$CONF/abbreviations.txt` | Extra abbreviations that don't end a sentence, one per line |
| `.gramblit.toml` | Project config: same schema as `config.toml`, plus an optional `[project]` table |

Every file is optional.
If a file is missing, it's skipped without a message.
If a file is present but malformed, that's an error (exit 2).

### Project config discovery

Gramblit looks for `.gramblit.toml` starting in the directory of the file being checked (or of `--stdin-filename`, or the current directory when reading plain stdin) and moving up through parent directories.
It stops at the first one it finds, or at the filesystem root.
Because a project config is found per file, files in different projects can be checked in one invocation.

A project config can also bring its own rules and words:

```toml
[project]
rules = ["tools/gramblit-rules/*.toml"]   # globs, relative to this file
dictionary = ["tools/words.txt"]
lexicon = ["tools/lexicon.txt"]           # extra lexicon entries
```

In a glob, any `/`-separated part may use `*` and `?`; matches load in lexical order.
A path without wildcards must exist.
`[project]` is an error in the user's `config.toml`.
Output settings (`format`, `color`, `max_suggestions`) come from the project config of the current directory, because one output stream serves every file.

## Precedence

Settings are merged from lowest to highest priority:

1. Built-in defaults and the bundled rules
2. User config: `$CONF/config.toml` and `$CONF/rules.d/`
3. Project config: `.gramblit.toml` and the files it references
4. Environment variables (`GRAMBLIT_*`, see [cli.md](cli.md#environment))
5. Command-line switches
6. Inline directives in the document (below)

Scalars are replaced by the higher level.
The `enable` and `disable` lists are applied in order, level by level, so a later level can switch back what an earlier one set.
Word lists such as the dictionary are combined across every level.

## `config.toml` schema

```toml
[general]
profile = "default"          # minimal | default | strict | <your own>
min_severity = "info"        # error | warning | info
format = "human"             # only used when stdout is a TTY. A pipe still gets gnu unless -o is given.
color = "auto"
max_suggestions = 3

[spelling]
enabled = true
backend = "auto"             # auto | hunspell | aspell | none
lang = "en_US"
dictionaries = ["~/notes/jargon.txt"]   # extra word lists

[input]
default_format = "text"
[input.extensions]
txt = "text"
rst = "text"
mdx = "markdown"
[input.latex]                # names added to the lists in data/latex.toml
text = ["mybold"]            # argument is prose in the sentence
block = ["myheading"]        # argument is prose in a block of its own
break = []                   # starts a block; no argument
reference = ["mycite"]       # becomes one placeholder word
skip = ["mysetup"]           # removed with its arguments
verbatim = ["myverbatim"]    # environment whose contents are removed
math = ["mymath"]            # environment that becomes one placeholder word

[rules]
enable = ["passive-voice"]   # rule ids or categories
disable = ["typography"]

# Per-rule overrides. Any key here overrides the rule's own setting.
[rules.override.long-sentence]
severity = "warning"
params = { max_words = 30 }

[rules.override.oxford-comma]
enabled = true
params = { prefer = "always" }

[rules.override.could-of]
message = "Nope: it's 'could have'."

# Your own profile
[profiles.blog]
extends = "default"
enable = ["wordiness", "cliches"]
disable = ["sentence-capital"]
min_severity = "warning"
```

### Overrides

You can set these keys under `[rules.override.<id>]`: `enabled`, `severity`, `message`, `fixable`, and `params`.
`params` keys are merged one at a time with the rule's defaults.
If a key isn't in the rule's own `params` table, that's a config error, which catches typos.

To override a rule **completely**, put a rule with the same `id` in a rule file that loads later (for example in `$CONF/rules.d/`).
The whole definition is replaced.
If both an override and a replacement apply, the override is applied to the replacement.
A changed `message` is checked against the rule's groups and names when the config loads.
`--test-rules` ignores overrides, since examples are written against the rule's own settings.

## Profiles

A profile is a named set of `enable`/`disable` lists, with optional `min_severity` and `extends`.
Built-in profiles:

| Profile | Behavior |
|---|---|
| `minimal` | The rules `default` turns on in the `grammar` and `typo` categories (`spelling` is a `typo` rule), with `min_severity = "error"`. |
| `default` | Every rule whose definition sets `enabled = true`. |
| `strict` | `default` plus every rule in the `style` and `typography` categories. |

The profile is applied first, and then the `[rules]` enable/disable lists.
A profile's `min_severity` applies unless a level at or above the one that chose the profile sets `min_severity` itself.
A user profile may not use a built-in profile's name.
User profiles may `extends` a built-in profile or another user profile.
A cycle is an error.

## Inline directives

Directives live in the document itself, written in the format's own comment syntax so they never show up in rendered output:

| Format | Syntax |
|---|---|
| markdown, html | `<!-- gramblit-disable passive-voice, wordiness -->` |
| latex | `% gramblit-disable passive-voice` |
| text | A line whose only content is `gramblit: disable passive-voice` |

The commands:

| Directive | Effect |
|---|---|
| `gramblit-disable [IDS]` | Turn rules off from here to the matching `gramblit-enable`, or to the end of the file. With no ids, turns everything off. |
| `gramblit-enable [IDS]` | Turn them back on. With no ids, every rule goes back to the state the config gave it. |
| `gramblit-disable-line [IDS]` | Skip diagnostics that start on the same line as the directive. |
| `gramblit-disable-next-line [IDS]` | Skip diagnostics that start on the next line that isn't blank. |

IDS is a list of rule ids or categories separated by commas or spaces.
Directives can also **enable** a rule that is off by default.
An unknown id produces a warning on stderr, not an error.

In plain text, the directive line is itself removed from the prose before checking, and it ends the paragraph before it.
Plain text spells each command after `gramblit:`, as in `gramblit: disable-next-line a-an`.
A warning about a directive looks like `gramblit: notes.txt:4:1: warning: unknown rule or category "x" in directive`.
