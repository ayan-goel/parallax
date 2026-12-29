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
