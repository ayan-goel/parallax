# Check a graph and its selected Rust sources

Use `check-graph-sources` to answer three questions in one local run. Does the [modeled graph](../examples/graph/README.md) pass? Does the selected [caller](rust-calls.md) pass the expected values to every helper? Does each [Rust function](rust-helper.md) implement the modeled body on the contract's domain?

Run in Bash from the repository root with the release binary, Z3, Rust, a native linker and jq on PATH.

```bash
set -eu
d=examples/graph
work=$(mktemp -d)
args=(check-graph-sources --graph "$d/payment.json" --caller "$d/caller.rs"
      --helper "MERCHANT=$d/helpers/merchant.rs" --helper "RESERVE=$d/helpers/reserve.rs"
      --helper "SUM=$d/helpers/sum.rs")
parallax "${args[@]}" --helper "CAP=$d/helpers/cap.rs" > "$work/check.json"
jq -e '.exit_code == 0 and .graph.decision == "pass" and .caller.matches and
       (.helpers | keys == ["CAP","MERCHANT","RESERVE","SUM"]) and
       (.helpers | all(.[]; .check.exit_code == 0)) and
       .caller_executed == false and .release_authority == false' "$work/check.json"

sed 's/{ 10_000 }/{ 9_999 }/' "$d/helpers/cap.rs" > "$work/wrong.rs"
status=0
parallax "${args[@]}" --helper "CAP=$work/wrong.rs" > "$work/fault.json" || status=$?
test "$status" = 1
jq -e '.graph.decision == "pass" and .caller.matches and .helpers.CAP.check.exit_code == 1 and
       (.helpers.CAP.check.observations | any(.[]; .purpose == "violation" and
          .compiled == "9999" and .modeled == "10000"))' "$work/fault.json"
```

The graph and caller are unchanged in the second run. The compiled CAP returns one cent less than its modeled result for an input over 10,000. This violates the helper comparison regardless of whether the caller's final total would satisfy a weaker guarantee.

## Choose files and read the result

Supply the graph and caller plus one `--helper ID=PATH` for each distinct contract, in any order. IDs are case sensitive. A graph name never supplies a file path. Invalid, duplicate, extra or missing selections stop before reading helpers. Use files of at most 1 MiB. Source syntax is limited to 16 KiB per file. The graph must meet the single direct return restriction of caller inspection. Set `--timeout-ms` to change the 5,000 ms budget per query.

In the `rust_graph_sources` v1 diagnostic, read each part independently.

- `graph` retains the fresh [graph report](graph-replay.md) with refinement enabled. Every implementation and precondition is checked separately. A failed abstract caller triggers an exact check of the modeled bodies. Both attempts remain visible.
- `caller` records argument order, locations, dependencies and mismatches. The command never compiles the caller. Its spelling does not establish external name resolution.
- `helpers` maps each contract ID to every site in lexical order and one complete helper check, using the first site. Graph validation requires identical contracts and modeled bodies for repeated calls. The helper comparison covers all admitted formal inputs, so it is independent of call positions.
- `conflicts` lists contract IDs with both a proof and a refutation of the same modeled implementation claim. The Rust equality is a separate obligation. Its failure alone is a source discrepancy.

Exit 3 has priority for execution failures, translation disagreements or conflicting implementation results. Next, exit 1 retains a model failure or an approved helper check with a refutation. Exit 2 covers wiring differences, unsupported sources, incomplete checks and pending approvals. Exit 0 requires a matching caller and successful graph and helper checks. Invalid selection or graph input returns 2 with a diagnostic on stderr. An unreadable or over-limit file returns 3.

Keep the exact files and protect the graph separately. The report binds contents by digest. It neither follows module imports nor establishes which functions a built crate links. The helper harnesses execute only individual restricted functions. No release authority follows. See [decision 0087](decisions/0087-graph-sources.md).

## Replay the entire selection

Continue in the same Bash session with the original files, compiler, solver and query budget. Repeat the exact helper selection for the faulty run.

```bash
parallax "${args[@]}" --helper "CAP=$work/wrong.rs" --audit "$work/fault.json" > "$work/audit.json"
jq -e '.target == "rust_graph_sources_replay" and .exit_code == 0 and .saved_exit_code == 1 and
       (.graph_audit.stages | length == 9) and (.helper_audits | length == 4) and
       .helper_audits.CAP.compiled_replays == 3 and .release_authority == false' "$work/audit.json"
```

A successful replay reproduces the check, including its original failure. The original outcome is available in `saved_exit_code` only after all checks succeed. A wiring mismatch or pending approval can likewise reproduce with a saved exit of 2. Missing source evidence, a timeout or an unsupported helper cannot count as a complete audit.

The [v1 replay](decisions/0088-graph-sources-replay.md) compares the entire caller inspection and the exact contract-to-site lists. It then checks every [graph stage](graph-replay.md) and every [helper observation](rust-helper.md#audit-a-saved-helper-check) with fresh execution. It stops at the first unsuccessful audit and retains prior results. The outer digest identifies the supplied report bytes. Nested digests cover reserialized records. Keep reports within the 16 MiB replay limit. An invalid or incomplete record returns 2. File or tool errors and contradictions with fresh execution return 3. No proof store, provider or external source lookup is involved.

## Check a candidate commit under a protected graph

Select `--base` for the graph and `--candidate` for every Rust file. Use full commit IDs, HEAD or exact `refs/...` names. Pass repository-relative paths. For renamed functions supply their new candidate paths. The optional `--repo` names the local repository root and defaults to the current directory. A saved report for `--audit` stays a local file.

Run the following from the repository root with Bash, Git, jq and the release tools on PATH. The example uses the same commit for both roles so it works on a clean clone of this revision.

```bash
set -eu
d=examples/graph
work=$(mktemp -d)
commit=$(git rev-parse HEAD)
git_args=(check-graph-sources --repo . --base "$commit" --candidate "$commit"
          --graph "$d/payment.json" --caller "$d/caller.rs"
          --helper "CAP=$d/helpers/cap.rs" --helper "MERCHANT=$d/helpers/merchant.rs"
          --helper "RESERVE=$d/helpers/reserve.rs" --helper "SUM=$d/helpers/sum.rs")
parallax "${git_args[@]}" > "$work/git.json"
jq -e --arg id "$commit" '.version == 2 and .git.graph.commit == $id and
       .git.caller.commit == $id and (.git.helpers | all(.[]; .commit == $id)) and
       .git.helpers.CAP.sha256 == .helpers.CAP.check.source_sha256' "$work/git.json"
parallax "${git_args[@]}" --audit "$work/git.json" > "$work/git-audit.json"
jq -e '.version == 2 and .exit_code == 0 and .saved_exit_code == 0 and
       (.helper_audits | length == 4)' "$work/git-audit.json"
```

The v2 report includes `git.graph`, `git.caller` and `git.helpers`. Each identity records the resolved commit, literal path, blob ID and content digest. Use the recorded commit IDs for replay after a branch moves. Even byte-identical files at different paths or commits have distinct identities. Both check and replay ignore working-tree edits and the candidate's graph. The caller still supplies the trusted base, source mapping and local repository.

Git mode reads regular files through the [local revision reader](revisions.md). Missing commits, paths, symlinks or invalid selections return 2. Git and file errors return 3. Neither falls back to the working tree. Omit all Git flags to keep v1 local checks. Each audit requires the corresponding mode. See [decision 0089](decisions/0089-committed-graph-sources.md).
