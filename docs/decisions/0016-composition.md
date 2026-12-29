# 0016 · Prove one call through a contract

**Accepted · 2026-12-29** · [Specification](../../SPEC.md#5-roadmap)

## Decision

A caller can sometimes rely on a helper's guarantee without depending on its exact body. Start with one unconditional, total, acyclic call. Model files are trusted, reviewed inputs under the v1 approval convention. Use a [contract](../../examples/contracts/contract.json) with ID, revision, scope, approval, typed inputs, one result, `requires` and `ensures`. Supply an implementation as a normal calculation. The [caller](../../examples/contracts/caller.json) specifies input fields, actual arguments in formal order, observations, bindings and claims. Keep disjoint namespaces. Reject recursion, missing arguments and shadowing.

1. Prove the callee returns a defined value satisfying the postcondition on every admitted input.
2. Independently prove all actuals are defined and meet the precondition on every caller input.
3. Only if both pass, check the caller for every result allowed by the contract. Keep blocked IDs visible as not run. A counterexample to the abstract caller can be unreachable, so it leaves the overall decision incomplete.
4. With `--refine`, retry an abstract failure using the exact implementation and original caller assertions. Preserve both reports. The inlined result determines the decision. On a binding collision the generated model cannot pass validation. A failed prerequisite cannot be bypassed.

Always rerun the first two checks. With `--cache-dir` only the abstract proof may be reused. Its scope binds the entire contract digest. A callee refactor can therefore reuse a caller proof after fresh prerequisite checks. Even a revision-only contract change invalidates it. Always inlining would avoid abstraction gaps but couple every caller to implementation edits. Supporting multiple or recursive calls needs an explicit dependency graph and proof policy.

## Reproduction

Run from the repository root. Each invocation stands alone except for the shared trusted cache.

```sh
d=examples/contracts
cache=$(mktemp -d)
parallax compose --contract "$d/contract.json" --callee "$d/callee.json" --caller "$d/caller.json" --cache-dir "$cache"
parallax compose --contract "$d/contract.json" --callee "$d/refactor.json" --caller "$d/caller.json" --cache-dir "$cache"
parallax compose --contract "$d/strict.json" --callee "$d/refactor.json" --caller "$d/caller.json" --cache-dir "$cache"
parallax compose --contract "$d/contract.json" --callee "$d/broken.json" --caller "$d/caller.json"
parallax compose --contract "$d/contract.json" --callee "$d/callee.json" --caller "$d/exact.json"
parallax compose --contract "$d/contract.json" --callee "$d/callee.json" --caller "$d/exact.json" --refine
```

The first three pass. Only the second reuses the caller proof. The broken implementation fails. The exact caller requires the grant to consume the full allowance. A contract permitting partial grants is insufficient (exit 2). Refinement proves the concrete implementation grants the full amount (exit 0).

## Evidence

The new `single_call_contract` v1 report contains all three file digests, both prerequisite reports, any blocked IDs, abstract evidence, an obligation identity and optional inlined evidence. Existing verification interfaces remain compatible. The [engine tests](../../crates/parallax-engine/tests/composition.rs) cover vacuity, incorrect preconditions, abstract counterexamples and reachable failures. The [CLI test](../../crates/parallax-cli/tests/compose.rs) checks actual cache invalidation and reuse.
