# Audit a saved single-call comparison

Use this diagnostic to check a [single-call contract](decisions/0016-composition.md) report against the original contract, callee and caller. Save the entire JSON returned by `compose`, including the two prerequisite checks. Use the same Parallax and Z3 versions and the original per-query budget. Each input can be up to 1 MiB and the saved report up to 16 MiB.

## An abstract violation resolved by refinement

Run these Bash commands from the repository root with the release binary and Z3 on PATH.

```bash
set -eu
work=$(mktemp -d)
d=examples/contracts
pair=(--contract "$d/contract.json" --callee "$d/callee.json" --caller "$d/exact.json")
parallax compose "${pair[@]}" --refine --format json > "$work/refined.json"
parallax replay-evidence "${pair[@]}" --refine --report "$work/refined.json" --format json
```

The contract permits a partial allocation. The caller requires the entire allowance to be consumed. Look for these four entries in `stages`.

| Stage | Saved decision | Interpretation |
| --- | --- | --- |
| `callee` | pass | The implementation respects the contract. |
| `precondition` | pass | Every call meets the input restriction. |
| `abstract_caller` | fail | An allowed partial grant can leave a positive remainder. |
| `concrete_caller` | pass | This implementation grants the entire allowance. |

The saved decision is `pass`. The audit exits 0 after replaying eight queries in this example. Omitting `--refine` during replay rejects the extra concrete stage. The flag changes which evidence is required only for an abstract failure. A v1 report cannot otherwise distinguish the original refinement setting.

## A failing verification can replay successfully

Continue in the same shell.

```bash
bad=(--contract "$d/contract.json" --callee "$d/broken.json" --caller "$d/caller.json")
status=0
parallax compose "${bad[@]}" --format json > "$work/broken.json" || status=$?
test "$status" = 1
parallax replay-evidence "${bad[@]}" --report "$work/broken.json"
```

The original decision remains `fail`. Both prerequisites are checked, and the blocked caller manifest must match. The diagnostic exits 0 when this evidence is consistent. Similarly, a confirmed abstract refutation without refinement reproduces a saved `incomplete` decision. No replay can authorize release.

## Limits and interpretation

- Supply `--timeout-ms` for a nondefault original budget. The default is 5,000 ms per query. Replay never consults a proof store, even for a reused abstract proof.
- [Audit v1](decisions/0039-composition-replay.md) reports the SHA-256 of the original report and each supplied input, the expected settings and one [model audit](decisions/0025-evidence-replay.md) per attempted stage. Nested report digests use compact reserialization. Check the outer exit first. A valid stage cannot repair an inconsistent wrapper.
- Invalid evidence, missing stages and inconclusive checks exit 2. Replay stops at the first failed audit. File errors, solver failures and contradictory definitive answers exit 3. The input digests and solver replay cannot establish authorship, historical timing or independent certificate validation.
