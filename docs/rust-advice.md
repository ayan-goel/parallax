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

If FEE-02 still needs approval, the FEE-01 repair can prove all five claims and resolve the original compiled witness while leaving the release incomplete. Expect exit 2 and inspect the approval flags. [Replay requires conclusive compiled outcomes](decisions/0059-advisor-evidence.md) for every claim. Unknown or unsupported results prevent that replay.

| Exit | Meaning |
| --- | --- |
| 0 | The edited comparison passed and compiled replay agreed |
| 1 | The complete edited comparison still has an approved required violation |
| 2 | Waiting for a reply, ineligible target, invalid suggestion or incomplete verification |
| 3 | File, tool or direct provider failure, or contradictory evidence |

The diagnostic has no release authority. Keep both comparison results. If you adopt an edit, review it separately and run `compare` on the actual files. A model, source digest or reviewer approval associated with the old code cannot authorize the new code. See [decision 0058](decisions/0058-rust-advice.md).
