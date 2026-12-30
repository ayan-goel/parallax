# 0082 · Compare a straight-line Rust caller with explicit typed wiring

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#multiple-call-dependency-discovery)

[Decision 0083](0083-committed-callers.md) checks both committed Rust callers during module discovery.

## Context and decision

[Graph discovery](0032-discovery.md) requires explicit typed edges. A reviewer can accidentally describe a different caller. Checking unordered edges cannot detect an argument swap. A single call name cannot distinguish repeated uses of one helper. Full crate resolution would require a compiler frontend and trusted build configuration.

Add [offline caller inspection](../rust-calls.md). Project one direct return and the ordered contract inputs and results from a fully validated graph. Separately parse one complete caller using a small straight-line grammar. Require ordered matching inputs and direct calls to exact contract IDs. Only inputs and earlier local results can be arguments. Resolve a direct tail call to the graph's declared return site and explicitly mark the inferred site name. Reject collisions. Record each helper's source position, input order and unique producer edges. Expose added, missing, retargeted and rewired sites and a changed return separately. Unknown names, invalid graphs and unsupported syntax cannot yield partial matches.

## Scope and compatibility

Use the same lexical and nesting bounds as the [restricted Rust adapter](0015-restricted-rust.md). Never pass this grammar to compiler replay. Limit the interface to 1–16 explicit inputs and 1–16 calls, one output and one direct return binding. No new dependencies, changes to older evidence formats, or widening of the executable grammar. New JSON target `rust_call_inspection` v1.

A successful match is structural and has no release authority. The diagnostic trusts the association of an identifier with a contract. It cannot verify actual Rust helper definitions, aliases, imports, overloaded behavior or side effects. It does not scan repositories and never skips a proof. Keep the complete graph check separate.

## Validation

Run the walkthrough, `cargo test --locked -p parallax-cli --test inspect_calls --test assembly --test discover` and `cargo test --locked -p parallax-rust --test call_wiring`. Check a diamond, independent reordering, a repeated helper, a swapped argument list, changed return, extra and missing sites, direct tail calls, invalid types, syntax, oversize inputs and cycles. Compile the fixed test caller with instrumented local helpers and compare its arguments and return on seven boundaries plus 2,048 generated payments with seed 20261230. These measurements do not cover other source files.
