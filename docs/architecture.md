# Architecture

This document covers the internal structure, to the extent that it affects behavior or the ability to grow.
Its main job is to make sure an editor integration (an LSP server or editor plugin) can be added later **without** rewriting the core.

## Crate layout

A Cargo workspace:

```
Cargo.toml                 workspace; shared deps in [workspace.dependencies]
crates/
  gramblit-core/           library: everything except process I/O and argument parsing
    src/
      lib.rs               re-exports only (Checker, Diagnostic, LocatedDiagnostic, Lexicon, DataError, SpellChecker, apply_fixes)
      checker.rs           Checker::new / check: wires the stages together
      diagnostic.rs        Diagnostic, LocatedDiagnostic, Span, Suggestion, Severity, Category; sort + dedup
      error.rs             DataError: file:line:col errors in data files
      lines.rs             LineIndex: byte offset → line and column
      config/              no file I/O
        mod.rs             Settings (one layer), ResolvedConfig (the layers, in order)
        schema.rs  parse.rs  config.toml format and parsing into Settings
        select.rs          profiles, enable/disable steps, overrides → which rules run
      directives.rs        inline disable/enable parsing + region pass
      fix.rs               apply_fixes
      spell.rs             SpellChecker trait, Misspelling, word filtering
      markup/              one file per markup filter
        mod.rs             Prose, OffsetMap, filter dispatch
        text.rs  markdown.rs  latex.rs  html.rs
      text/                paragraph/sentence split, tokenizer
        mod.rs  sentence.rs  token.rs
      lexicon/             load, lookup, suffix guessing, tagging, disambiguation
        mod.rs  load.rs  guess.rs  tag.rs  disambig.rs
      rules/               rule data model and engine
        mod.rs             RuleSet, RuleInfo, compiled rule types
        schema.rs          TOML schema types
        load.rs            RuleSetBuilder: parse files, replace by id
        compile.rs         validate and compile one rule and its variants
        pattern/           token-pattern language: mod.rs (types), compile.rs, matcher.rs
        phrases.rs  regex.rs
        template.rs        message/suggestion placeholders and transforms
        run.rs             matches → diagnostics
        examples.rs        --test-rules runner
        builtin/           one file per builtin; mod.rs is the name → fn registry
          mod.rs  sentence_length.rs  oxford_comma.rs  spelling.rs
    tests/                 per-stage integration tests; fake SpellChecker in tests/common/
  gramblit/                binary: CLI, config discovery, file I/O, formatters, spell process
    src/
      main.rs              thin: parse args, call run(), map result to exit code
      cli.rs               clap definitions, and the command line as a config layer
      run.rs               orchestration: discover config, read inputs, check, print
      config_discovery.rs  $CONF and .gramblit.toml search, globs, GRAMBLIT_* variables
      setup.rs             builds one Checker per project config from every source
      print_config.rs      --print-config
      introspect.rs        --list-rules and --explain
      input.rs             reading inputs; choosing each one's format
      fixing.rs            --diff and --write
      stats.rs             --stats
      spell_process.rs     hunspell/aspell child-process SpellChecker
      output/              one file per formatter
        mod.rs  human.rs  gnu.rs  json.rs  jsonl.rs  diff.rs
    tests/
      cli.rs               end to end: exit codes, stdin, switches
      config.rs            end to end: config files, discovery, --check-config, --print-config
      spelling.rs          end to end against a fake hunspell script
      fixing.rs            end to end: --diff through patch -p1, --write
      golden.rs            runs every case in golden/
      golden/              <name>.{txt,md,tex,html} + expected <name>.jsonl
  (gramblit-lsp/)          future: LSP server reusing gramblit-core
data/
  latex.toml               LaTeX text commands (language-neutral)
  en/
    rules/<category>.toml  one file per category: grammar.toml, typo.toml, …
    rules/disambiguation.toml  bundled [[disambiguate]] tables, loaded first
    lexicon.txt  abbreviations.txt  guess.toml
tools/                     lexicon generation scripts (not run during a build)
```

`gramblit-core` never touches the filesystem, environment, stdout, or child processes.
It works on strings and config values only.
The one outside dependency it has is the `SpellChecker` trait, which callers implement.

The file names above are the starting layout, not a fixed list.
New files follow the same split.

