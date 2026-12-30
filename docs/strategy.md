# Check a proof strategy or a proposed repair

Both commands check [typed models](model-format.md) locally with Z3. They read the supplied files without editing them or contacting an AI provider. An exit code of 0 confirms the diagnostic succeeded. Neither command approves a requirement or authorizes a release.

Run the examples from the repository root with `parallax` and `z3` on your path. Each specification, model, plan and replacement is limited to 1 MiB. Both commands emit JSON and accept `--timeout-ms` with a default of 5,000 ms **per solver query**. Each run starts fresh without cached proofs.

## Split a claim into cases

```sh
parallax check-split --spec examples/fees/spec.json \
  --model examples/fees/correct.json --plan examples/agents/split.json
```

The [plan](../examples/agents/split.json) divides FEE-04 into payments that qualify for the discount and those that do not. Each case must establish that the new fee exceeds neither the payment nor the old fee.

```json
{
  "version": 1,
  "id": "FEE-04",
  "cases": [
    {"ref": "discount_applies"},
    {"not": {"ref": "discount_applies"}}
  ]
}
```

Name one required claim and supply 2–16 Boolean expressions. Cases can use inputs and specification definitions. They cannot read model outputs or private bindings. Overlap is allowed.

The engine verifies the full original manifest. It also generates a separate set of obligations for the selected claim with guard `G` and assertion `A`.

1. **SPLIT-COVERAGE** checks that whenever `G` holds, every case predicate is defined and at least one is true. Strict Boolean OR makes an undefined predicate visible even if another case holds.
2. **SPLIT-1** through **SPLIT-N** each check the unchanged `A` under `if G then case else false`. A predicate can be undefined outside the original region. Each guarded case must have a feasible input, so an empty case cannot earn a proof.

The example exits 0. Substitute `examples/fees/threshold.json` to see exit 1. The selected FEE-04 still holds, but the original FEE-01 fails at equality. A coverage gap alone refutes the proposed split and leaves the original verdict intact. A split cannot discharge an unresolved original attempt.

[Cross-check both sets of proofs](decisions/0099-split-consistency.md) using the assignments already present in the two reports. An original example can disprove coverage even if each individual case is feasible. A case example can also disprove a different original claim. Parallax returns 3 for a contradiction and keeps both reports. Replay checks both saved assignments and new assignments chosen by the solver.

## Check a one-binding repair

```sh
parallax check-repair --spec examples/fees/spec.json \
  --model examples/fees/threshold.json --replacement examples/fees/correct.json
```

Supply the complete replacement model with exactly one changed binding expression. Preserve the version, binding names, count and order. The engine compares typed expressions, so JSON formatting changes do not count. This bounds the edit to one binding without claiming it is the smallest possible expression change.

The example exits 0. It changes `eligible` at `/bindings/0/value` to exclude equality. Both models use the exact same specification bytes. The original model must have an approved required violation and all its claims must be approved and conclusive. The engine verifies both models in full and evaluates each original counterexample on the replacement. Disabling all discounts would fix the equality example but violate FEE-02 for eligible merchants.

[Every replacement proof](decisions/0071-repair-consistency.md) is checked against all original violation inputs. An individual `repaired: true` applies only to the original ID at that input. If another claim fails there despite its replacement proof, the repair diagnostic and its audit exit 3.

[Repair consistency](decisions/0100-repair-samples.md) also uses every other recorded or newly observed solver assignment. It evaluates the original on replacement samples and the replacement on original samples. An intended output change is allowed. A contradiction of a proof in either model returns 3, even if all original counterexamples were repaired.

## Read the reports

