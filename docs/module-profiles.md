# Check a reviewed Rust module

Use `check-module` for a separately reviewed source snapshot. The first supported revision is Hyperswitch `237fa3c701b91e2421d55fba4245e579705a170e`, Rust 1.94.1, `common_utils` with its v1 feature. The profile reads the original files in place. The ordinary 16 KiB source compiler does not accept modules or run Cargo on these inputs.

## Independent native observations

Use a trusted, unmodified checkout of that revision and its locked dependencies in a private offline environment. Set `HS` to the checkout and `work` to a fresh private directory. Run the following in Bash from the Parallax root. Build the two workspaces separately, with Rust 1.88 for Parallax. The upstream build needs its normal native dependencies, including OpenSSL development files. Do not run arbitrary checkouts as part of a proof.

```bash
set -eu
test "$(git -C "$HS" rev-parse HEAD)" = 237fa3c701b91e2421d55fba4245e579705a170e
test -z "$(git -C "$HS" status --porcelain)"
work=$(mktemp -d)
cargo build --offline --locked --release --workspace
(
  cd "$HS"
  export CARGO_TARGET_DIR="$work/build"
  cargo +1.94.1 test --offline --locked -p common_utils --features v1 --lib 'types::amount_conversion_tests::'
  cargo +1.94.1 test --offline --locked -p common_utils --features v1 --test percentage
)
deps="$work/build/debug/deps"
args=()
for name in common_utils common_enums serde_json; do
  libs=("$deps"/lib"$name"-*.rlib)
  test "${#libs[@]}" = 1
  args+=(--extern "$name=${libs[0]}")
done
rustc +1.94.1 --edition=2021 -L dependency="$deps" "${args[@]}" \
  tools/module_observations.rs -o "$work/observe"
"$work/observe" > "$work/native.json"
```

The [native fixture](../tools/module_observations.rs) links the original libraries and calls the selected public methods. It records outputs without importing any Parallax model or solver result. Keep its output separate from the formal specification. Passing a receipt from an untrusted source cannot establish which program ran.

## Identity and fallible returns

```bash
p=./target/release/parallax
"$p" check-module --root "$HS" --contract identity --observations "$work/native.json" > "$work/identity.json"
jq -e '.observations_match and .exit_code == 0 and
       (.verification.results | length == 3 and all(.[]; .outcome == "proven"))' "$work/identity.json"
```

The [three identity claims](../examples/module-contracts/identity.json) cover the constructor, accessor and both directions of the identity converter. Each i64 value corresponds to exactly one 64-bit pattern. The checked methods only wrap, return or project the same bits. The proof uses no unsigned approximation of signed arithmetic. The trait methods must return the success arm and preserve the payload. Neither reads the currency. Native execution independently checks one published amount. Other conversions do not inherit this universal claim.

## Interpretation and replay

Version 1 of `rust_module_check` includes the pinned input digests, selected method ranges, exact generated specification and model strings, the native observation file digest and a nested fresh model verification. `observations` gives the translated example values and `observations_match` compares them with the separately supplied record. The report cannot authorize release. Protect the source tree, toolchains and native record independently.

With jq, recover the exact generated solver inputs without adding a newline. This rechecks the nested proof only. Use the complete audit below to recheck source selection and observations.

```bash
jq -jr .specification "$work/identity.json" > "$work/spec"
jq -jr .model "$work/identity.json" > "$work/model"
jq .verification "$work/identity.json" > "$work/proof"
"$p" replay-evidence --spec "$work/spec" --model "$work/model" --report "$work/proof"
```

Each of the ten fixed input files is limited to 1 MiB. Native JSON is limited to 64 KiB. Changed or missing profile data cannot silently select another translator. Exit 0 requires matching observations and proven required claims. Exit 1 is a confirmed modeled refutation. Invalid or unsupported source, malformed evidence and incomplete verification return 2. File errors, execution errors or disagreement with a supplied observation return 3. The default timeout is 5,000 ms per query. See [decision 0107](decisions/0107-module-identity.md).

## Published amount conversions

After producing the native observations above, run the finite conversion profile.

```bash
"$p" check-module --root "$HS" --contract amounts --observations "$work/native.json" > "$work/amounts.json"
jq -e '.observations_match and .exit_code == 0 and
       (.verification.results | length == 7 and all(.[]; .outcome == "proven"))' "$work/amounts.json"
jq '.observations' "$work/amounts.json"
```

The [seven cases](../examples/module-contracts/amounts.json) use exactly 999,999,999 minor units. The three major-unit strings are `9999999.99` for USD, `999999.999` for BHD and `999999999` for JPY. The other cases cover three binary64 conversions and one minor-unit string. Each successful return must convert back to the original integer. The binary64 fields in the report are unsigned decimal strings encoding the exact bits.

The translator reads the currency match arms from the original enum module. It resolves trait delegates, wrapper constructors, projections, arithmetic directions, literal factors, success returns and supported formatting operations. It specializes the selected path for each input using the pinned decimal library and Rust floating-point and formatting primitives. The expected rows are separate from those calculations.

The solver sees an indexed table of computed values, with one feasibility and one violation query per reviewed case. The table has no defined output for any other index. The result establishes agreement **only on this finite domain**. It cannot prove that arbitrary amounts round-trip or that other currencies use the right scale. No external library implementation or floating-point theorem is verified. The profile assumes the selected library primitives behave as in the reviewed build. See [decision 0108](decisions/0108-amount-specialization.md).

## Published percentage constructor cases

The [ten constructor calls](../examples/module-contracts/percentage.json) include exact bit checks for six successes and the `InvalidPercentageValue` context for four rejections. Run this after the native fixture.

