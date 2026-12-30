# 0110 · Prove the percentage decision over all post-parse summaries

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#restricted-rust)

## Context and decision

The [finite examples](0109-percentage-examples.md) exercise published calls. The constructor's control flow can also be proved symbolically without implementing arbitrary floating-point operations. Use the original alias, branches, error mapping, string operations and accessor verified by the existing translator. Require positive zero as the lower bound and a finite nonnegative upper bound. On the nonnegative half of the IEEE binary64 encoding, unsigned order agrees with numeric order for finite numbers. Infinity and NaNs have larger encodings than the finite upper bound. Negative zero is admitted separately.

Translate the decision into integer and Boolean expressions over the summarized library outputs. Keep the original input bytes for computing the length of the last fractional part after removing trailing ASCII zeros. The absence of a period bypasses the length comparison. A parse failure always returns the invalid context. A successful repeated parse preserves the original bits under deterministic parsing.

## Scope and migration

An independent reviewer approved RATE-01 through RATE-03 at revision 1. The guarded domain includes every u8 precision and arbitrary binary64 bits and byte-length summaries, even combinations no string can produce. The assumed standard library and normal termination remain outside the theorem. The separate [profile](../module-profiles.md#the-general-percentage-decision-rule) uses the same ten native observations as the finite check. No new solver theory or report migration is required.

## Validation

Run the guide and `cargo test --locked -p parallax-rust --lib modules::percentage`. Compare with Rust's binary64 membership at zero, signed zero, neighboring bounds, infinities and NaNs. Check byte-length and precision extremes. A synthetic incorrect upper bound must refute the independent rule. Audit six queries and check that altered observations and zero budget cannot pass.