Both v1 reports include `release_authority: false`, `exit_code`, a nullable `diagnostic` and the full `original` [verification report](model-format.md#evidence).

| Target | Additional fields |
| --- | --- |
| `case_split` | `id`, `plan_sha256` and `obligations`. Read the individual outcomes. Generated obligations are required and unapproved, so their nested decision remains incomplete even when each outcome is proven. |
| `model_repair` | `replacement` holds the full second report. `binding` and its JSON pointer `location` are null without a single qualifying edit. `diagnoses` contains one entry per original refutation. |

A diagnosis records the claim ID and description, witness `inputs`, outputs `before` and `after`, and `repaired` for that assignment only. The latter two values are null if the replacement cannot be evaluated. The `dependencies` list includes bindings in both branches of conditional expressions. It indicates which bindings merit inspection without establishing causation.

| Exit | Split | Repair |
| --- | --- | --- |
| 0 | All original claims approved and proven, coverage and every case proven | Eligible edit, all prior witnesses resolved, every replacement claim approved and proven |
| 1 | Approved required violation in the original | A qualifying repair attempt still violates a required claim |
| 2 | Invalid plan, missing approval or incomplete proof | Ineligible edit, missing original violation or incomplete evidence |
| 3 | File or execution error, or contradictory evidence | File or execution error, or contradictory evidence |

Malformed inputs may produce a diagnostic on stderr before a report exists. Timeouts and unsupported expressions cannot establish a proof. These checks trust the model encoding, interpreter and solver. They provide neither independent certificates nor evidence that a production implementation matches the model.

## Regression checks

```sh
cargo test --locked -p parallax-engine --lib strategy::
cargo test --locked -p parallax-cli --test agents
```

The [engine tests](../crates/parallax-engine/src/strategy/tests.rs) cover missing equality, partial predicates, vacuous cases, hidden outputs, witness replay, regressions in other claims and overbroad edits. The [CLI tests](../crates/parallax-cli/tests/agents.rs) check both examples and their JSON results.

## Audit a saved strategy

Use the exact original inputs, original timeout and a separately supplied plan or replacement. For a saved `advise` report give the original target ID and raw reply with `--recorded`. Keep that reply separately from the report. This does not start Codex or accept `--session` or `--codex` during an audit.

Run the following in Bash from the repository root with Z3, jq and the release binary on PATH.

```bash
set -eu
work=$(mktemp -d)
spec=examples/fees/spec.json
split=(check-split --spec "$spec" --model examples/fees/correct.json --plan examples/agents/split.json)
parallax "${split[@]}" > "$work/split.json"
parallax "${split[@]}" --audit "$work/split.json" > "$work/split-audit.json"
repair=(check-repair --spec "$spec" --model examples/fees/threshold.json --replacement examples/fees/correct.json)
parallax "${repair[@]}" > "$work/repair.json"
parallax "${repair[@]}" --audit "$work/repair.json" > "$work/repair-audit.json"
advice=(advise --spec "$spec" --model examples/fees/threshold.json --id FEE-01 --recorded examples/agents/repair-advice.json)
parallax "${advice[@]}" > "$work/advice.json"
parallax "${advice[@]}" --audit "$work/advice.json" > "$work/advice-audit.json"
jq '(.check // .) | {exit_code, saved_exit_code, original: .original.queries_replayed,
    follow_up: .follow_up.queries_replayed}' "$work/"*-audit.json
```

Expect ten original queries each. The split audit replays six additional queries for coverage and two cases. The two repair audits each replay ten more queries and reconstruct the original counterexample on the replacement. They also check the changed binding, location and dependency list. For advice, both copies of the original attempt must agree and the operator-supplied reply must match the typed suggestion. The provider label is descriptive.

A `strategy_replay` v1 result contains the original and follow-up model audits. The `model_advice_replay` v1 result includes that diagnostic under `check`. Read `exit_code` first. Zero establishes consistency and leaves `saved_exit_code` unchanged, including 1 for a remaining violation or 2 for a failed coverage check with conclusive evidence. Inconclusive attempts cannot be replayed successfully. Audit exit 2 indicates invalid or incomplete evidence and 3 indicates a file or tool failure or contradiction. A file error can precede JSON output.

Limit saved reports to 16 MiB. Original files and regenerated manifests must each fit within 1 MiB. Recorded replies are limited to 64 KiB. Standalone plans and replacements require exact bytes. Advice uses the typed serialization of the reply's plan or model. [Decision 0070](decisions/0070-strategy-replay.md) gives the trust and compatibility boundaries.

## Include state invariants in a proposed edit or split

Pass the [original system](state-replay.md) with `--system` to check the exact obligations generated by `induct`. This adds both IND-BASE and IND-STEP to every business claim in the original check and to the replacement check. A split may target a generated obligation. Describing a state in a solver witness does not mean that state can be reached from reset.

Run from the repository root in Bash with the release binary, Z3 and jq on PATH.

```bash
set -eu
d=examples/receipt-retirement
work=$(mktemp -d)
files=(--spec "$d/spec.json" --system "$d/system.json")
repair=(check-repair "${files[@]}" --model "$d/closed-only.json" --replacement "$d/safe.json")
parallax "${repair[@]}" > "$work/repair.json"
jq -e '.version == 2 and .binding == "clear" and
       [.diagnoses[].id] == ["RET-05","IND-STEP"] and all(.diagnoses[]; .repaired) and
       .replacement.decision == "pass" and (.replacement.results | length == 11)' "$work/repair.json"
parallax "${repair[@]}" --audit "$work/repair.json" |
  jq -e '.exit_code == 0 and .original.queries_replayed == 22 and .follow_up.queries_replayed == 22'
parallax check-split "${files[@]}" --model "$d/safe.json" --plan "$d/split.json" |
  jq -e '.exit_code == 0 and .id == "IND-STEP" and (.obligations.results | length == 3)'
```

The [repair](../examples/receipt-retirement/README.md) keeps a receipt until both closure and drainage. It must resolve both the cleanup violation and the failed induction step. Switching from closure alone to an empty queue alone still fails. The [split](../examples/receipt-retirement/split.json) checks coverage and invariant preservation separately for open and closed senders.

V2 adds a `state` field with the exact original specification and system digests and the regenerated manifest digest. Both files and the generated manifest are individually limited to 1 MiB. Supply the same files and budget for replay. Omitting the flag preserves v1 and cannot replay a state report. Pending invariant approval remains pending. See [decision 0091](decisions/0091-state-strategy.md).