## Code organization

These rules keep each change small and local, so a reader (human or agent) can understand or change one thing by opening one short file.

* **One concern per file, kept under about 400 lines.** When a file grows past that, split it along its natural seam (for example `rules/pattern.rs` → `rules/pattern/{parse,matcher}.rs`).
* **The module tree follows the pipeline.** Each stage directory exposes a small API from its `mod.rs`.
  Other stages use only that API, never the stage's internals.
  Items are `pub(crate)` by default.
  Only the core API above is `pub`.
* **`lib.rs` and `mod.rs` hold declarations, shared types, and re-exports, not long logic.** Reading one shows the whole surface of its module.
* **Extension is one new file plus one registry line.** A builtin goes in `rules/builtin/`, a formatter in `output/`, a markup filter in `markup/`.
  Nothing else should need to change.
* **Unit tests stay inline** (`#[cfg(test)] mod tests`) and short.
  Large inputs go in `tests/` fixtures or golden files, not in long Rust string literals.
* **Rule data is split by category.** No single huge rule file.
  Each rule file holds its rules together with their examples.
* **No large data in `src/`.** Bundled data stays under `data/`.
  Each data file is pulled in with `include_str!` from exactly one place.

## Pipeline

```
source text
  │  markup filter (text | markdown | latex | html)
  ▼
prose + offset map  ──► inline directives extracted here
  │  paragraph & sentence split
  ▼
sentences
  │  tokenize ─► lexicon lookup / suffix guessing ─► disambiguation rules
  ▼
tagged tokens
  │  rule engine (pattern / phrases / regex / builtin)   spelling (SpellChecker)
  ▼                                                      ▼
raw diagnostics (prose offsets)  ◄────────────────────────┘
  │  map spans to source offsets, apply directives, severity filter
  ▼
sorted, deduplicated Vec<Diagnostic>
  │  (binary only) formatter: human | gnu | json | jsonl | diff
  ▼
stdout
```

### Markup filters

Each filter produces one **prose** string for the document, plus:

* an offset map from prose offsets back to source offsets,
* the prose offsets where blocks (paragraphs, headings, list items, …) start, and
* the directive comments it found.

The prose is built from pieces copied from the source, which map byte for byte, and replaced pieces (decoded entities and separators the filter inserts), which map as a unit.
Every filter skips a leading BOM.

| Format | Kept as prose | Removed |
|---|---|---|
| text | everything | directive lines |
| markdown | paragraphs, headings, list items, emphasis text, link *text*, image alt text, table cells | code blocks, inline code, link/image targets, raw HTML (except its comments, read for directives), front matter (`---` YAML / `+++` TOML) |
| latex | body text, arguments of text commands (`\emph`, `\textbf`, `\section`, `\caption`, `\footnote`, `\item`, …) | preamble, command names, math (`$…$`, `\[…\]`, `\(…\)`, math environments), `verbatim`/`lstlisting`/`minted`, `\cite`/`\ref`/`\label`/`\url` arguments, comments (read for directives) |
| html | text content; `alt` and `title` attributes | tags, `<script>`, `<style>`, `<code>`, `<pre>`, comments (read for directives) |

Entities and escapes (`&amp;`, `\%`, `~`) are decoded in the prose.
The offset map still points at the original bytes, so a diagnostic covering a decoded entity marks the whole entity.

Inline pieces that are removed from the middle of a sentence (inline code, inline math, citations and references, `<code>`) leave a placeholder character, U+FFFC, which the tokenizer reads as one opaque token.
So "Run `ls` now." stays one sentence of three tokens, without a double space, and a placeholder at the start of a sentence counts as its first word.

List items and table cells (`<li>`, `<td>`, `<th>`, `<dt>`, `<dd>`, `\item`) are *fragment* blocks.
The first sentence of a fragment has no sentence start, so `sentence-capital` doesn't flag a lowercase list item.

The HTML filter is a small hand-written tag stripper, because it needs exact source offsets.
It decodes numeric references and a common set of named ones.

