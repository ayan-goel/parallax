# Typed model v1 and evidence formats

The [fee manifest](../examples/fees/spec.json) and [calculation](../examples/fees/correct.json) form a complete example. Both use JSON objects with integer `version` 1.

## Manifest

Declare a nonblank `scope` and nonempty `inputs` and `outputs` arrays. Each field has a `name` and `type` of `bool`, `u64` or `u128`. Each input ranges independently over its full type. Scope describes the interpretation for reviewers. Only the expressions constrain behavior.

Optional `definitions` use inputs and prior definitions. Each entry in `requirements` has a unique `id`, positive integer `revision`, nonblank `description`, explicit `required` and `approved` booleans, an optional Boolean `when` (default true), and a Boolean `assert`. Only assertions can reference declared outputs. Approval is a reviewed file convention for this demo. Protect changes to the file in review.

## Calculation

An ordered `bindings` array computes outputs by name and type. Bindings in both files have `name` and `value`. Model bindings can use only inputs and earlier model bindings. No shadowing within a namespace, cycles or forward references. Names and IDs use 1–128 ASCII letters, digits, hyphens or underscores. Allow at most 128 requirements and 4,096 compiled nodes across both files.

## Expressions

Each object contains exactly one operator. For example, `{"div":[{"ref":"amount"},40]}` computes a fee rounded down. Numeric JSON literals must preserve integer precision.

| Operator | Operand | Meaning |
| --- | --- | --- |
| `ref`, `bool`, `u64` | Name, Boolean, unsigned 64-bit literal respectively | Lookup or constant |
| `wide`, `narrow` | One u64 or u128 expression respectively | Convert to the other width with range checking |
| `add`, `sub` | Two same-width numbers in an array | Checked sum or difference |
| `mul`, `div` | Number and raw u64 literal in an array | Checked product or floor quotient of the original width |
| `eq`, `lt`, `le` | Two values of the same type in an array | Equality, less than, less than or equal. Only equality accepts booleans. |
| `not`, `and`, `or` | One Boolean or array of two booleans | Strict Boolean operations |
| `if` | Array of test and two same-type branches | Evaluate the chosen branch when the test is defined |
| `defined` | One expression | Boolean indicating a valid result |

Overflow, underflow, division by zero and narrowing out of range are undefined. Undefined values propagate through strict operands. An unused binding has no independent effect. Add explicit definedness requirements for outputs that must always succeed.

## Evidence

The engine keeps one result per manifest entry in order. It first asks for a defined true guard and checks that sample concretely. An infeasible guard leaves the claim unknown. It then asks whether the guard is undefined anywhere or a true guard admits a false or undefined assertion. Only an unsatisfiable second query establishes a proof. Undefined guards or mismatched replays leave that claim unknown. A replayed true guard with a false or undefined assertion confirms a violation.

Every interpreted assignment is checked against all proven claims in the same report. On a contradiction, inspect the affected result’s reason for the supplying requirement and query purpose. Its witness contains the conflicting input and observations. A false guard does not challenge the assertion. An undefined guard does. [Decision 0069](decisions/0069-cross-claim.md) covers quarantine and replay.

Report v1 includes the model-only target, SHA-256 of both original byte streams, engine and solver versions, types, scope, per-query timeout, decision and exit code. Each result includes the requirement, outcome, optional reason, queries and any confirmed witness. Shared preparation failures appear in `diagnostic`. Invalid manifest syntax is rejected before a report can be formed. The complete typed program must compile before any query runs.

Concatenate `smt_prefix` with a query's `suffix` and a newline for the input to `z3 -in -smt2`. For `sat` the solver then receives `(get-value (i0 i1 ...))` in input order. The recorded assignment is in this same order. Query times include startup and model retrieval. Times and satisfying assignments can vary by run.

Keep both input files alongside the report. Hashes identify bytes. Re-solving checks the emitted formulas. Witness replay checks one concrete observation. None of these independently checks an unsatisfiability certificate or proves a compiled source file.

## Report v2

With `--cache-dir` the top-level shared prefix is empty. Concatenate each result's `cache.smt_prefix` and query suffix for replay. Each cache record includes a key, reuse flag, reason, actual solver call count and original file identities. The queries retain the original assignment and elapsed times even when reused. The top-level cache summary measures this invocation, including lookup and validation. Preflight failures leave all claims visible without claiming any query or reuse. See [trust and migration](decisions/0014-local-reuse.md).

## Replay a saved verification

Build the optimized workspace, then run from its root.

```sh
p=./target/release/parallax
d=examples/fees
out=$(mktemp -d)
"$p" verify --spec "$d/spec.json" --model "$d/correct.json" --format json > "$out/report.json"
"$p" replay-evidence --report "$out/report.json" --spec "$d/spec.json" --model "$d/correct.json" --format json
```

Expect ten replayed queries, matching input digests, passing integrity, witness and solver checks, and an unavailable certificate. Supply the original `--timeout-ms` when it differs from 5,000. Keep the exact spec and model bytes, including whitespace, and use the same engine and Z3 versions. Both model-only reports and model-only cached reports are accepted when every result is proven or refuted.

The `evidence_replay` v1 diagnostic includes a report digest and `saved_decision`. A successful audit of a saved violation still exits 0. Inspect each status and the original decision. Exit 2 means invalid or inconclusive evidence. Exit 3 includes contradictory answers, solver errors and file errors. The CLI reads up to 16 MiB for a report and 1 MiB each for inputs. The [trust boundary](decisions/0025-evidence-replay.md) excludes origin authentication, independent certificate verification and release decisions.

For a report with a nested model, use the matching inputs for [state invariants](state-replay.md), [reviewed reports](reviewed-replay.md), [plain Rust comparisons](source-replay.md) or [single-call composition](composition-replay.md). Replay checks each wrapper against the regenerated problems and each nested model against its own solver queries.