```bash
"$p" check-module --root "$HS" --contract percentage --observations "$work/native.json" > "$work/percentage.json"
jq -e '.exit_code == 0 and .observations_match and
       (.verification.results | length == 10 and all(.[]; .outcome == "proven")) and
       ([.observations[] | select(.ok == false)] | length == 4)' "$work/percentage.json"
```

The adapter checks the result alias and return arms, reads both inclusive floating-point bounds and examines the actual string operations used for decimal precision. It preserves the original text during validation, including trailing zeros. Parsing and precision operations use the local Rust standard library. Matching the accessor requires equal binary64 bits. Invalid input must produce the intended error context. Printable error attachments are outside the claim.

This profile covers direct calls to the constructor only. The separate upstream tests also exercise JSON deserialization. Those tests and the finite solver claims have different scope. See [decision 0109](decisions/0109-percentage-examples.md).

## The general percentage decision rule

```bash
"$p" check-module --root "$HS" --contract percentage-rule --observations "$work/native.json" > "$work/rule.json"
jq -e '.observations_match and .exit_code == 0 and
       (.verification.results | length == 3 and all(.[]; .outcome == "proven"))' "$work/rule.json"
```

The [rule contract](../examples/module-contracts/percentage-rule.json) covers every combination of parse success, binary64 bits, decimal-point presence, trimmed fractional byte length and u8 precision. It requires a successful result exactly for a parsed value in the inclusive range from 0 to 100 with adequate precision. The getter must preserve the exact bits on success. Rejection must carry the specified error context.

The profile derives the bounds, comparisons, separator and suffix operation from the same checked methods as the example profile. It assumes deterministic Rust parsing and the stated string primitives. Quantifying over all summaries includes combinations no string can produce. Thus the proof needs no assumption about which numerical values occur in normal traffic.

The proof starts after library parsing. It does not prove Rust's parser, convert a string to an exact mathematical decimal, establish JSON visitor behavior or verify arithmetic on an amount. Native agreement covers the ten direct examples. See [decision 0110](decisions/0110-percentage-rule.md).

## Audit a complete module report

Keep the exact native file including whitespace. Continue with the original checkout, contract selection, timeout and saved JSON.

```bash
"$p" check-module --root "$HS" --contract amounts --observations "$work/native.json" \
  --audit "$work/amounts.json" > "$work/audit.json"
jq -e '.exit_code == 0 and .context_matches and .saved_exit_code == 0 and
       .verification.queries_replayed == 14 and .release_authority == false' "$work/audit.json"
```

The [complete audit](decisions/0111-module-replay.md) re-reads the pinned files, translates the selected methods again, compares the original observations and checks every report field. It reissues queries generated locally from the recovered model. The saved report supplies neither executable source nor the query budget. The 16 MiB report limit applies.

The `rust_module_replay` v1 record reports the supplied report digest, context match, nested proof audit and saved exit after a successful reproduction. Exit 2 covers invalid or inconclusive evidence and an incorrect selection. File or solver failures and contradictory solver answers return 3. A successful audit cannot authenticate the native report or establish compiler semantics. Regenerate the observations independently to repeat that part of the experiment.

## Single-entry percentage JSON

The [visitor contract](../examples/module-contracts/percentage-json.json) covers one string key with a finite numeric JSON value. A matching key passes the normalized number through the percentage constructor. A rejected value must yield an invalid-value error. A nonmatching key must yield a missing-field error. The getter preserves the accepted bits. This assumes successful Serde map operations and deterministic value formatting and parsing. No claim covers duplicate keys, additional fields, arbitrary JSON, raw spelling or exact diagnostic text.

Continue with the separate upstream build from the first example. The [second native control](../tools/module_json_observations.rs) uses the original library and the SHA-256 implementation from its dependency directory.

```bash
args=()
for name in common_utils serde_json sha2; do
  libs=("$deps"/lib"$name"-*.rlib)
  test "${#libs[@]}" = 1
  args+=(--extern "$name=${libs[0]}")
done
rustc +1.94.1 --edition=2021 -L dependency="$deps" "${args[@]}" \
  tools/module_json_observations.rs -o "$work/observe-json"
"$work/observe-json" > "$work/native-json.json"
map_args=(check-module --contract percentage-json --root "$HS" --observations "$work/native-json.json")
"$p" "${map_args[@]}" > "$work/map.json"
jq -e '.observations_match and .exit_code == 0 and .observations.count == 10006 and
       (.verification.results | length == 4 and all(.[]; .outcome == "proven"))' "$work/map.json"
"$p" "${map_args[@]}" --audit "$work/map.json" |
  jq -e '.exit_code == 0 and .context_matches and .verification.queries_replayed == 8'
```

The native control repeats the 10,001 loop iterations, two additional successes and three expected errors in the original test order. The loop formats fractional components without padding, so some values repeat. The result covers **10,006 calls**, including 10,003 successes, two invalid values and one missing key. The two paths compare a digest of the ordered result tags and binary64 payloads. This compact comparison is separate from the four symbolic claims. See [decision 0112](decisions/0112-percentage-json.md).

## Recheck all five profiles together

After building both native records above, use the focused integration test from the Parallax root.

```bash
HS="$HS" PARALLAX_NATIVE_DIR="$work" cargo test --offline --locked -p parallax-cli \
  --test module -- --include-ignored
```

The test requires `native.json` and `native-json.json` in that directory. It reads the checkout as data and never builds upstream code. It checks each of the 27 claim IDs, its approval, a feasible guard and the absence of a violation. It then requires all 54 queries to replay. For each profile, it also checks that an altered observation digest fails before solver access and a zero query budget leaves verification incomplete.

The external test is opt-in because the checkout and native records are separate inputs. The default test still rejects unreviewed source without a solver. Neither test confers release authority.
