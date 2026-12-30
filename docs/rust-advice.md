# Check a Rust comparison edit

A one-character threshold change can fix the example in a bug report and still break other payments. `advise-rust` checks the complete restricted Rust pair twice. It also runs the edited functions on every original violation. It leaves the checkout unchanged.

## Try the synthetic fee regression

Run from the repository root in Bash with the release binary on PATH, Z3, rustc and a native linker. This [handwritten suggestion](../examples/agents/rust-advice.json) is an offline fixture. No provider is contacted.

```bash
set -eu
d=examples/fees
work=$(mktemp -d)
task=(--spec "$d/spec.json" --base "$d/before.rs" --candidate "$d/threshold.rs" --id FEE-01)
parallax advise-rust "${task[@]}" --recorded examples/agents/rust-advice.json > "$work/repair.json"
python3 - "$work/repair.json" <<'PY'
import json, sys
with open(sys.argv[1]) as f:
    run = json.load(f)
print(run["original"]["decision"], run["edit"], run["replacement"]["decision"])
print(run["witnesses"])
PY
```

The discount applies above 100,000,000 cents of prior settlements. At exactly that volume the [faulty function](../examples/fees/threshold.rs) discounts an enterprise payment. Expect a saved failure, an edit from `>=` to `>` and five passing replacement claims. Each witness shows the baseline and candidate amounts in that order before and after the edit. Z3 may choose different payments.

Changing `>=` to `<` instead also resolves the equality example. It discounts below the threshold and withholds the discount above it. [The regression tests](../crates/parallax-cli/tests/rust_advice.rs) require that edit to fail FEE-01 and FEE-02 even when `witnesses[0].resolved` is true.

## Use the existing Codex session

Ask Codex to use the [Parallax skill](../.agents/skills/parallax/SKILL.md) and a separate advisor on the fee example. For manual exchange use the following in the same shell as above.

```bash
parallax advise-rust "${task[@]}" --session "$work"
```

The first request exits 2 with an `agent_request`. Give only its `prompt` to the advisor. Keep the prompt and reply private. Save the raw JSON reply inside the session directory under the specified `rust_advisor-…json` basename and rerun the same command. A response is specific to both source files, the manifest, target, witness and timeout. A change can trigger another request. The filename cannot authenticate the author.

