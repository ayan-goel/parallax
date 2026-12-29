# 0015 · Compare a restricted Rust pair

**Accepted · 2026-12-29** · [Specification](../../SPEC.md#restricted-rust)

## Decision

Extending the workspace in [0011](0011-parallax.md), keep parsing and compilation separate from the model engine in [parallax-rust](../../crates/parallax-rust/). Each revision supplies one independent function with the same interface. The manifest owns the shared domain, change region and claims. Map the first output to the baseline and the second to the candidate. The compiler harness isolates them in separate modules.

A compiler-level frontend could support broader programs but would add a dependency on compiler internals. Use a narrow, fully consumed grammar via `syn` and `proc-macro2` instead. Reject anything outside the grammar. Z3 checks the translation. A temporary harness built from the accepted token streams replays the interpreted inputs using the local Rust toolchain. This adds evidence about specific assignments. Translation correctness and the local compiler remain trusted.

## Language and execution boundary

Accept a single `pub fn` with 1–16 Boolean or u64 parameters in manifest order and a u64 return. Argument names must match, with an optional leading underscore. Both function names must match. The source limit is 16 KiB per file with at most 16 levels of delimiter nesting. Use plain ASCII code and ordinary line comments. Decimal literals may contain separators and must fit u64.

The body can return a literal, a conditional choosing two literals, or `((u128::from(input) * factor) / divisor) as u64`. The factor is a literal or the sole local initialized by a conditional. A condition is a Boolean input, optionally followed by `&&` and a u64 input tested against a constant with `>` or `>=`. Lower short-circuiting to a lazy conditional. Both possible factors must be at most the positive divisor. This proves the product fits u128 and the Rust cast cannot truncate. The only eager local is total. Reject other arithmetic, effects, imports, attributes, macros, extra items, loops, calls and shadowing. Unsupported syntax reports the side and location when available.

Compilation uses Rust 2021, overflow checks enabled, optimization level zero and a private temporary directory. Compiler probes and execution have five-second deadlines each. Compilation has a 30-second deadline. The harness contains only accepted tokens and concrete normalized argument values. This is a local trusted-toolchain workflow. It provides no general sandbox for submitted Rust projects.

## Evidence and migration

`compare` emits `restricted_rust` v1. Record source hashes, function spans, frontend version, generated model, nested fresh model evidence, compiler version and flags, harness digest and paired observations. Each proven claim needs compiled feasibility confirmation. Each refutation needs a matching compiled violation. A disagreement or compiler failure invalidates the source verdict even if the nested model passed. Use `--baseline-spec` to review the manifest first. A blocked review returns its own report.

`replay` emits `compiled_point` v1 for one assignment without invoking Z3. Existing model commands and formats stay compatible. Source proof reuse is deferred.

## Validation

Run the [fee example](../fees.md#milestone-3--restricted-rust-comparison) with correct, equivalent, threshold and unsupported variants. Check every clause at maximum values and 90 boundary combinations plus 2,048 seeded assignments per candidate. Run the [capacity fixture](../../examples/capacity/) using the same code path. A missing compiler must block source approval.
