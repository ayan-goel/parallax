# 0131 · Build typed calls for current behavior

**Accepted · 2026-12-30** · [Specification](../../SPEC.md#1-product)

The first new map group exposed an access problem. Isolated free functions omit ordinary class methods, record parameters and primitive unions. See the [per-function records](../../benchmarks/rulebook/maps/README.md). In addition, a successful helper could prevent a dependency retry for the rest of its file.

## Choices

Use a real constructor for every generated instance call. Derive inputs from a narrow set of parameter types and literal defaults. Accept getters, static methods and named arrow properties. Keep the method, input construction and exact observation with the rule. Require a common scenario on both sides, actual entry with the marker and output agreement without it and repeatable results in both orders. Retain explicit owner scenarios ahead of generated calls. Class inheritance, private calls, missing collaborators and arbitrary initialization remain unsupported. No automatic proof follows.

Try small primitive and array examples for unconstrained variables, common iterable inputs and representable arms of a union. Omit optional record fields. Never infer success for a whole type from examples. Try a declaration in isolation after an unrelated module initialization failure only when both sides can use the same isolation mode. Disclose the exclusion of initialization. Retry linked code for missing observations while retaining earlier independent results. At most twelve generated receiver or record probes per file with at most six axes and 64 inputs apiece keep interactive calls bounded.

[Type test scripts](https://doi.org/10.1145/3133914) informs using type declarations as an input source. [LambdaTester](https://software-lab.org/publications/oopsla2018_LambdaTester.pdf) motivates checking actual invocation for callbacks rather than giving them credit for their enclosing declaration. We do not claim full TypeScript semantics or adopt those papers' measurements. Explicit probes preserve their earlier meaning. Arrow properties previously grouped under anonymous callbacks now have proper names. Unmatched earlier identities require review.

## Validation

Run `node --test test/receivers.test.ts`, the adapter and map tests and the [new map comparison](../../benchmarks/rulebook/maps/README.md). Preserve the historical changed-function sample separately. A typed call is an example and has no release authority.
