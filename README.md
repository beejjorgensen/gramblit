# Gramblit: CLI grammar checker

***This marginally works, so use it at your own risk. It finds quite a few things, but will miss quite a bit, as well.***

*It's just an LLM coding experiment. Lots of bad grammar is still making it past the checker!*

Maybe it will be better one day. Need to keep working on it.

Development directed by Brian "Beej" Hall <beej@beej.us>; coded by Claude. See `LICENSE.md` for indemnification details.

This README is for humans. The authoritative specification lives in [docs/](docs/README.md); if this file and the docs disagree, the docs win.

## Accuracy

For each fix-up pass, I have it generate 100 bad grammar examples, run against them, and try to efficiently fix the code. Since there are so few each pass and they're random, this data is pretty noisy.

| Run | False negatives | False Positives |
|:---:|----------------:|----------------:|
|  1  |             39% |              1% |
|  2  |             23% |              0% |
|  3  |             37% |              1% |
|  4  |             53% |              1% |
|  5  |             22% |              1% |
|  6  |             21% |              0% |

I'll keep running them to see if we're realizing any general gain in accuracy.

## Contents

* [Quick start](#quick-start)
* [Devcontainer](#devcontainer)

## Quick start

A tour of the common commands, not the full story.
For every switch, see [docs/cli.md](docs/cli.md); for config files, [docs/config.md](docs/config.md).

### Build and install

You need a Rust toolchain (edition 2024).
Spell checking also needs `hunspell` (or `aspell`) and an English dictionary, for example `apt install hunspell hunspell-en-us`.
Without one, Gramblit prints a warning and checks everything else.

```
cargo build --release                       # binary at target/release/gramblit
cargo install --path crates/gramblit        # or put it on your PATH
```

### Check some text

```
$ gramblit essay.txt
essay.txt:1:8: error: Use "an" before "apple". [a-an]
essay.txt:1:19: error: "could of" should be "could have". [could-of]
```

* Files ending in `.md`, `.tex`, and `.html` are read as Markdown, LaTeX, and HTML, so code, math, and tags aren't checked.
* With no files, or `-`, it reads stdin.
* The exit status is 0 when nothing was found, 1 when something was, and 2 on an error.

### Change the output

```
gramblit -o human essay.txt     # source lines with underlines (the default on a terminal)
gramblit -o jsonl essay.txt     # one JSON record per diagnostic, for scripts
gramblit -q essay.txt           # no output; just the exit status
```

### Fix things automatically

```
gramblit --diff essay.txt | patch -p1      # review, then apply
gramblit --write essay.txt                 # or edit in place
```

Only safe fixes are applied; spelling suggestions never are.

### Choose rules

```
gramblit --list-rules                      # every rule, and whether it's on
gramblit --explain long-sentence           # what a rule does, with examples
gramblit -p strict essay.txt               # add the style and typography rules
gramblit -d style -e passive-voice essay.txt
gramblit --no-spell essay.txt
```

In a document, `<!-- gramblit-disable-next-line a-an -->` (Markdown, HTML), `% gramblit-disable a-an` (LaTeX), or a line `gramblit: disable a-an` (plain text) turns rules off where you need to.

### Configure

Put settings in `~/.config/gramblit/config.toml`, or in `.gramblit.toml` at the top of a project:

```toml
[general]
profile = "strict"

[rules]
disable = ["smart-quotes"]

[rules.override.long-sentence]
params = { max_words = 30 }
```

Add words your spell checker doesn't know, one per line, to `~/.config/gramblit/dictionary.txt`.
`gramblit --print-config` shows the settings in effect and where each came from.

## Devcontainer

Includes Claude.
VS Code should be able to figure it out.

Starting the container:

```
devcontainer up --workspace-folder .
```

Force image rebuild:

```
devcontainer up --remove-existing-container --workspace-folder . --build-no-cache
```

Running Claude:

```
devcontainer exec --workspace-folder . claude
```
