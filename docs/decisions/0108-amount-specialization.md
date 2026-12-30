# 0108 · Specialize the published amount conversions

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#restricted-rust)

## Context and decision

The [module identity proof](0107-module-identity.md) works over arbitrary signed bit patterns because it admits no arithmetic. Extending that encoding directly to decimal division or floating-point formatting would change the program. Use the independently reviewed, fixed [seven conversion calls](../module-profiles.md#published-amount-conversions) as a finite domain.

Resolve each method and associated output, inspect its call and projection syntax and read the classification arms from the pinned currency module. Select the actual branch, factor and arithmetic operator from the syntax tree. Evaluate supported library primitives locally. Refuse missing, ambiguous or unsupported branches, unexpected errors and unsupported representations. Unexecuted error closures have no role on the selected successful paths.

Build a separate model from the translated results and an expected assertion per reviewed row. Preserve the success tag, output kind, exact length, two little-endian words and reverse result. Binary64 is compared by bit pattern. ASCII payloads are limited to 16 bytes. Unlisted rows remain undefined. Compare each translated result with the independent upstream observations as well as checking the solver obligations.

## Trust and compatibility

A separate reviewer approved revision 1 of all seven cases against the upstream unit tests before implementation. The trusted base includes the closed source-to-expression mapping, standard formatting and `rust_decimal` 1.40.0, the upstream locked version. Parallax links only the decimal core without default features. This adds arrayvec, num-traits and autocfg. Agreement with the default-feature upstream library is checked for the supplied observations only. No general decimal semantics enter the engine.

The new contract retains module report v1. A site outside the main types file additionally identifies its file. The identity profile and general Rust frontend are unchanged.

## Validation

Run the guide and `cargo test --locked -p parallax-rust --lib modules::`. Require all seven native values and reverse conversions, all fourteen solver answers, independent replay and rejection of altered observations or exhausted budgets. Check precision-preserving encoding, unsupported classification and the direction of arithmetic. A synthetic table with one deliberately false value must refute just its own row.
