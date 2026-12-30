# Shorten a failing history

A delayed refund can be paid twice even after the worker has recorded completion. The [delivery fixture](../examples/delivery/README.md) shows this at event 15 in a 17-event history. Searching for any duplicate payment can yield a much shorter history that omits completion. Use `trace --reduce` to preserve the exact failing event and the modeled state it saw.

Run from the repository root in Bash with the release binary and jq on PATH. No solver, compiler or agent is needed at runtime.

```bash
set -eu
d=examples/delivery
work=$(mktemp -d)
args=(trace --spec "$d/spec.json" --model "$d/duplicate.json" --system "$d/system.json" --format json)
parallax "${args[@]}" --history "$d/history.json" --reduce > "$work/report.json"
jq '{status, failure_event, kept_events, last: .reduced.steps[-1].violated}' "$work/report.json"
jq -ce .history "$work/report.json" > "$work/repro.json"
parallax "${args[@]}" --history "$work/repro.json" > "$work/replayed.json"
jq -e --slurpfile saved "$work/report.json" \
  '.steps[-1].evaluation == $saved[0].original.steps[14].evaluation' "$work/replayed.json"
```

Expect `reproduced`, failure event 15 and retained events 1, 4, 6, 12, 13, 14 and 15. Event 6 issues the first credit, 12 queues a retry, 13 and 14 acknowledge and complete it, and 15 delivers the late duplicate. DLV-05 fails with `confirmed` already 60 and a new credit of 60. The original and reduced step indices differ. All retained inputs, outputs, observations, violations and invariant results agree. Reserializing a history with different whitespace can change its digest.

## Read the result

The `trace_reduction` v1 JSON includes the original trace, original one-based failure event and retained event numbers, a replayable `history` and a fresh `reduced` trace. Zero denotes a failed reset. The result never grants release authority.

| Status | Exit | Interpretation |
| --- | ---: | --- |
| `reproduced` | 0 | The first required violation or false invariant recurs on the retained history. |
| `no_failure` | 0 | No qualifying failure was observed. There is no reduced history. |
| `incomplete` | 2 | A required guard or invariant was undefined, or a successor stopped execution. Keep the original evidence, even for problems after an earlier violation. |
| `replay_mismatch` | 3 | Independent replay disagreed. Do not use a reduction. |

Invalid inputs return 2 and file errors return 3. The original 1 MiB input, 256-event and 32,768-observation limits apply. The JSON can include two complete traces. Keep both private.

## What is shortest

The reducer may discard a run of events only if the entire declared state at the next retained event is unchanged. The result uses the fewest original events in order under that restriction. It keeps the original failure's input and output values. It never synthesizes new event payloads.

Earlier discarded events can have emitted observations that do not persist in state. Always use `original` for totals and incident chronology. For the shortest example of **any** failure over a chosen set of events, use [bounded search](decisions/0022-bounded-search.md). See [decision 0078](decisions/0078-trace-reduction.md).
