# 0073 · Explain the comparisons reached by one input

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#restricted-rust)

## Context and decision

[Inspection spans](0041-expression-spans.md) identify every comparison and its enclosing conditions. A single Rust function can contain the same comparison twice or skip a right operand. Looking up the threshold text alone can point to an unrelated site. Instrumenting arbitrary source or compiling an unreviewed rewrite would change the code under inspection.

Add [`inspect-rust --inputs JSON`](../expression-spans.md#inspect-one-assignment). Require the same complete allowlist parse and physical position checks as v2. Validate one assignment with the model interpreter against the declared input signature and a private output. Traverse the translated conditional expressions in source order. Count all static sites while recording comparison results only on the selected path. Match every threshold to its recorded input, operator and value. Compare the selected literal, parameter or widened scale result to the ordinary interpreter. Reject disagreement. Reject duplicate JSON names, even escaped aliases.

## Compatibility and limits

This optional v3 inspection includes all v2 fields and a single point. Preserve v1 without flags and v2 with `--spans` alone. The same source grammar and resource limits apply. No provider, compiler, solver, file mutation, new dependency or proof authority. It checks a translation on one input without claiming that generated machine instructions evaluate any particular branch. Use the compiled replay for source observations. Keep any real witness data private.

## Validation

Run `cargo test --locked -p parallax-cli --test inspection_inputs --test agents` and `cargo test --locked -p parallax-rust --test inspection_point --test inspection_spans --test branch_differential --test predicate_differential --test chained_guards`. Check repeated comparisons, all six operators, lazy chains, local factors, zero and maximum amounts, input naming collisions, duplicate and malformed assignments and an edited threshold using a compiled witness. Compare the numbered paths against the compiled probe on 72 input combinations.
