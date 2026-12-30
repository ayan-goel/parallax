# 0112 · Compose the percentage visitor with its constructor

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#restricted-rust)

## Context and decision

The [post-parse theorem](0110-percentage-rule.md) assumes the input to the percentage constructor. The [published visitor checks](../module-profiles.md#single-entry-percentage-json) use JSON numbers normalized by Serde. Model one well-formed map entry with a string key and a finite number. Inspect the deserialize entry, the key comparison, initial empty option, storage of the value, ignored entry, normalization, constructor call and both error mappings.

Use the parsed summary of the normalized value and a separate Boolean for key equality. The missing-key path does not depend on the numeric input. An invalid value must remain distinct from a missing field. No duplicate-key branch can execute in the single-entry domain. The four independent requirements were approved under decision 0018 for that exact scope.

## Evidence and tradeoffs

Check the same output sequence separately with the unchanged library. For each observation hash one byte (1 success, 2 invalid value, 3 missing field) followed by eight little-endian bytes of payload bits, zero for errors. Keep unpadded fraction spelling and duplicates. This permits a small receipt under the existing size cap. The digest checks agreement on the fixed test sequence. It does not prove the semantic assumptions, identify the binary or replace any symbolic check.

Keep the v1 report, existing profiles and compiler boundary. No new runtime dependency. The native fixture requires the upstream SHA-256 library. The translator uses Parallax's JSON dependency for the example normalizations, checked against upstream native output. The universal statement assumes deterministic library normalization and excludes byte-for-byte diagnostic formatting.

## Validation

Run both native controls, the upstream percentage tests and the module guide. Require matching counts and ordered digest, four proven rules, eight reissued queries, rejection of altered observations and unchanged audits for the earlier contracts. Run `cargo test --locked -p parallax-rust --lib modules::`.
