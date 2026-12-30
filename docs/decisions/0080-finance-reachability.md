# 0080 · Measure observed failure histories alongside induction results

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#financial-evaluation)

The [original corpus](0035-finance-corpus.md) measures per-claim outcomes, witnesses and proof reuse. An induction counterexample alone does not demonstrate reachability. Add a separate [v2 inventory](../finance-v2.md) and one explicit history per state case. Keep v1 as the default. Reuse the same measurement and validation path for verification to avoid drift in fee ordering, query accounting and outcome checks.

Pin every source file digest, mutation, split, expected refutation set, history and expected first failing step. Count each distinct fault once. Separately check repeated execution, solver queries and [history reduction](0078-trace-reduction.md). Verify the original inputs, event count, failure position, exact failing IDs and successor invariant. On a failure require an ordered subsequence ending at that event and identical retained observations after renumbering. Require clean histories for passing cases. A history may demonstrate only some of a model's refutations. Keep witness replay and trace coverage separate.

The extra process adds time outside the verification measurements. No new dependencies, changes to the verifier or alterations to historical results. The benchmark trusts the local checkout, verifier and fixture inventory. It does not prove that the model faithfully represents an external system.

Run the two v2 selections, the unchanged v1 default, the 1 ms incomplete case and Python unit tests. Require complete accounting, unchanged prior cases, correct histories, zero accepted known faults, no disagreement with forced verification and a stable binary. Preserve failed measurements.
