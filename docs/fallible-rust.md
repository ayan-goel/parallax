# Compare fallible Rust methods

A debit that spends the entire balance should succeed and leave zero. Changing `<` to `<=` rejects the same request. Checking the numeric result alone would miss that edit, since the unused payload on an error is also zero.

## Try the two examples

Run from the repository root in Bash with the locked release binary and Z3 on PATH. The directory holds local reports only.

```bash
set -eu
p=target/release/parallax
f=examples/fallible
work=$(mktemp -d)
debit=(compare-results --spec "$f/debit.json" --base "$f/debit.rs")
"$p" "${debit[@]}" --candidate "$f/guarded.rs" > "$work/equivalent"
code=0
"$p" "${debit[@]}" --candidate "$f/regression.rs" > "$work/broken" || code=$?
test "$code" -eq 1
jq -e '.verification.results[1] | .id == "DEBIT-02" and .outcome == "refuted" and
  .witness.inputs.balance == .witness.inputs.amount' "$work/broken"
"$p" "${debit[@]}" --candidate "$f/regression.rs" --audit "$work/broken" > "$work/audit"
jq -e '.exit_code == 0 and .saved_exit_code == 1 and .verification.queries_replayed == 6' "$work/audit"
adjust=(compare-results --spec "$f/adjust.json" --base "$f/adjust.rs" --candidate "$f/reordered.rs")
"$p" "${adjust[@]}" > "$work/adjust"
"$p" "${adjust[@]}" --audit "$work/adjust" > "$work/adjust-audit"
jq -e '.exit_code == 0 and .saved_exit_code == 0 and .verification.queries_replayed == 4' "$work/adjust-audit"
```

The [debit policy](../examples/fallible/debit.json) covers all unsigned balances and debit amounts. The [ledger policy](../examples/fallible/adjust.json) covers all signed totals and changes. It independently computes a widened sum, reduces it modulo 2⁶⁴ and checks the sign. The translation uses a different calculation described in [decision 0113](decisions/0113-fallible-rust.md). No source digest or method name selects an example.

## Supply another pair

