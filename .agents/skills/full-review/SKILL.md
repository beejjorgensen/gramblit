---
name: full-review
description: Review code, tests, and docs (correctness, test quality, doc consistency). Run only when the user explicitly asks for a full review; never start it on your own.
disable-model-invocation: true
---

# Full review

Three independent reviews (code, tests, docs) in one report.
Run this only when the user asks for it.

## Scope

* Default: the branch's changes against `main`, plus uncommitted work (`git diff main...HEAD`, `git status`, `git diff`).
* `all`: the whole repository.
* Paths: only those paths.
* `code`, `tests`, or `docs`: only that part.

## Ground truth

Read `AGENTS.md`, then the "Where to look" table in `docs/README.md`.
Open only the docs for the areas in scope.
The spec wins unless it's clearly wrong; then flag the spec instead.

## The bar for a finding

* Report only what has a concrete consequence: a bug, a spec violation, a likely regression, or a real maintenance cost.
  Say what the consequence is.
* Good enough stays as it is.
  No refactors for taste.
  No new abstractions, traits, generics, or options "for later".
  No renames that only change style.
* Propose the smallest fix that solves the problem.
  If the fix costs more than the problem, drop the finding.
* Severity: `must-fix`, `should-fix`, or `nit`.
  At most five nits in the whole report.

## 1. Mechanical checks first

Run these and report failures.
Don't repeat in the review what they already report.

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo run -- --test-rules
cargo deny check
```

## 2. Code

Project-specific checks first:

* Behavior matches the spec section for that area.
* Spans are byte offsets into the original buffer; line and column are computed only at output.
* Determinism: no HashMap iteration feeding output, and sort keys are total.
* `gramblit-core` does no I/O (filesystem, environment, stdout, processes).
* `Checker::check` does no parsing or regex compiling.
* No rule looks past its paragraph.
* Exit codes and stdout/stderr use follow `docs/cli.md`.
* No panics or `unwrap` on user input, files, or config.
* String slicing stays on UTF-8 character boundaries.
* Overlapping fixes are handled as `docs/cli.md` says.
* Code organization: file size, `pub(crate)` by default, thin `lib.rs`/`mod.rs` (`docs/architecture.md#code-organization`).
* Dependency policy (`docs/architecture.md#dependency-policy`).

Then the general checks: correctness, error handling, missed edge cases, and duplicated logic.

## 3. Tests

* **Coverage:** every spec behavior touched by the scope has a test.
  List untested behaviors by spec section.
  Edge cases to look for: empty input, BOM, CRLF, non-ASCII text, multi-line spans, overlapping diagnostics, stdin versus files.
* **Dead:** `#[ignore]` without a reason, commented-out tests, tests of removed code, unused fixtures or golden files.
* **Redundant:** several tests of the same path with no new inputs; unit tests that exactly repeat a golden test.
* **Ineffectual:** no assertions; only `is_ok()` where the value matters; expected values copied from the code's own output without checking them; golden files regenerated without review; a fake `SpellChecker` that hides the behavior under test.
* **Incomplete:** happy path only; a `fixable` rule without a `fix` example; a `bad` example without a `good` near-miss; output formats missing from the golden tests.
* If `cargo llvm-cov` is installed, use it to back up coverage claims.
  Don't install it.

## 4. Docs

* Code and spec agree.
  For drift, say which side looks right.
* Behavior changes are in the spec, and spec changes have an entry in `docs/decisions/` and a row in its index.
* `docs/status.md` is current.
* One fact, one place; other places link to it.
* Links and anchors resolve.
* Each doc is under about 300 lines and has one audience.
* The "Where to look" table covers every module.
* One sentence per line.
* Concise: cut repetition and filler, but don't rewrite prose that works.

## Output

One report with sections **Code**, **Tests**, and **Docs**.
Each finding is one entry: `path:line` — severity — problem — consequence — smallest fix.
End with a verdict of one to three lines and a short "Checked and fine" list, so the reader knows what was covered.

Don't change anything.
Offer to apply the findings the user picks.

If your tool can run sub-agents in parallel, give each part its own sub-agent and merge their reports.
Otherwise run the parts in order.
