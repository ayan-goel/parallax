# 0106 · Explain unsupported Rust items at the source boundary

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#restricted-rust)

## Context and decision

The restricted frontend reported only an expected visibility token on a trait or implementation block. That message could suggest a visibility change was enough to establish standalone semantics. Explain why those items cannot be inspected. Identify unsupported receivers, parameter types, return wrappers and extra items at the token where parsing stops. Retain the original line and column.

Do not silently choose a method, discard its receiver, reinterpret a custom type as an integer or remove a fallible return. A full implementation would need separate semantics for each. No unsupported item may produce a partial inspection, a compiled harness or a proof.

## Compatibility and validation

Only rejection messages and CLI help change. All existing grammars, source limits, formats, accepted functions and exit codes remain the same. Run `cargo test --locked -p parallax-cli --test rust_shape --test inspection_inputs --test helper` and `cargo test --locked -p parallax-rust --lib parse::`. Test static, span and point modes without a solver or compiler, and retain the historical grammar and compiled comparison regressions.
