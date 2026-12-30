# Check a Rust helper against a graph

[Caller inspection](rust-calls.md) can confirm that a call uses the name CAP and has the expected argument. It cannot tell whether CAP actually implements the modeled cap. Select one graph site and supply the restricted function separately. The same check applies to all formal inputs allowed by that helper's precondition, independent of which arguments a particular caller supplies.

Use Bash with the release binary, Rust, a native linker, jq and Z3 on PATH. Run from the repository root.

```bash
set -eu
d=examples/graph
work=$(mktemp -d)
args=(check-helper --graph "$d/payment.json" --site capped)
parallax "${args[@]}" --source "$d/helpers/cap.rs" > "$work/cap.json"
parallax check-helper --graph "$d/payment.json" --site merchant \
  --source "$d/helpers/merchant.rs" > "$work/merchant.json"
parallax check-helper --graph "$d/payment.json" --site reserve \
  --source "$d/helpers/reserve.rs" > "$work/reserve.json"
parallax check-helper --graph "$d/payment.json" --site combined \
  --source "$d/helpers/sum.rs" > "$work/sum.json"
jq -s -e 'length == 4 and all(.[]; .exit_code == 0 and
  (.report.results | length == 2 and all(.[]; .outcome == "proven")))' \
  "$work"/{cap,merchant,reserve,sum}.json
sed 's/{ 10_000 }/{ 9_999 }/' "$d/helpers/cap.rs" > "$work/wrong.rs"
status=0
parallax "${args[@]}" --source "$work/wrong.rs" > "$work/failure.json" || status=$?
test "$status" = 1
jq '.report.results[] | {id, outcome, approved}' "$work/failure.json"
jq '.observations[] | select(.purpose == "violation")' "$work/failure.json"
```

The reference CAP rule still passes. The edited Rust result is 9,999 cents on a payment above the cap, where the model returns 10,000. Check that the interpreted and compiled Rust values agree on this witness. All four unedited examples pass. For a pool of 9,999 cents the merchant gets 4,999 and the reserve gets 5,000. Their sum is 9,999.

## Read the two claims

In `rust_helper` v1 the original implementation obligation checks that the modeled body returns a defined value satisfying its contract on all admitted inputs. The generated `__pg_correspondence` obligation checks equality with the translated Rust return under the same guard. A model and function can agree and still both be incorrect. Inspect both results.

The generated equality is always unapproved. On two proofs the nested release decision stays incomplete. The outer diagnostic can exit 0 after checking an approved original contract, both proofs and the compiled observations. It never authorizes release. A failing conclusive check under an approved contract returns 1. Missing approval, invalid site, unsupported syntax or incomplete verification returns 2. File, solver, compiler or execution errors and translation disagreements return 3.

The graph must validate as a whole. Use the exact case-sensitive contract ID for the function name and the contract's formal input names in order, subject to the [restricted grammar](decisions/0015-restricted-rust.md). The existing 16 KiB source limit, 1–16 Boolean or u64 inputs, u64 result, 1 MiB graph and generated input limits and `--timeout-ms 5000` per query apply. Both identity digests match the graph's typed contract and implementation serialization. Every confirming observation includes the original inputs, the modeled value or null if undefined, and the interpreted and compiled Rust values.

The test covers one helper, under its precondition. Run the full graph separately to check the site arguments and caller. Checking each helper separately does not establish actual module resolution or the correctness of arbitrary compiled code. See [decision 0084](decisions/0084-rust-helper.md).

## Round a share and total both shares

The [reserve](../examples/graph/helpers/reserve.rs) uses `base.div_ceil(2)`. The [total](../examples/graph/helpers/sum.rs) uses `left.saturating_add(right)`. Under the contract each input to SUM is at most 10,000, so saturation never changes a valid allocation. The Rust operation remains defined even at the largest u64 values.

Only a complete helper body may use either method. Use u64 parameters and, for division, a positive decimal u64 literal without a suffix. No chained calls, infix arithmetic or nested expressions are accepted in this form. [These helpers](decisions/0086-helper-methods.md) use `0.1.0+methods.1`. Ordinary helpers retain `0.1.0+chains.1`. The paired source commands still exclude methods.

## Audit a saved helper check

Continue in the same Bash session with the original graph, site, source and query budget. The example intentionally replays the failing function.

```bash
parallax "${args[@]}" --source "$work/wrong.rs" --audit "$work/failure.json" > "$work/audit.json"
jq -e '.exit_code == 0 and .saved_exit_code == 1 and
       .model_audit.queries_replayed == 4 and .compiled_replays == 3 and
       .compiler_agreement == "passed" and .release_authority == false' "$work/audit.json"
```

A zero audit exit means both obligations and every saved observation reproduced. The original discrepancy still stands. A conclusive check of an unapproved contract can likewise replay with `saved_exit_code` 2. Read that field only after a successful audit.

Use the recorded Z3 and rustc versions. Reports are limited to 16 MiB. Invalid, changed or incomplete evidence returns 2. File or tool errors and new execution disagreements return 3. The verifier reconstructs the harness from the supplied source and validated assignments and compares its identity with the record. No code or flags from the saved report are executed. See [decision 0085](decisions/0085-helper-replay.md).