Choose exactly one provider. For an authorized [direct request](agents.md#live-subscription-use), replace `--session "$work"` with `--codex`. This consumes ChatGPT usage. The data includes the specification text, candidate source including comments, inspection thresholds, target ID and compiled witness including both outputs. The baseline function text stays local. The serialized request data is limited to 16 KiB and the response to 64 KiB. A direct failure exits 3 without a fallback.

## Interpret the result

A v1 reply has four named fields. `version` is 1, `explanation` is nonblank, `threshold_index` is a zero-based position in the candidate's [thresholds](expression-spans.md), and `operator` is a different supported operator chosen from `<`, `<=`, `>`, `>=`, `==` and `!=`. The validator refuses source text as an extra field. Only the operator reaches the in-memory edit. Every changed function must pass the restricted grammar again.

In `rust_advice` v1, inspect `original`, `advice`, `edit`, `replacement`, `witnesses` and `diagnostic`. Unattempted stages can be null. The byte range starts at `edit.byte_start` and excludes `edit.byte_end`. It applies only to the exact original candidate digest. The two comparisons retain independent solver and compiler evidence. The witness batch checks compiled outputs again, including the unchanged baseline. A resolved witness requires the original claim's guard and assertion to be true.

[Every observed input](decisions/0101-rust-repair-samples.md) also challenges both translated pairs, including guard samples and new inputs from replay. These extra checks use the interpreter. The compiled witness count still refers only to the original violations rechecked on the edit. An observed contradiction of a proof returns 3 even if that edit resolved all original witnesses.

If FEE-02 still needs approval, the FEE-01 repair can prove all five claims and resolve the original compiled witness while leaving the release incomplete. Expect exit 2 and inspect the approval flags. [Replay requires conclusive compiled outcomes](decisions/0059-advisor-evidence.md) for every claim. Unknown or unsupported results prevent that replay.

| Exit | Meaning |
| --- | --- |
| 0 | The edited comparison passed and compiled replay agreed |
| 1 | The complete edited comparison still has an approved required violation |
| 2 | Waiting for a reply, ineligible target, invalid suggestion or incomplete verification |
| 3 | File, tool or direct provider failure, or contradictory evidence |

The diagnostic has no release authority. Keep both comparison results. If you adopt an edit, review it separately and run `compare` on the actual files. A model, source digest or reviewer approval associated with the old code cannot authorize the new code. See [decision 0058](decisions/0058-rust-advice.md).

## Audit a saved suggestion

Keep the complete saved report and the original suggestion separately. For an authorized session, retain the raw reply privately. For a direct request, keep an independent copy of the `advice` object when the report is first produced. The following offline example uses the synthetic recording. Run from the repository root in Bash with the release binary, Z3, Rust, a native linker and jq on PATH.

```bash
set -eu
work=$(mktemp -d)
args=(--spec examples/fees/spec.json --base examples/fees/before.rs
      --candidate examples/fees/threshold.rs --id FEE-01
      --recorded examples/agents/rust-advice.json)
parallax advise-rust "${args[@]}" > "$work/saved.json"
parallax advise-rust "${args[@]}" --audit "$work/saved.json" > "$work/audit.json"
jq '{exit_code, saved_exit_code, before: .original.saved_decision,
     after: .replacement.saved_decision, witnesses_replayed}' "$work/audit.json"
```

Expect the original failure, a passing replacement and one compiled counterexample replayed against the replacement. The audit checks the recorded suggestion, recomputes the operator location, rebuilds both source comparisons and runs every original violation on the edited functions. The source files stay unchanged. No provider is started. The same target ID, exact original sources, specification and query budget are required. The suggestion is compared as a validated JSON object, so property order and formatting may differ.

Read `exit_code` and `saved_exit_code` separately. The former is 0 when all checks agree, 2 for invalid or incomplete evidence and 3 for file errors, tool failures or contradictions. The latter describes the saved diagnostic. A failing edit or a missing approval can replay successfully. Check the saved outcome only after successful replay. A pending request, failed provider call or inconclusive source comparison lacks a complete pair to audit.

Keep the report under 16 MiB, each Rust source at most 16 KiB, the specification at most 1 MiB and the suggestion at most 64 KiB. The [audit](decisions/0068-rust-advice-replay.md) checks consistency. It cannot establish provider identity, certify the explanation or authenticate an unprotected recording. Only the existing release check on the actual adopted files can support a release.

## Focus the advisor on a compiled example

Use `--focus-witness` with an existing session to exclude changes that cannot solve the reported input. This example uses Bash and jq after a release build with Z3, Rust and a native linker. It creates a temporary copy of the [chained fee function](../examples/fees/chained.rs) and breaks the first discounted cent.

```bash
set -eu
work=$(mktemp -d)
sed 's/amount < 40/amount <= 40/' examples/fees/chained.rs > "$work/candidate.rs"
args=(advise-rust --spec examples/fees/spec.json --base examples/fees/before.rs
      --candidate "$work/candidate.rs" --id FEE-02 --session "$work" --focus-witness)
status=0
parallax "${args[@]}" > "$work/request.json" || status=$?
test "$status" = 2
jq -e '.status == "awaiting_response" and .role == "rust_advisor"' "$work/request.json"
jq -r .prompt "$work/request.json" | tail -1 | jq '{threshold_results, options}'
```

The compiled example reaches the first two comparisons and skips the third. Expect `threshold_results` equal to `[true,true,null]`. Each entry of `options` lists permitted replacements for that original threshold index. A skipped comparison has an empty list. Index 1 permits `<`, `>` and `!=` because all three exclude equality. Only the complete check can distinguish edits that break other amounts.

Follow the [session exchange](agents.md#work-in-an-existing-codex-session), then repeat the command with the same arguments. A suggestion outside the list returns exit 2 with no replacement. An empty set across every site stops before session lookup or direct login, preserving the original failure with exit 2. The focus option also works with explicit `--codex` and keeps the existing request limit. It does not apply to recordings or audits. See [decision 0074](decisions/0074-focused-advice.md).
