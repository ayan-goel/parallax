# 0107 · Translate a pinned module without widening executable Rust

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#restricted-rust)

## Context and decision

The [ordinary source gate](0106-rust-input-diagnostics.md) excludes implementation blocks, receivers, custom types and fallible results. Extracting a bare function would lose trait and type context. Raising the executable source cap would let unrelated items reach the compiler.

Use a [separate diagnostic](../module-profiles.md) for a closed snapshot. Check a fixed inventory of ten file digests before parsing. Resolve unique inherent and trait implementations and their associated output from the full syntax tree. Inspect the wrapper, constructor, field access, method signatures and direct success expressions. Record original method line ranges. Use the existing model checker on the symbolic payload and explicit success flags. The native harness is a separate opt-in build against the original libraries. No project source enters a Parallax compiler harness.

## Scope and compatibility

An independent reviewer checked the three revision 1 identity requirements against the unchanged constructor, accessor and trait methods. The i64 bit-pattern representation is bijective for equality. No arithmetic, custom ordering, unrecognized return arm or type substitution is permitted. The 56,732-byte type module is data. Trust the pinned source selection, reviewed build context, unmodified external libraries and standard prelude meanings. File digests cannot authenticate a binary or prove full-crate name resolution.

A new upstream snapshot needs fresh translation review. Pinning is conservative and rules out automatic reuse across arbitrary module edits. Quote 1.0.45, already in the lockfile, is now a direct dependency for token inspection. The historical grammar, compiler boundary, approval policy and proof formats are unchanged.

## Validation

Run the guide, `cargo test --locked -p parallax-rust --lib modules::identity` and `cargo test --locked -p parallax-cli --test module`. Reject changed wrapper widths, ambiguous methods, substituted arguments, extra statements, wrong result arms and unreviewed source bytes. Reproduce all six queries and ensure an altered native observation and zero query budget cannot pass.
