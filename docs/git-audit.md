# Audit a saved Git or CI comparison

Run `parallax revisions --audit FILE` with the selection you trust for a [Git comparison](revisions.md). Include `--ci` only for a saved [CI envelope](ci.md). An audit checks whether the original comparison can be reproduced. A failure that replays correctly still means the software change violated its requirements.

## Reproduce the threshold regression

Run these commands from the repository root with Git, the release binary, Z3, Rust and a native linker on PATH. This example uses two paths at one immutable commit. For a pull request, use the protected base and candidate commit IDs from the trusted job.

```sh
set -eu
work=$(mktemp -d)
commit=$(git rev-parse HEAD)
set -- --base "$commit" --candidate "$commit" \
  --spec examples/fees/spec.json --path examples/fees/before.rs \
  --candidate-path examples/fees/threshold.rs
status=0
parallax revisions "$@" --ci > "$work/ci.json" || status=$?
test "$status" = 1
parallax revisions "$@" --ci --audit "$work/ci.json"
```

Expect `saved_decision` equal to `fail`, `inputs_match` and `ci_matches` true, and audit exit 0. The source audit checks ten solver queries and six compiled observations, including the FEE-01 violation. Omit `--ci` on **both** commands for an ordinary Git report. In that mode `ci_matches` is null.

## Read the evidence

- Supply the original selectors, paths and query budget yourself. Use the same Git objects, frontend, compiler and solver versions. A moved ref can invalidate the original report even if every selected blob stayed the same. The candidate policy and working tree play no role.
- The JSON diagnostic `git_evidence_replay` v1 includes the exact report digest, original claimed decision, query budget, input match and nested [source audit](source-replay.md). That nested digest covers the compact reserialization of the comparison. CI checks rebuild the summary, annotations and replay arguments from the audited comparison. A null check indicates it did not run.
- Check the audit exit before relying on individual fields. Exit 0 means consistent evidence, exit 2 invalid or inconclusive evidence or unresolved Git inputs, and exit 3 a file, tool or execution error or a contradictory result. A rejected audit can still contain a claimed decision or successful earlier checks.
- The report limit is 16 MiB, the manifest limit 1 MiB and the restricted Rust limit 16 KiB per function. Only v1 Git or CI reports with replayable source comparisons are supported. Unsupported syntax, absent comparisons and incomplete solver evidence cannot be certified by this diagnostic.

The diagnostic always returns `release_authority` false. Never publish annotations or execute arguments from a downloaded report. A matching digest cannot authenticate the author, the repository or approval of a policy. See [decision 0047](decisions/0047-git-audit.md).
