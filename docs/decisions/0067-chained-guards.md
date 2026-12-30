# 0067 · Verify bounded chains of Rust comparisons

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#restricted-rust)

## Context and decision

The [previous grammar](0057-rust-guards.md) required separate branches to express an enterprise test, volume threshold and minimum whole-cent fee. Rewriting a source under review can introduce a different boundary. Accept the [original chain](../../examples/fees/chained.rs) directly.

Permit one to four terms in a return condition or a conditional factor. The first term is a Boolean parameter, its single negation or an unsigned comparison. Every later term must be an unsigned parameter compared with an unsuffixed decimal u64 literal. Use the same operator between every term, either `&&` throughout or `||` throughout. Keep all six comparison operators. Reject mixed chains until precedence and grouping have their own validation.

Fold the chain from the left. Evaluate each next term under a conditional on the complete prefix. Strict model operators would not capture short-circuit evaluation. Preserve all threshold locations in source order and the guard on each right operand. Four terms allow an eligibility flag plus three numeric checks while bounding the extra conditional depth independently of the eight return branches. This choice does not increase the delimiter, file, model or branch limits. Reject unsupported expressions even after a term that always short-circuits.

## Compatibility

Use frontend `0.1.0+chains.1` with the existing v1 source report and inspection v1/v2. [Source replay](0038-source-replay.md) selects the original narrower grammar for `0.1.0+guards.1` and `0.1.0+branches.1` reports. Unknown versions fail. Both files must meet the selected grammar. The existing history settings comparison distinguishes all three frontends. No other format, dependency or approval changes.

## Validation

Run `cargo test --locked -p parallax-rust` and [the fee example](../fees.md#three-conditions-in-one-guard). Compare three compiled functions against the translation on 132 boundary combinations and 2,048 generated assignments with seed 20261230. Cover numeric and flag prefixes, conjunction, disjunction, conditional factors and multiple returns. Confirm each physical operator, the complete prefix on the third operand, an exact 40-cent failure on compiled functions and rejection of historical version substitutions. Retain differential probes for truncation, eager failures, dead code and partial right operands.
