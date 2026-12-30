# 0115 · Resolve private methods within closed wrappers

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#restricted-rust)

## Context and decision

A private helper extraction should permit the same [debit comparison](../fallible-rust.md#follow-private-helpers) and preserve the public contract. Keep one public entry first. Collect signatures and bodies from the same inherent implementation before resolving direct tail calls. Bind every wrapper parameter by position in the caller's environment. This supports forward references and repeated sites in distinct arms without relying on method declaration order.

## Boundaries and migration

Reject unused bodies because they have no checked expansion. Require a consuming receiver and distinct owned wrapper arguments to exclude aliasing and automatic reference dispatch. Check all branches. Limit helper declarations to eight and expansions to 32 per unit so a branching call graph cannot produce an unbounded tree. The condition and model budgets still apply. No helper source is generated for compilation. The native observation uses the accepted unit directly.

Emit fallible_rust v2 with both ordered call sequences when needed. Keep [0113](0113-fallible-rust.md) v1 for single-method units. The [Git envelope](0114-fallible-revisions.md) recognizes either nested version and the source auditor independently derives the required version. No dependencies or public approval changes.

## Validation

Run the guide, the Rust library fallible tests, CLI fallible tests and Git fallible tests. Require actual compiled agreement on reordered receivers. Reject stale call metadata, version downgrades, unreachable helpers, recursion and unchecked operations. Replay a v1 report captured before the change.
