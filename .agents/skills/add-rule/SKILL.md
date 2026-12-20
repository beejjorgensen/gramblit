---
name: add-rule
description: Add or change a bundled grammar/style rule in data/en/rules/. Use when asked to add a rule, fix a rule's false positives, or tune a bundled rule.
---

# Add or change a bundled rule

1. Look in [rule-catalog.md](../../../docs/rule-catalog.md) for an existing rule that covers it.
   Extend that rule rather than adding a near-duplicate.
   Read [decisions/rules.md](../../../docs/decisions/rules.md), and [decisions/engine.md](../../../docs/decisions/engine.md) if you'll touch a pattern key or the tagger, so you refine earlier choices instead of undoing them.
2. Pick the simplest matcher that works, in this order: `phrases`, `pattern`, `regex`, `builtin` ([rules.md § Matchers](../../../docs/rules.md#matchers)).
   Read only that matcher's section, plus [rules.md § Rule fields](../../../docs/rules.md#rule-fields).
   For `pattern`, also read [rule-patterns.md § Token patterns](../../../docs/rule-patterns.md#token-patterns).
3. Put the rule in `data/en/rules/<category>.toml`, keeping the file's existing order.
4. Examples: at least one `bad` and one `good` near-miss.
   Add `fix` when the rule is `fixable`.
   Add a `good` example for every false positive you know of.
5. Make it default-off if false positives are likely.
   Mark it `fixable` only if the fix is always safe ([rule-catalog.md § Adding](../../../docs/rule-catalog.md#adding-to-this-catalog)).
6. Add or update its row in `docs/rule-catalog.md`.
7. Run `cargo run -- --test-rules` and `cargo test` (a test checks that the catalog and the bundled ids match).
   Then read the output of `cargo run -- --explain <id>`.
8. If the pattern language can't express the rule cleanly, don't work around it.
   Stop and propose a spec change, recorded in `docs/decisions/engine.md`.
