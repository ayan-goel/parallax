# Compare Rust calls with a typed graph

Use `inspect-calls` to check a selected Rust caller against the intended wiring of a [typed graph](../examples/graph/README.md). It compares the names and order of the values passed to each helper, including repeated uses. It never builds or executes the supplied Rust.

Run in Bash from the repository root with jq and the release binary on PATH. Neither Z3 nor a compiler is needed for this inspection.

```bash
set -eu
d=examples/graph
work=$(mktemp -d)
parallax inspect-calls --graph "$d/payment.json" --source "$d/caller.rs" > "$work/good.json"
jq '{matches, calls, edges, returned}' "$work/good.json"
sed 's/SUM(merchant, reserve)/SUM(reserve, merchant)/' "$d/caller.rs" > "$work/swapped.rs"
status=0
parallax inspect-calls --graph "$d/payment.json" --source "$work/swapped.rs" > "$work/changed.json" || status=$?
test "$status" = 2
jq '{matches, differences}' "$work/changed.json"
```

The [example](../examples/graph/caller.rs) passes one cap to two different helpers. Four calls and four directed edges match. Reversing SUM's arguments retains every edge. The list of arguments changes, so the diagnostic identifies the `combined` site. This difference alone cannot establish an incorrect total.

## Supported caller

Supply one `pub fn` with 1–16 parameters in graph order. Use their exact names and types. Explicit input and result types are `bool` or `u64`. Use 1–16 direct calls. Each immutable local binding makes exactly one call. Use the graph site name as the local variable and the contract ID as the helper identifier. Arguments are names of inputs or earlier call results. Return a single local by name or invoke the last helper directly as the tail expression. For a direct return the graph supplies the final site name. The report marks this with `implicit_return_site: true`. The helper and every argument still come from source. The graph must have one output and a single binding returning a call result directly.

The caller can order independent calls differently from graph declaration order. No macros, imports, qualified paths, nested calls, recursion, arithmetic, assignments, conditional calls, additional functions or implicit return conversions. Function and parameter names cannot hide helper identifiers. The same 16 KiB source and 16-level delimiter bounds apply as for other Rust inspection. The graph limit is 1 MiB.

## Interpret the report

The v1 `rust_call_inspection` diagnostic binds both exact byte streams. `calls` follows physical source order. The helper's first token has one-based line and column coordinates. Each entry records its site, contract and ordered arguments. `edges` contains unique producer and consumer pairs between call sites. Caller input names stay in the argument lists. `returned` identifies the final call result.

- Exit 0 indicates matching wiring. The helper bodies, external name resolution, compiler behavior and contracts still require verification. `full_check_required` stays true.
- Exit 2 indicates a difference or unsupported input. Look for `extra`, `missing`, `contract`, `arguments` and `return` differences. Invalid typing, a missing helper, a cycle or unrecognized syntax yields a diagnostic without a partial call list.
- Exit 3 covers file errors, including a file beyond the CLI's 1 MiB read limit.

The comparison treats helper names as explicit references to model contracts. The graph supplies their signatures. A function with the same spelling could have different behavior in a real crate. No conclusion about implementation correctness, side effects, source coverage, alias resolution or release approval follows. Run `graph` separately on the complete reviewed model. [Decision 0082](decisions/0082-rust-call-wiring.md) describes the boundary.

## Check both callers from Git

Add `--caller PATH` to [module discovery](assembly.md#compare-committed-modules) to check both committed caller sources against their respective assembled graphs. Use `--candidate-caller PATH` for an explicit rename. Continue to supply the authoritative base wiring and module paths separately. The candidate source cannot supply model policy.

Run from the repository root in Bash with the release binary, Git, Z3 and jq on PATH. Use the same commit twice for this unchanged example. Use two fixed commit IDs to check a change.

```bash
set -eu
work=$(mktemp -d)
commit=$(git rev-parse HEAD)
d=examples/assembly
parallax discover-revisions --base "$commit" --candidate "$commit" \
  --wiring "$d/wiring.json" --module "$d/cap.json" --module "$d/merchant.json" \
  --module "$d/reserve.json" --module "$d/sum.json" \
  --caller examples/graph/caller.rs > "$work/committed.json"
jq -e '.version == 2 and .base_caller.inspection.matches and
  .candidate_caller.inspection.matches and
  .candidate_caller.inspection.graph_sha256 == .discovery.after.graph_sha256 and
  .discovery.after.decision == "pass" and .release_authority == false' "$work/committed.json"
```

In `git_dependency_discovery` v2, inspect `base_caller` and `candidate_caller`. Each source entry includes the selected commit, path, blob and digest plus a local wiring inspection. Missing or unsupported source and changed arguments produce exit 2. A tool error takes priority with exit 3. A missing module prevents assembly and leaves the two inspections null. Once both graphs have been checked, a missing caller cannot erase those reports. The other side remains visible.

A graph can pass under protected wiring even when the candidate Rust code uses different arguments. Check the outer exit, both inspections and both model decisions. As with v1, a complete diagnostic may show a failing model. The v2 outer `full_check_required` flag always stays true. No helper bodies or Rust name resolution have been verified. Omitting the caller options preserves v1. See [decision 0083](decisions/0083-committed-callers.md).

To investigate a selected implementation, [check its Rust helper](rust-helper.md) against that site’s declared model and contract.
