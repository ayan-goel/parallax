# Assemble a call graph from several files

A caller can name its dependencies explicitly while each team maintains a separate implementation and contract. `parallax assemble` resolves the module files selected by the caller and writes a compact [graph v1](../examples/graph/README.md) to stdout. The existing `graph`, `discover` and evidence commands can use that file directly. Assembly runs locally without Z3 or a model provider.

## Reproduce the split payment

Build the release binary and put it and Z3 on PATH. Run these commands from the repository root. The example splits the [original payment graph](../examples/graph/payment.json) into one [wiring file](../examples/assembly/wiring.json) and four modules.

```sh
set -eu
d=examples/assembly
work=$(mktemp -d)
parallax assemble --identity --module "$d/cap.json"
parallax assemble --wiring "$d/wiring.json" \
  --module "$d/cap.json" --module "$d/merchant.json" \
  --module "$d/reserve.json" --module "$d/sum.json" > "$work/payment.json"
parallax graph --graph "$work/payment.json"
parallax discover --before examples/graph/payment.json --after "$work/payment.json" \
  --expected examples/graph/expected.json > "$work/discovery.json"
```

Expect a passing graph with four calls and ten proven claims. The discovery report should mark `capped`, `merchant`, `reserve` and `combined` as validated and show no affected sites. The assembled bytes differ from the hand-formatted original. The dependency structure, contracts and claim outcomes agree.

## Pin the interface

Each [module](../examples/assembly/cap.json) has three fields, `version` (1), `contract` and `implementation`. The latter two use the same types as the existing graph format. Supply each module once, even when several sites invoke it. Filenames are independent of contract names. Renaming a module file only requires changing the command line.

A v1 wiring file carries the original scope, inputs, outputs, bindings and requirements. Each entry in `calls` specifies a site name, positional arguments and the exact interface it expects.

```json
{
  "name": "capped",
  "arguments": ["gross"],
  "id": "CAP",
  "revision": 1,
  "contract_sha256": "18787a99540403bf408448f26d99dc9bf3840aa6e265c6506b6d0d19f6b9f456"
}
```

Use `--identity` with one module to extract the three interface fields from a reviewed contract. The digest uses the graph checker's typed contract serialization. Formatting and property order do not matter. Changing any contract field, including its approval status, changes the digest. The identity operation parses the module and checks versions only. Review the actual change before updating a reference. The digest cannot authenticate the reviewer.

An implementation edit under an unchanged contract keeps the interface digest. Reassemble and check the graph after every edit. For example, replacing the value of `admitted` with `{"u64":0}` in a copy of CAP still produces a well-typed graph. The graph check refutes CAP and blocks both caller claims. Discovery reports the direct change at `capped` and all four sites as affected. A successful discovery diagnostic can show a failing graph.

## Limits and errors

- Supply one wiring file with 1–16 sites and 1–16 distinct modules. Limit each file and the expanded graph to 1 MiB. Shared modules appear once per invocation site in the expanded graph.
- Exit 0 emits one JSON object. Save the exact graph bytes for future replay. Assembly performs no proof and issues no release decision.
- Exit 2 covers invalid options, unknown fields, stale or missing identities, duplicate or unused modules, expansion beyond the limit and ordinary graph validation errors such as cycles or type mismatches. Exit 3 covers file errors including a missing path or an oversized input. Check the exit status before using redirected output.
- Supply every path explicitly. A document cannot request more files. No scanning of source trees, network lookup, conditional calls or inference from arbitrary Rust is supported. The output preserves the typed calculation, while original filenames and source formatting stay outside the graph. Keep the complete input set alongside the reviewed wiring.

See [decision 0045](decisions/0045-graph-assembly.md) for validation and compatibility.
