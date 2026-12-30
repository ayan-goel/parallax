# Replay evidence across a call graph

Use the exact original v1 graph file, the same engine and solver versions and the original per-query budget. A graph report can contain many nested verification attempts. Keep the full JSON, including failed stages, even if the final decision passes after refinement.

```sh
set -eu
work=$(mktemp -d)
graph=examples/graph/payment.json
parallax graph --graph "$graph" --format json > "$work/payment.json"
parallax replay-evidence --graph "$graph" --report "$work/payment.json"
```

Run from the repository root with a release build and Z3 on PATH. Expect nine stages and a saved pass. Look for a separate callee and precondition check at each of the four sites, followed by the abstract caller. The precondition for `combined` depends on the two shares and their shared cap. Reordering the saved calls, dropping that transitive dependency or deleting an obligation invalidates replay.

## Preserve the original choices

- Supply `--refine` if the original run used it. Only a failed abstract caller can trigger inlining. The v1 wrapper cannot distinguish the setting when the abstract caller passed or was blocked. A successful refinement keeps both attempts visible.
- Use `--timeout-ms` to supply the original query budget when it differs from 5,000. Keep the exact bytes. A graph is limited to 1 MiB and a report to 16 MiB.
- A saved implementation or site failure still requires all remaining sites to be present. An audit that reproduces the failure can exit 0. Inspect `saved_decision` in addition to `exit_code`. If the original prerequisites blocked the caller, the saved list of blocked requirements must be complete.
- Cached abstract proofs are checked again without a proof store. Solver agreement does not confirm when or where a cache entry was created.

## Diagnostic output

Use `--format json` for `graph_evidence_replay` v1. The result identifies both input files by digest, the expected settings, original decision and each attempted [model audit](model-format.md#replay-a-saved-verification). Nested model digests identify the reserialized reports. Stage names are derived from the validated graph, such as `capped.precondition`. A missing or malformed stage stops replay. Earlier stage results remain visible and the audit cannot succeed. Exit 2 covers invalid and inconclusive evidence. Exit 3 covers execution failures or contradictions. Replay grants no release authority and cannot authenticate who supplied an input.

## Replay a graph with repeated implementations

Use Bash, jq and the same local build. Add a second call to the cap after summing the allocations. Its concrete arguments come from the whole diamond. Its implementation is unchanged.

```bash
set -eu
work=$(mktemp -d)
jq '.calls += [(.calls[] | select(.name == "capped") |
     .name = "rechecked" | .arguments = ["combined"])]' \
  examples/graph/payment.json > "$work/repeat.json"
parallax graph --graph "$work/repeat.json" --share-callees --format json > "$work/graph.json"
jq -e '.version == 2 and .callee_origins == {"rechecked":"capped"}' "$work/graph.json"
parallax replay-evidence --graph "$work/repeat.json" --share-callees \
  --report "$work/graph.json" --format json > "$work/replay.json"
jq -e '.exit_code == 0 and (.stages | length) == 11' "$work/replay.json"
```

The verifier shares only the passing CAP implementation proof. It still checks all five preconditions. The original check uses 22 queries. The audit reruns all 24 queries and checks that the evidence at `rechecked` matches `capped`. Both commands require the flag for v2. Omit it for v1. See [decision 0065](decisions/0065-shared-callees.md).
