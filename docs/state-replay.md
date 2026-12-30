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
- The v1 `state_evidence_replay` result identifies the saved report by digest. `inputs_match` checks the three original input digests. The verifier reconstructs reset and successor substitutions from the supplied system. It checks the embedded system and exit code against the fresh v1 report layout.
- Read `model_audit` for verification of the expanded specification, saved witnesses and replay of the regenerated solver queries. Its spec digest refers to the expanded manifest. It can be null when an earlier check fails.
- Exit 2 covers malformed, inconsistent or inconclusive evidence. Exit 3 covers execution failures, file errors and contradictory solver answers. No replay result has release authority. The [trust assumptions](decisions/0056-state-replay.md) include the same substitution code and solver as the original run.
