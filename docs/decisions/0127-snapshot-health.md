# 0127 · Compare the rulebook with current behavior

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#1-product)

A team can require a different result before any developer starts editing code. Show whether that requirement holds at the **displayed snapshot**. Include its branch, revision and capture time. A refresh can change the answer. This extends [0126](0126-current-behavior.md) without changing the Rust engine.

## Decisions and tradeoffs

- Keep the bounded inputs of standalone functions within the existing catalog byte limit. A reader can try a recorded combination in the map and set a typed expectation. Require the selected map generation and commit when writing. The alternative of interpolating adjacent points would invent results at boundaries.
- Match a named operation and exact input. Preserve the scenario with its rule, including any double, instead of applying a projected output to a direct function call. An ambiguous match, missing input, different probe or unsupported projection leaves that check open. A disagreement is useful even when some other inputs are missing. An example never discharges a limit. Require the same domain and a fresh proof in that snapshot.
- Questions about a named amount, a complete set of named inputs or a membership price look up recorded examples. Preserve signs, reject unsupported units or qualifiers and never round an unobserved amount. Asking a general question about a simulated observation must not imply a direct call.
- Completing every generated example yields **Samples reviewed** and requires attention on GitHub. A verified merge can still retain the reviewed points. This preserves useful commitments without suggesting all differences were enumerated.

## Compatibility and validation

There is no conversion of existing decisions. Refresh older maps to regenerate the expanded input set and scenario metadata. The application is single-instance. Snapshot checks do not replace checking the latest branch or replaying a proposed edit.

Run `npm test` and `npm run build` from [app](../../app/README.md). Tests cover stale or missing evidence, different projections, a later generator regression, wrong answers at membership boundaries, incomplete sampling and absent proofs. Exercise the map, a mismatched rule and filtered rule details at desktop and mobile widths. The live GitHub App still needs registration.
