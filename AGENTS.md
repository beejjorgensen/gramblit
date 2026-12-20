# Agent guide

Instructions for coding agents (and humans) working on Gramblit, a Rust CLI grammar checker.

## Read first, but only what you need

* The spec is in [docs/](docs/README.md) and is authoritative.
  Read `docs/README.md`, then open only the docs that its "Where to look" table names for your area.
* [docs/status.md](docs/status.md) says what's built and what's next.
* [docs/decisions/](docs/decisions/README.md) explains spec changes made during implementation, one file per area.
  Before changing an area, read its file; the README says which.

## Code

* Follow [architecture.md § Code organization](docs/architecture.md#code-organization) and the module layout above it.
* Follow the dependency policy in [architecture.md](docs/architecture.md#dependency-policy): no network, no grammar-checker crates, permissive licenses only.
* Before finishing, run `tools/check.sh`.
  It runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `cargo run -- --test-rules`, and `cargo deny check`.

## Skills

Step-by-step procedures live in `.agents/skills/` (also at `.claude/skills/`).
If your tool doesn't load skills, open the `SKILL.md` and follow it.

* [add-rule](.agents/skills/add-rule/SKILL.md): add or change a bundled rule.
* [auto-fix](.agents/skills/auto-fix/SKILL.md): generate 100 bad sentences, check them, and fix the misses and false positives, favoring the more common error.
  Run it only when the user asks.
* [full-review](.agents/skills/full-review/SKILL.md): code, test, and doc review.
  Run it only when the user asks.

## Keeping the docs right

* When code and spec disagree, decide which is right and fix the other in the same change.
  If the spec changes, add an entry to the area's file in `docs/decisions/` and a row to its index.
* Update `docs/status.md` when a milestone or to-do changes.
* One fact, one place.
  Link to it instead of copying it.
* Headings are link targets.
  If you rename one, fix every link to it (`grep -rn '#old-anchor' docs AGENTS.md`).
* Keep each doc under about 300 lines and about one audience or module.
  Split along headings when it grows, and update the `docs/README.md` tables.
* Write one sentence per line in Markdown prose.
  Don't hard-wrap.
