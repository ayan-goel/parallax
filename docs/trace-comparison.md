# Compare two models on the same event history

A refund loses its receipt during cleanup. The customer sees a second payment one event later. A [reduced trace](trace-reduction.md) ends at the first failure, so it omits that payment. Compare the full history before and after an edit to see both events.

Run in Bash from the repository root with the release binary and jq on PATH. No solver, compiler or provider is needed for the comparison.

```bash
set -eu
d=examples/receipt-retirement
args=(trace --spec "$d/spec.json" --system "$d/system.json" --model "$d/closed-only.json")
parallax "${args[@]}" --replacement "$d/safe.json" --history "$d/backlog.json"
parallax "${args[@]}" --replacement "$d/safe.json" --history "$d/backlog.json" --format json |
  jq -e '.status == "original_only_failed" and .original_failure == 5 and
         .first_output_changes.next_receipt.event == 5 and
         .first_output_changes.credit == {event:6,before:"40",after:"0"} and
         .replacement_failure == null and .release_authority == false'
for h in backlog open; do
  parallax "${args[@]}" --replacement "$d/empty-only.json" --history "$d/$h.json" --format json |
    jq '{status, original_failure, replacement_failure, first_output_changes}'
done
```

The [safe replacement](../examples/receipt-retirement/README.md) keeps the receipt at event 5. Event 6 consumes the old request without paying it. The original issues another 40 cents. In the last two runs the replacement requires only an empty queue. It avoids the old duplicate on the backlog history but admits a second credit on a later retry in the open history. Run [a stateful repair check](strategy.md#include-state-invariants-in-a-proposed-edit-or-split) to check all modeled inputs.

## Read the comparison

Each model starts from its own reset with the same constants and events. Event 0 is reset. Event numbers thereafter start at 1. A failure is a false reset or successor invariant or an observed required violation. Approval flags do not suppress observations of draft claims.

The v1 `trace_comparison` retains both traces and their input identities. `first_difference` is the earliest observed difference in initial state or a declared output. Each `first_output_changes` entry records the first different value of that output, including a null for undefined arithmetic. Read the full traces for subsequent differences. The two failure fields can differ even when the same claim fails in both runs.

| Status | Meaning on this history |
| --- | --- |
| `original_only_failed` | Only the original showed a failure. |
| `replacement_only_failed` | Only the replacement showed a failure. |
| `both_failed` | Each showed at least one failure. Their causes may differ. |
| `neither_failed` | No failure was observed. Outputs may still differ. |
| `incomplete` | A required guard or invariant was undefined, or a successor was unavailable. Inspect both traces. |

A complete comparison exits 0 even when a violation is observed. Invalid or incomplete work exits 2. File errors exit 3. Only the common observed prefix contributes differences if execution stops. The original 1 MiB per file, 256 events and 32,768 observations per trace limits apply. The two full traces can include sensitive inputs. Keep them private. The command cannot grant release authority, establish a general repair, or be combined with `--reduce`. See [decision 0093](decisions/0093-trace-comparison.md).
