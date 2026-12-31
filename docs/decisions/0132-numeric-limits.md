# 0132 · Check a specific numeric relationship on the map

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#1-product)

TypeScript code in the first maps often had a whole module surrounding a small calculation. Some real operations combine minimum and maximum, so checking only whether a result stays below a parameter misses useful lower bounds.

## Evidence

Use the narrow Boolean and nonnegative safe-integer model from [0124](0124-language-adapters.md). Add const arrows and at most six binary native Math.min and Math.max calls. In this domain selection by ≤ is exact, with no negative zero, NaN or coercion. The frontend rejects samples containing numbers that change in JSON transport. A proof never applies to a general JavaScript number or to missing arguments.

For an eligible module declaration, specialize only explicit optional arguments, comparisons of those supplied parameters with null and exact immutable aliases to native Math.min or Math.max. Keep the declaration scope explicit. Compare up to 256 deterministic inputs with the actual unmodified module callable or its disclosed isolated slice, in both orders, before authorizing a model query. Cap candidate projections at three per file. Reject disagreements. A successful check of examples does not validate the whole translation. Module initialization, monkey patching and behavior of arbitrary callers are outside this theorem.

Use examples to discard false candidates. As in [dynamic invariant detection](https://plse.cs.washington.edu/daikon/), a candidate inferred from observations can be wrong. Require the existing Rust verifier and a fresh replay of both solver queries for each surviving relationship. Store the verified domain separately from runtime samples, including any observations outside that domain. A repeated comparison, an unknown result or an absent solver provides no proof by itself.

## Compatibility and validation

Rule exports containing lower bounds or isolated module limits use version 2 because old clients interpret every limit as a standalone ceiling. Upper-only standalone exports remain readable as version 1. Rule health, conflict checks and preflight must preserve direction, units and domain. Keep the Rust model, CLI and report formats unchanged. Missing evidence remains unchecked. Verify a new implementation again before considering a rule satisfied.

Run the numeric limit tests with a release verifier and Z3. Include a changed operator, wrong direction, shadowed and mutable bindings, type-only overloads, source disagreement, boundary questions and proof replay. Check the [three map cohorts](../../benchmarks/rulebook/maps/README.md) and the separate historical paired sample. The first transfer improved proof reach but left example reach unchanged.
