# 0084 · Relate a selected Rust helper to its modeled body

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#multiple-call-dependency-discovery)

## Context and decision

[Wiring inspection](0082-rust-call-wiring.md) checks what the caller passes but relies on the association between a name and a contract. Model-only proofs cannot show that a source implementation computes the modeled return. Comparing arbitrary source trees would exceed the supported grammar.

Use [one selected helper](../rust-helper.md) in a completely validated graph. Preserve the model's own implementation claim and require a separate equality between its result and the translated Rust expression under the same formal precondition. Validate the original contract and implementation in isolation before adding a reserved output and an unapproved claim. Otherwise a malformed original could reference the extra observation and change meaning. Use fresh Z3 queries on both obligations.

Require the exact contract ID as function name. Accept source only through the ordinary restricted translator. Compile just the one function in a private harness with normalized arguments from the interpreter. Record the compiler, flags, harness digest, original source and graph digests, typed contract and implementation identities and all compiled observations. Require compiled confirmation of each conclusive result in a complete pair. A translation disagreement blocks the entire check. Never compile the [straight-line caller](0082-rust-call-wiring.md).

## Scope and compatibility

The `rust_helper` v1 diagnostic has no release authority. A matching faulty reference must fail its own contract check. A correct reference with an incorrect Rust body must fail equality. No conclusion covers the source outside the precondition. This diagnostic assumes the chosen file supplies the intended helper and the original graph is separately protected. The caller's preconditions, linking and execution remain separate. No extension of the executable grammar, change to existing reports or additional dependencies.

## Validation

Run the example, `cargo test --locked -p parallax-cli --test helper --test inspect_calls --test source_evidence` and `cargo test --locked -p parallax-rust --test sources --test guard_replay --test call_wiring`. Check a one-cent source fault, a matching but broken model and source, a changed precondition, undefined model output, an unapproved contract, a reserved-name capture, a conflicting shared helper, unsupported bodies, unavailable tools and an exhausted budget.

[Decision 0085](0085-helper-replay.md) adds independent replay of these checks.

[Decision 0086](0086-helper-methods.md) extends the standalone helper grammar with two total arithmetic methods.
