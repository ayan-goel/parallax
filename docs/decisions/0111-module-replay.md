# 0111 · Bind module replay to independent inputs

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#restricted-rust)

## Context and decision

An audit of an extracted model verifies only the chosen generated specification and model. It cannot identify an altered source selection, changed proof domain or missing native observation in the [module report](0107-module-identity.md).

[Complete replay](../module-profiles.md#audit-a-complete-module-report) requires the caller's original checkout, contract, byte-identical observation record and query budget. Reconstruct the full metadata, exact model and specification, selected methods and native comparison. Reject mismatches, contradictory observations and incomplete reports. Rebuild and repeat every solver query. Expose the original exit only after successful replay.

## Tradeoffs and validation

Keep the v1 module reports, including previously generated reports, and use a separate replay diagnostic. This costs a fresh translation and solver execution. No native project runs during replay and no new dependency or release authority is introduced.

Run `cargo test --locked -p parallax-rust --lib modules::` and the guide. Check both model evidence and the outer report independently. Require rejection of switched contracts, source ranges, model bytes, native file identity, mismatched exits, extra fields and duplicate keys.
