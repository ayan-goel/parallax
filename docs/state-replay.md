# Replay a state invariant proof

Keep the original specification, transition model, system and complete JSON from `induct`. The system identifies which inputs persist, which represent events and what must hold in every modeled state. The saved report also contains two generated obligations. An auditor needs the original system to check that these are the right obligations.

## Reproduce a duplicate credit

Run in Bash from the repository root after building the release binary. Z3 must be on PATH.

```bash
set -eu
p=./target/release/parallax
d=examples/refunds
work=$(mktemp -d)
for name in correct double; do
  args=(--spec "$d/spec.json" --model "$d/$name.json" --system "$d/system.json")
  status=0
  "$p" induct "${args[@]}" --format json > "$work/$name.json" || status=$?
  if [ "$name" = correct ]; then
    test "$status" -eq 0
  else
    test "$status" -eq 1
  fi
  "$p" replay-evidence "${args[@]}" --report "$work/$name.json" --format json
done
```

Both audits should exit 0 after 18 solver queries each. Read `saved_decision` to tell the passing model from the failing one. The faulty model preserves the money invariant while breaking REF-05. Replay confirms the original counterexample. Use the [two-event history](../examples/refunds/README.md) to see how the failure arises from reset. A refuted induction step alone can involve an unreachable state.

## What the audit establishes

- Supply byte-identical files and the original per-query budget with `--timeout-ms` if different from 5,000. Use the same Parallax and Z3 versions. Reports are limited to 16 MiB. Each input and the regenerated specification must fit within 1 MiB.
- The v1 `state_evidence_replay` result identifies the saved report by digest. `inputs_match` checks the three original input digests. The verifier reconstructs reset and successor substitutions from the supplied system. It checks the embedded system and exit code against the selected v1 or v2 report layout.
- Read `model_audit` for verification of the expanded specification, saved witnesses and replay of the regenerated solver queries. Its spec digest refers to the expanded manifest. It can be null when an earlier check fails.
- Exit 2 covers malformed, inconsistent or inconclusive evidence. Exit 3 covers execution failures, file errors and contradictory solver answers. No replay result has release authority. The [trust assumptions](decisions/0056-state-replay.md) include the same substitution code and solver as the original run.

## Reuse proofs under one fixed system

Use `induct --cache-dir DIR` only with a [trusted private local directory](incremental-verification.md#3-reuse-only-validated-evidence). The v2 state report uses isolated per-claim verification. Even a formatting-only change to the system file gives every claim a different cache key. A plain model proof cannot fill a state entry, including if it verifies exactly the same expanded specification. Ordinary `induct` still runs fresh and emits v1.

Run from the repository root in Bash with the release binary, jq and Z3 on PATH.

```bash
set -eu
work=$(mktemp -d)
d=examples/receipt-retirement
inputs=(--spec "$d/spec.json" --system "$d/system.json")
parallax induct "${inputs[@]}" --model "$d/safe.json" --cache-dir "$work/cache" --format json > "$work/initial"
for mode in cached forced; do
  flags=(--cache-dir "$work/cache")
  if [ "$mode" = forced ]; then flags+=(--fresh); fi
  status=0
  parallax induct "${inputs[@]}" --model "$d/closed-only.json" "${flags[@]}" \
    --format json > "$work/$mode" || status=$?
  test "$status" = 1
done
jq -e '.version == 2 and .report.cache.reused == 9 and .report.cache.solver_calls == 4' "$work/cached"
jq -e '.report.cache.reused == 0 and .report.cache.solver_calls == 22' "$work/forced"
parallax replay-evidence "${inputs[@]}" --model "$d/closed-only.json" --report "$work/cached" --format json |
  jq -e '.saved_decision == "fail" and .model_audit.queries_replayed == 22'
```

The [cleanup change](../examples/receipt-retirement/README.md) invalidates RET-05 and IND-STEP. Both fail on the changed implementation. The remaining nine claims match the previous proofs. The `--fresh` flag requires a store and recomputes every query, including hits. A cached proof always retains its original model and expanded specification digests in the cache record. Refutations are never reused as proofs.

The replay command never opens the store. Supply the original inputs and budget as for v1. It reconstructs the exact system-specific keys, checks saved assignments and reissues every query. The replay diagnostic remains v1. History archives support both versions. Treat a switch between v1 and v2 or between normal and forced v2 as a settings change. See [decision 0095](decisions/0095-state-cache.md).

[Measure repeated state changes](state-cache.md) across the synthetic inventory before drawing conclusions about performance.
