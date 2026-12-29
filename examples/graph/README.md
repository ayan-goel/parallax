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

The caller uses one joint assumption, so changing any included contract invalidates all proofs under that assumption. There is no claim of minimal invalidation or of lower end-to-end cost. Implementation and site checks always run afresh.
