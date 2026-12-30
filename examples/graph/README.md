# Split a payment and recombine the shares

For 9,999 cents, allocate 4,999 to the merchant and 5,000 to the reserve. For any payment above 10,000 cents, cap the amount first. The caller checks that both shares together equal the capped amount and never exceed the original payment.

```sh
p=./target/release/parallax
g=examples/graph/payment.json
"$p" graph --graph "$g"
cache=$(mktemp -d)
"$p" graph --graph "$g" --cache-dir "$cache" --format json
"$p" graph --graph "$g" --cache-dir "$cache" --format json
"$p" graph --graph "$g" --cache-dir "$cache" --fresh --format json
```

Run from the repository root after building the release workspace. All four commands exit 0. The graph lists the joint result first, but the verifier checks `capped`, `merchant`, `reserve`, then `combined`. The last call depends transitively on all three earlier results. Expect four fresh implementation checks, four fresh precondition checks and two proven caller claims. Only the second cached invocation should reuse the two caller proofs.

[Graph v1](payment.json) uses the ordinary caller fields `version`, `scope`, `inputs`, `outputs`, `bindings` and `requirements`, plus `calls`. Each call has a unique `name`, a [contract](../contracts/contract.json), a [model](../../docs/model-format.md) as `implementation` and an ordered array of source names as `arguments`. Bindings can read named results. Requirements can inspect only the public interface.

See [decision 0023](../../docs/decisions/0023-call-graphs.md) for failure semantics. If a contract permits a result that violates a caller claim, use `--refine` to check that claim against the actual graph. A failed implementation or precondition blocks the caller even with refinement.

[Run one diagnostic over all selected sources](../../docs/graph-sources.md) or inspect each part separately. [Check the four Rust helpers](../../docs/rust-helper.md) individually against their modeled bodies. [Inspect the caller](../../docs/rust-calls.md) separately for argument order and dependencies.

## Reuse across revisions

Run the differential checks from the repository root.

```sh
cargo test --locked -p parallax-engine --test graph_cache --test graph_chain --test graph_refinement
```

The tests keep synthetic changes in memory. For each comparison, verify the graph against a private cache and force fresh queries for the same claims. Inspect the per-claim keys, outcomes and number of solver calls.

| Change | Expected result |
| --- | --- |
| Reorder declarations and introduce equivalent private helper bindings | Both caller proofs reusable after fresh prerequisites |
| Replace a previously proven helper with a faulty implementation | Block the caller even with a warm cache |
| Edit a precondition or postcondition without changing its meaning | Invalidate both caller proofs |
| Swap the two arguments of the commutative sum | Recheck the caller because wiring changed |
| Revise CAP without changing solver input | Invalidate both the direct caller and the caller with an eight-site graph |
| Widen the result type of SUM | Reject mismatched wiring. Require new proofs after explicit conversion |

The [chain test](../../crates/parallax-engine/tests/graph_chain.rs) feeds four repeated cap calls into the split. A different caller applies the cap once and splits locally. The [rewrite test](../../crates/parallax-engine/tests/graph_cache.rs) checks implementation and wiring changes. The [refinement test](../../crates/parallax-engine/tests/graph_refinement.rs) verifies that a contract admitting underpayment permits reuse of PAY-02 while PAY-01 needs fresh refinement. A zero-returning implementation fails the exact allocation check.

The caller uses one joint assumption, so changing any included contract invalidates all proofs under that assumption. There is no claim of minimal invalidation or of lower end-to-end cost. By default each implementation and site check runs afresh. For repeated calls to one implementation, [`--share-callees`](../../docs/graph-replay.md#replay-a-graph-with-repeated-implementations) permits a passing implementation proof to cover the same contract and body elsewhere in this run. Every site still needs a fresh precondition check. The original four-site diamond has four different helpers, so there is no implementation proof to share.

## Discover affected calls

```sh
parallax discover --before examples/graph/payment.json --after examples/graph/payment.json \
  --expected examples/graph/expected.json
```

The [hand labels](expected.json) list the candidate's direct edges as ordered producer and consumer pairs, plus the expected set of affected calls. The example compares identical files. Expect four validated sites, four edges and an empty affected set. Change a site's implementation and expect that site and all its consumers in `affected`. Omit the optional label file for exploration.

Read the `dependency_discovery` v1 report for additions, removals, direct changes, affected sites and differences from the labels. Inspect the full fresh `before` and `after` results. A caller-only edit can fail even when all site predictions agree. A missing edge in either file or mismatched labels require a broader check. Invalid graphs leave a diagnostic and a null result for that side. Repair the graph before using `graph` for release.

Each input is limited to 1 MiB. Use `--timeout-ms` for the per-query budget, default 5,000. Exit 0 means the diagnostic completed, including when it found an expected regression. Exit 2 indicates invalid or incomplete work, including label discrepancies. Exit 3 indicates execution failure or a refuted reuse prediction. This operation discovers dependencies in explicit typed graph files. It cannot infer arbitrary calls in a Rust repository.


## Audit saved results

[Replay the entire graph](../../docs/graph-replay.md) to check each stored stage and all transitive dependencies. [Measure prerequisite work](../../docs/graph-benchmark.md) separately from downstream proof reuse.