Use the same public tuple struct and public method signature on each side. Each source must be complete and at most 16 KiB. The first field in the [specification](model-format.md) stands for the receiver. The remaining input names match parameters in declaration order. Supply 1–16 u64 inputs, using raw two’s-complement bits for signed values. For unit errors, declare these four outputs in order. [Custom errors](#distinguish-custom-errors) add two fields.

| Output | Type | Meaning |
| --- | --- | --- |
| `base_ok` | bool | Original returned `Ok` |
| `base_bits` | u64 | Original result bits on success, zero on error |
| `candidate_ok` | bool | Candidate returned `Ok` |
| `candidate_bits` | u64 | Candidate result bits on success, zero on error |

Check both fields of each result in the policy. A rule about payloads alone cannot distinguish a failed call from a successful zero. Review new policies independently. The tool trusts the approval flags supplied in the policy.

The accepted file contains one public tuple wrapper around `i64` or `u64` with a private or public field. Follow it with an inherent implementation or one locally declared public trait and its implementation. A trait declaration uses the concrete wrapper as the success type. For a separately compiled trait, see [external declarations](#use-a-separate-trait-crate). Use one public entry method with `self` or `&self`, wrapper arguments and `Result<Wrapper, ()>`. The implementation may spell the wrapper `Self`.

- Return `Ok(self)` for an owned receiver, `Ok(other)`, `Ok(Self(value))` or `Err(())`. A value is a field projection or an in-range unsuffixed decimal integer.
- Use `self.0.checked_add(other.0).map(Self).ok_or(())` or `Ok(Self(self.0.checked_sub(other.0).ok_or(())?))`. Both forms accept checked addition or subtraction on a field with a field or literal operand.
- A complete `if` expression may compare a field against another field or literal with any of the six integer comparisons. Include both branches and use at most eight conditions per path. The parser checks every arm before running tools.
- Other items, imports, derives, generic implementations, side effects, casts, unchecked arithmetic, error payloads and arbitrary method calls are unsupported. No project build or dependency resolution occurs.

## Interpret the evidence

`fallible_rust` v1 records the exact policy and source digests, interface, generated model, model verification and compiled observations in solver order. Each input array follows the manifest order. Payloads are JSON integers. Use an integer-preserving JSON reader for large values. Require the outer success status and compiled agreement. A nested model pass alone is insufficient. The report has no release authority.

The default per-query timeout is 5,000 ms. Set `--timeout-ms` explicitly to change it. Exit 0 means approved required claims passed with compiled agreement at the observed inputs. Exit 1 preserves an approved refutation. Exit 2 covers unsupported, invalid or incomplete cases. Exit 3 covers file or execution failure and contradictory observations. Syntax errors can return a diagnostic on stderr before a report exists.

Use `--audit FILE` on the same command and preserve the original budget, solver version, compiler and exact files. A `fallible_rust_replay` v1 success means replay reproduced the saved decision. Read `saved_exit_code` to distinguish a reproduced failure from a pass. The audit reconstructs the model, checks saved evidence, reissues the queries, recompiles the original points and checks fresh assignments outside that set. The 16 MiB report cap applies. As with [ordinary source replay](source-replay.md), compilation verifies concrete points. General correctness relies on the grammar, lowering, compiler and solver.

## Compare commits under the base policy

Use `revisions --fallible` to read the policy and original method from the base commit. The candidate supplies only the proposed method. Use `--candidate-path` to select a renamed file. The following example compares two different committed files at one revision. Use separate commit IDs for an actual change.

```bash
set -eu
p=target/release/parallax
work=$(mktemp -d)
rev=$(git rev-parse HEAD)
args=(revisions --fallible --base "$rev" --candidate "$rev" --spec examples/fallible/debit.json
      --path examples/fallible/debit.rs --candidate-path examples/fallible/regression.rs)
code=0
"$p" "${args[@]}" > "$work/git.json" || code=$?
test "$code" -eq 1
jq -e --arg rev "$rev" '.target == "git_fallible_rust" and .spec.commit == $rev and
    .comparison.verification.results[1].outcome == "refuted"' "$work/git.json"
"$p" "${args[@]}" --audit "$work/git.json" > "$work/replay.json"
jq -e '.exit_code == 0 and .source_audit.saved_exit_code == 1 and
    .source_audit.verification.queries_replayed == 6' "$work/replay.json"
```

The [Git selection rules](revisions.md) apply. Use a trusted local repository. The `git_fallible_rust` v1 envelope contains the resolved commit IDs, paths, blob IDs, SHA-256 digests and complete local comparison. The `git_fallible_replay` v1 audit checks every identity before delegating to the local audit. An identical tree at a different commit is a different input. Protect the original report independently. This diagnostic cannot authorize release or generate the ordinary `--ci` envelope. See [decision 0114](decisions/0114-fallible-revisions.md).

## Follow private helpers

An inherent implementation may put up to eight private methods after the public entry. The [split debit](../examples/fallible/helpers.rs) delegates the guard to `validate` and the checked subtraction to `remaining`. Each helper takes `self` by value and up to 15 other wrapper values, then returns the same result type. Each call must be a complete return expression or branch. The receiver and arguments must be distinct, owned wrapper parameters. Helper names and parameter names may differ between revisions.

```bash
p=target/release/parallax
f=examples/fallible
work=$(mktemp -d)
args=(compare-results --spec "$f/debit.json" --base "$f/debit.rs")
"$p" "${args[@]}" --candidate "$f/helpers.rs" > "$work/ok.json"
jq -e '.version == 2 and .exit_code == 0 and
  ([.calls[1][].method] == ["validate","remaining"])' "$work/ok.json"
code=0
"$p" "${args[@]}" --candidate "$f/helpers-regression.rs" > "$work/bad.json" || code=$?
test "$code" -eq 1
"$p" "${args[@]}" --candidate "$f/helpers-regression.rs" --audit "$work/bad.json" |
  jq -e '.saved_exit_code == 1 and .verification.queries_replayed == 6'
```

When either side calls a helper, the v2 report lists both call sequences in depth-first expansion order. Each entry names the caller and callee and binds the receiver and arguments to the original manifest inputs. These are syntactic expansions across both arms of each condition. They do not imply runtime reachability. Recursion, unknown calls, unvisited bodies, duplicate declarations, reused moves and more than 32 expanded calls per side are unsupported. The eight-condition budget spans the complete call path. Compilation uses the original checked method tokens. The audit reconstructs each call from source. See [decision 0115](decisions/0115-fallible-helpers.md).

## Distinguish custom errors

The [transfer policy](../examples/fallible/errors.json) rejects a zero request separately from an unaffordable one. Every successful transfer has code 0. A zero request has code 1, even when the balance is zero. A request above the available balance has code 2.

```bash
p=target/release/parallax
f=examples/fallible
work=$(mktemp -d)
args=(compare-results --spec "$f/errors.json" --base "$f/transfer.rs")
"$p" "${args[@]}" --candidate "$f/transfer-helper.rs" > "$work/transfer"
jq -e '.version == 3 and .exit_code == 0 and .api.errors.codes.Insufficient == 2' "$work/transfer"
code=0
"$p" "${args[@]}" --candidate "$f/transfer-regression.rs" > "$work/wrong" || code=$?
test "$code" -eq 1
jq -e '[.verification.results[].outcome] == ["proven","proven","refuted"] and
  [.samples[3].observed[].error] == [1,2]' "$work/wrong"
"$p" "${args[@]}" --candidate "$f/transfer-regression.rs" --audit "$work/wrong" |
  jq -e '.saved_exit_code == 1 and .verification.queries_replayed == 6'
```

Declare one public fieldless enum immediately after the wrapper. Assign each variant a unique decimal code from 1 to 255. Use the same type and mapping in both revisions. The parser accepts explicit `Err(DebitError::Zero)` and checked operations with `.ok_or(DebitError::Insufficient)`, including propagation through `?` and private helpers. Neither variant data nor implicit discriminants are supported.

The six outputs in order are `base_ok`, `base_bits`, `base_error`, `candidate_ok`, `candidate_bits`, `candidate_error`. Both error fields are u64. The [v3 report](decisions/0116-custom-errors.md) binds the variant map, raw compiled codes and generated error expressions. A successful zero and both errors can have identical payloads. Check the code and tag in the approved requirements.

## Use a separate trait crate

The [contract](../examples/fallible/contract/lib.rs) defines a shared method and an associated error type. The [original](../examples/fallible/contract/original.rs) and [proposal](../examples/fallible/contract/proposed.rs) implement that trait. The proposal moves subtraction into an inherent helper. This example keeps the same transfer policy.

```bash
set -eu
p=target/release/parallax
f=examples/fallible
t="$f/contract"
work=$(mktemp -d)
args=(compare-results --spec "$f/errors.json" --trait-file "$t/lib.rs" --base "$t/original.rs")
"$p" "${args[@]}" --candidate "$t/proposed.rs" > "$work/check"
jq -e '.exit_code == 0 and .version == 4 and .api.interface == "contract::Transfer" and
    .compiler.external.source_sha256 == .trait_sha256' "$work/check"
"$p" "${args[@]}" --candidate "$t/proposed.rs" --audit "$work/check" > "$work/audit"
jq -e '.saved_exit_code == 0 and .verification.queries_replayed == 6' "$work/audit"
code=0
"$p" "${args[@]}" --candidate "$t/regression.rs" > "$work/wrong" || code=$?
test "$code" -eq 1
jq -e '.verification.results[2].outcome == "refuted" and
    [.samples[3].observed[].error] == [1,2]' "$work/wrong"
```

Pass one file of up to 16 KiB containing a single declaration of this form. The trait and method names are chosen by the source. Match the non-receiver parameter names to the manifest. The receiver can be `self` or `&self`.

```rust
pub trait Transfer: Sized {
    type Error;
    fn send(self, amount: Self) -> Result<Self, Self::Error>;
}
```

Both implementations must use `impl contract::Transfer for Balance`, with the selected names, bind `type Error` to the local enum or `()`, and return `Result<Self, Self::Error>`. An optional second `impl Balance` block may contain private helpers with concrete return types. No default bodies, extra declarations, dependencies or caller-supplied compiler options are accepted.

Parallax builds the declaration as a separate Rust library in its temporary directory and links both implementations to that same library. It does not load an existing binary. The [v4 report](decisions/0117-external-trait.md) records the declaration and compilation inputs. Even a whitespace change to the original file invalidates the old report.

For committed files use this example from a revision containing the four inputs. For different commits, use separate commit IDs. Only the proposed method comes from the candidate.

```bash
set -eu
p=target/release/parallax
f=examples/fallible
t="$f/contract"
work=$(mktemp -d)
rev=$(git rev-parse HEAD)
args=(revisions --fallible --base "$rev" --candidate "$rev" --spec "$f/errors.json"
      --trait-file "$t/lib.rs" --path "$t/original.rs" --candidate-path "$t/proposed.rs")
"$p" "${args[@]}" > "$work/check"
jq -e --arg rev "$rev" '.version == 2 and .trait_file.commit == $rev and
    .comparison.trait_sha256 == .trait_file.sha256' "$work/check"
"$p" "${args[@]}" --audit "$work/check" > "$work/audit"
jq -e '.source_audit.saved_exit_code == 0 and .source_audit.verification.queries_replayed == 6' "$work/audit"
```
