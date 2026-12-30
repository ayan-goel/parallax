# Audit a restricted Rust comparison

The current frontend is [`0.1.0+chains.1`](decisions/0067-chained-guards.md). Older `0.1.0+guards.1` and `0.1.0+branches.1` reports use their original [predicate grammars](decisions/0057-rust-guards.md) on replay. Recheck both revisions under the same frontend for comparable history entries.

Use the exact original specification, baseline and candidate files. Supply a plain JSON report from [`compare`](fees.md#milestone-3--restricted-rust-comparison), the same Rust toolchain and Z3 version, and the original `--timeout-ms` (5,000 by default). Run the example from the repository root with the release binary on PATH.

```sh
set -eu
work=$(mktemp -d)
set -- --spec examples/fees/spec.json --base examples/fees/before.rs \
  --candidate examples/fees/threshold.rs
status=0
parallax compare "$@" --format json > "$work/pair.json" || status=$?
test "$status" = 1
parallax replay-evidence "$@" --report "$work/pair.json"
parallax replay-evidence "$@" --report "$work/pair.json" --format json \
  > "$work/audit.json"
```

The original comparison failed FEE-01. The audit should return 0, retain the saved failure, replay ten solver queries and confirm six compiled observations. The five guards each have a satisfying assignment. The failing assertion adds a sixth assignment. With `after.rs`, expect a successful comparison and five compiled observations.

## Read the result

The JSON diagnostic has target `source_evidence_replay` and version 1. Check `exit_code` and `diagnostic` before using any individual field.

- `report_sha256` identifies the exact bytes of the whole saved report. `inputs_match` checks the original three inputs, including comments and whitespace.
- `model_audit` contains the [model audit](model-format.md#replay-a-saved-verification) of the nested report after JSON reserialization. Its digest identifies that representation. The audit checks the regenerated model, caller-supplied timeout, normalized witnesses and fresh Z3 answers. It can be absent if an earlier check fails.
- `integrity` covers the source metadata, translation, ordered results, decision, recorded observations, compiler identity, flags and harness digest. `compiled_replays` counts fresh observations. `compiler_agreement` compares the new compiled values to the regenerated expectations. Read all three together. A saved compiler identity mismatch invalidates replay even when a new harness ran.
- `saved_decision` reports what the document claimed. An invalid document cannot substantiate this claim. `release_authority` is always false.

Exit 2 indicates invalid, unsupported or inconclusive evidence. Exit 3 indicates tool or I/O failure or a contradiction found during replay. A successful replay of a failing comparison preserves its violation.

## Scope and trust

For standalone `restricted_rust` v1 require conclusive model v1 evidence. Use [reviewed replay](reviewed-replay.md) for a retained `--baseline-spec` review and [Git replay](git-audit.md) for revision or CI reports. The report limit is 16 MiB, the specification limit 1 MiB and the restricted grammar accepts up to 16 KiB per source.

Only accepted tokens and normalized Boolean or u64 literals reach the [compiler harness](decisions/0015-restricted-rust.md). The saved report supplies no executable options. Rustc, the native linker, the frontend, Z3 and the interpreter remain trusted. Running the same checks again cannot prove compiler correctness or authenticate who produced the report. Preserve an independent trusted digest if you need to detect substitutions. See [decision 0038](decisions/0038-source-replay.md).
