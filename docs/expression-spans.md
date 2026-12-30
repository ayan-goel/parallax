# Locate a calculation inside a branch

Use `inspect-rust --spans` to see which source expressions surround a comparison or fee calculation. Run from the repository root with the release binary on PATH.

```sh
parallax inspect-rust --spec examples/fees/spec.json \
  --source examples/fees/branches.rs --spans
```

In [the example](../examples/fees/branches.rs), line 5 multiplies the payment by 250 only inside two branches. Line 10 multiplies by 290 when the outer test fails. Look up each entry with `kind` equal to `multiply`. Follow each guard's `condition` index into the same `expressions` array.

| Site | Required evaluations in order | Related fact |
| --- | --- | --- |
| Volume comparison on line 2 | `enterprise` is true | `thresholds[0]` |
| Minimum amount comparison on line 4 | The entire discount condition is true | `thresholds[1]` |
| Multiplication on line 5 | The discount condition is true and `amount >= 40` is true | `scales[0]` |
| Zero on line 7 | The discount condition is true and `amount >= 40` is false | Literal |
| Multiplication on line 10 | The entire discount condition is false | `scales[1]` |

The short-circuit rule matters. Rust evaluates the volume comparison only when the left operand of `&&` is true. The outer `else` covers both a false left operand and a failed comparison. Requiring both operands to be false would miss cases.

For `||`, the right operand requires the left operand to be false. The [exclusion example](fees.md#an-exclusion-guard) therefore links the comparison to the full `!enterprise` expression. A single `!=` is one comparison with its original spelling. Its model representation uses negated equality.

For [chained comparisons](decisions/0067-chained-guards.md) each right operand depends on the entire prefix. In `enterprise && monthly_volume > 100_000_000 && amount < 40`, the last comparison has a guard referencing the complete first conjunction. In a chain of disjunctions the prefix must be false.

## Read the JSON

The target stays `restricted_rust_inspection`. Without `--spans` the command returns v1. The opt-in v2 retains all v1 facts and adds `expressions`, a preorder list of source expressions from the local initializer, if present, and the return expression. It includes branch blocks and parentheses. The function declaration, binding declaration and type names have no separate expression entry. Do not count synthetic nodes from the translated `return_expression`.

- `id` is the zero-based array index. IDs and fact indices apply only to this report. Regenerate them after any source edit.
- `kind` is one of `if`, `block`, `and`, `or`, `not`, `comparison`, `multiply`, `divide`, `widen`, `conversion_path`, `cast`, `parenthesized`, `reference` or `literal`.
- `span.start` and `span.end` delimit the source tokens including any intervening comments. The start is inclusive and the end exclusive. Both have one-based `line` and `column` plus zero-based `byte` in the original UTF-8 file. A tab counts as one column. Check `source_sha256` before slicing the original bytes. Line-ending conversion moves offsets.
- `guards` lists outermost to innermost conditions. Each `required` is the Boolean result needed for the expression to execute. An empty list means there is no enclosing branch. An impossible combination can still appear.
- `threshold_index` identifies the comparison's boundary facts. `scale_indices` links a multiplication to its scale facts. In [the local-factor variant](../examples/fees/after.rs), one unconditional product refers to both scales. Its factor's two literal expressions carry the opposing guards.

This [offline inspection](agents.md#inspect-the-implementation) uses the [restricted predicate grammar](decisions/0057-rust-guards.md). Exit 2 means invalid or unsupported input. No solver, compiler or model provider is invoked. Guards describe syntax and evaluation order. Use `compare` to check a [change against requirements](fees.md#milestone-3--restricted-rust-comparison).

## Inspect one assignment

Use `--inputs` to see which comparisons matter at a particular counterexample. Run the first example from the repository root with the release binary and jq on PATH. This command needs no compiler, solver or provider.

```bash
set -eu
parallax inspect-rust --spec examples/fees/spec.json --source examples/fees/chained.rs \
  --inputs '{"amount":"40","monthly_volume":"100000000","enterprise":"true"}' \
  | jq '.point'
```

At exactly the volume threshold the first comparison returns false. Rust skips the amount test and then finds that the exclusion test is true. Expect `threshold_results` equal to `[false,null,true]`, `scale_index` 0 and output `"1"`. Raise the volume by one and the results become `[true,false,false]`, selecting the other scale. Both paths return a one-cent fee on this payment.

To inspect a real compiled witness, use Bash, jq, Z3, Rust and the native linker. This example deliberately changes the first discounted cent.

```bash
set -eu
d=examples/fees
work=$(mktemp -d)
sed 's/amount < 40/amount <= 40/' "$d/chained.rs" > "$work/edited.rs"
status=0
parallax compare --spec "$d/spec.json" --base "$d/before.rs" \
  --candidate "$work/edited.rs" --format json > "$work/report.json" || status=$?
test "$status" = 1
inputs=$(jq -ce '.replays[] | select(.id == "FEE-02" and .purpose == "violation") | .inputs' "$work/report.json")
parallax inspect-rust --spec "$d/spec.json" --source "$work/edited.rs" --inputs "$inputs" \
  | jq '.point, .thresholds[1]'
```

The second comparison evaluates true at 40 cents and returns zero directly. The third comparison is skipped. The result identifies a site to investigate. It does not establish causation or prove a proposed edit correct.

Inspection v3 retains all v2 fields. The `point` object includes canonical string inputs, the interpreted return value as a decimal string, the selected index in `scales` or null for a direct return, and one result per threshold in source order. Null marks an unselected branch or short-circuited operand. The two possible factors at a single product have different scale indices. Use each expression's `threshold_index` to connect results to exact source ranges. Supply each input name once, with decimal or Boolean string values. `--inputs` implies spans. See [decision 0073](decisions/0073-inspection-inputs.md).
