# 0128 · Preserve common inputs with representable outcomes

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#1-product)

One unsupported value used to hide every usable observation of a function. For example, a median on an empty array can return a nonfinite number even though the operation is useful for populated arrays. Converting those results to zero or null would conceal a real difference.

## Scope

Extend [automatic TypeScript samples](0124-language-adapters.md) only. Within the isolated runtime, mark a result as missing if it cannot be represented by the existing value contract. Run both revisions in both orders as before. Keep only common inputs and replay that subset again in strict mode. A change in the recorded outputs, a timeout, a missing module, a failed initialization or an entirely unknown comparison still earns no credit. Repeatability is a check for ordinary state dependence, not a proof of determinism.

Retain each excluded input and which side omitted it in the result. Show the omission count on the map, keep the list in evidence and report the gap to preflight and reviews. Keep the original attempted count. The observation remains partial even if the retained points all agree. Rules never include excluded inputs by default. Failure to replay a previously approved example reports a gap for the entire rule. Other rules can still report failures. Authored scenarios, standalone playground comparisons, approval semantics and Rust proofs are unchanged. Earlier records remain readable. Refresh to regenerate the optional omitted-input records.

## Validation

Run `npm test` and `npm run build` from [app](../../app/README.md). Exercise an asymmetric missing result, no common observations, runtime state, a rule on a missing result and another rule that fails. Reproduce the [historical cohorts](../../benchmarks/rulebook/fresh/README.md).

A separate development check used the first six files selected by the public map on [toss/es-toolkit at 568220f](https://github.com/toss/es-toolkit/tree/568220f534d8364aff1854099e7e0440062f2bae/packages/es-toolkit/src/math). Previously clamp, inRange and lerp returned usable examples. The same files now also yield 241 of 256 generated inverseLerp calls, 5 of 6 median calls and 80 of 90 percentile calls. Two nested sort callbacks had no independent observations. All six top-level functions have examples, none have proof. This measures availability in selected files on one revision, not changed-function coverage, user benefit or project correctness.