The LaTeX command lists are data (`data/latex.toml`), and users can extend them through `[input.latex]` in config (see [config.md](config.md#configtoml-schema)).
The filter checks only the text between `\begin{document}` and `\end{document}`, or the whole file if there's no `\begin{document}`.

## Public core API (sketch)

```rust
pub struct Checker { /* compiled rules, lexicon, config */ }

impl Checker {
    pub fn new(cfg: &ResolvedConfig, rules: RuleSet, lexicon: Lexicon) -> Result<Self, Error>;
    pub fn check(&self, src: &str, fmt: InputFormat,
                 spell: Option<&mut dyn SpellChecker>) -> Vec<Diagnostic>;
    pub fn rules(&self) -> impl Iterator<Item = &RuleInfo>;
}

pub trait SpellChecker {
    /// Misspelled words in `line`, as (char offset, len, suggestions).
    fn check_line(&mut self, line: &str) -> Result<Vec<Misspelling>, Error>;
}

pub fn apply_fixes(src: &str, diags: &[Diagnostic]) -> String;
```

`Diagnostic` holds byte offsets only.
`Diagnostic::locate(file, src, &LineIndex)` adds the file, line and column, and matched text, giving a `LocatedDiagnostic`.
`LocatedDiagnostic` derives `Serialize` and *is* the JSON schema described in [output.md](output.md).
Formatters are written against it alone.

## Editor-integration constraints

These are requirements for v1, even though v1 has no editor support:

1. **Spans are byte offsets into the original buffer.** Line and column (in Unicode scalars, or UTF-16 for LSP) are computed from the offsets at the output stage, never stored as the main form.
2. **Determinism.** The same input, config, and rules give the same diagnostics in the same order.
   Nothing depends on time or random state.
   HashMaps are never iterated when building output.
3. **Compile once, check many times.** `Checker::new` does all parsing and regex compilation, and `check` is cheap and `&self`.
   An LSP server builds one `Checker` per workspace config.
4. **Paragraph independence.** No rule looks past its paragraph.
   Directive state (disable/enable regions) is the only thing that crosses paragraphs, and it's computed in a separate quick pass.
   That makes it possible to re-check only the paragraphs that changed later on.
5. **Suggestions are edits.** Every suggestion is a `(span, replacement)` pair, which turns into an LSP `TextEdit` / code action without any conversion.
6. **A long-lived spell backend.** It's a trait object owned by the caller.
   The CLI starts one process per run, and an LSP server can keep one process alive.
7. **Config that knows about paths.** Project config is found from the path of the document (`--stdin-filename` in the CLI, the document URI in LSP), not from the current working directory.
8. **Using it without an LSP.** `gramblit -o jsonl --stdin-filename FILE -` with the buffer on stdin already gives editors (ALE, nvim linters, flycheck, VS Code task matchers) everything they need.
   `-o gnu` covers vim quickfix and emacs compile-mode.

## Performance targets

* Startup with the bundled rules and lexicon: under 50 ms.
  The lexicon is embedded with `include_str!` and parsed into a hash map when the `Checker` is built.
  If that turns out to be too slow, it can be pre-built into an `fst`.
* Throughput: at least 1 MB of prose per second, not counting spelling.

## Dependency policy

* Licenses must be MIT, Apache-2.0, BSD, Zlib, Unicode, or public domain.
  Enforced with `cargo deny`.
* Building or running must never touch the network.
  Data files are embedded with `include_str!`.
  The lexicon generator in `tools/` is a development tool, and its output is committed.
* No grammar-checker crates.
  Expected crates: `clap`, `serde`, `toml`, `serde_json`, `regex`, `pulldown-cmark` (it reports source offsets), `html5ever` (or a small hand-written tag stripper if offset tracking proves awkward), `unicode-segmentation`, `similar` (for diffs), and `is-terminal`.
  The LaTeX filter is written by hand.

## Testing

* Unit tests per stage (filters, tokenizer, tagger, matcher).
* `--test-rules` runs the examples embedded in every rule.
  CI fails if a bundled rule has no examples or any example fails.
* Golden tests: `crates/gramblit/tests/golden/<name>.{txt,md,tex,html}` alongside expected `.jsonl` output, run with spelling off.
* Spelling integration tests use a fake `SpellChecker`.
  One optional test runs against a real hunspell when it's installed.
* A catalog test checks that the rule ids in the tables of [rule-catalog.md](rule-catalog.md) are exactly the bundled rule ids.
