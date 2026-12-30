# 0086 · Total arithmetic in graph helpers

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#restricted-rust)

## Context and decision

The synthetic split needs a reserve rounded up to a cent and a total of two shares. The contract bounds make ordinary addition safe on admitted inputs, but permitting partial Rust expressions would leave the compiler harness dependent on the contract. Instead accept two total whole-body forms in [helper checks](0084-rust-helper.md) with primitive u64 parameters.

- For `x.div_ceil(d)`, require a positive unsuffixed decimal u64 literal. Add `d - 1` to `x` after widening both operands to u128, divide by d and narrow. The numerator is below 2^65. For d ≥ 1 the quotient never exceeds x.
- For `x.saturating_add(y)`, require two u64 parameters. Use the checked sum when defined and u64::MAX on overflow. Both inputs are always defined. Under the example's contract, neither share exceeds 10,000 and the bounded total equals ordinary addition.

A method must consume the whole body and argument list. Keep the lexical, parameter and signature restrictions. No general receiver expressions, user types, imports, nested method calls, conditional method arms or ordinary infix additions. The choice sacrifices generality so that a standalone allowlisted function cannot invoke arbitrary code.

## Migration and validation

Ordinary helper reports keep `0.1.0+chains.1`. Checks using these methods identify `0.1.0+methods.1`. [Replay](0085-helper-replay.md) infers the grammar from the supplied bytes and rejects a mismatched tag. Existing pair, advice and inspection grammars stay unchanged. No new dependencies or release authority.

Run the [example](../rust-helper.md), `cargo test --locked -p parallax-rust --lib parse::` and `cargo test --locked -p parallax-cli --test helper`. Compare typed evaluation against Rust across boundary and seeded inputs, including zero and the largest representable dividend, divisor and sum. Compile and replay both correct functions and two faults. Reject a changed grammar, zero divisor, wrong types, alternate methods and trailing code.
