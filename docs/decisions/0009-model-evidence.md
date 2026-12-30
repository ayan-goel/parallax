# 0009 · Prove a checked model before translating source

**Accepted · 2026-12-29** · [Specification](../../SPEC.md#model-version-1)

[Decision 0069](0069-cross-claim.md) checks assignments against all proofs within one model report.

## Decision

Use separate JSON v1 files for a reviewed manifest and a candidate calculation. Keep domain, reference formulas, applicability and approval in the manifest. Expose only typed output bindings to its assertions. A candidate may change the result but cannot redefine who qualifies for a discount.

Compile both to one typed, acyclic program. Encode each calculation as an integer or Boolean value and a validity bit. Check feasibility before looking for a violation. Replay every satisfying assignment with checked Rust operations, including feasibility samples. Keep queries and results together in a [v1 report](../model-format.md#evidence).

## Alternatives and costs

Sampling misses isolated boundary errors. Native bit-vector wraparound would change the requested checked semantics. Integer range constraints at every operation keep overflows visible while allowing constant multiplication and floor division. Dynamic multiplication and loops need a separate design. Two independent Z3 processes per proven requirement cost startup time but prevent assertions leaking across checks.

Model evidence trusts the specification, type checker, lowering, encoder and solver. Replay also trusts the interpreter and shares the lowering step. Independent certificates and source correspondence remain open. Approval flags record a review decision in the synthetic example. They carry no authentication.

## Migration and validation

This introduces the first financial artifact version. Reject malformed, unknown and incompatible forms. No previous artifact is promoted. Run `cargo test --locked -p parallax-engine` with Z3. Require proofs for the correct example, replayed violations for each faulty variant, incomplete outcomes for vacuous and undefined regions, and acceptance of an equivalent rewrite.
