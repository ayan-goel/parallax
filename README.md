# Parallax

I built Parallax to catch unintended changes in software behavior during code review.

Suppose a discount applies only when monthly settlements **exceed $1 million**. Change `>` to `>=` and the fee on a $100 payment drops from $2.90 to $2.50 at exactly $1 million. Parallax finds the boundary and shows what each version charged.

- The [web app](app/README.md) runs TypeScript calculations in isolation. Save an input and its expected output as a rule, then replay it against future edits.
- The [Rust CLI](docs/fees.md) translates supported functions into a typed model. Z3 checks each rule across its input domain. Parallax replays counterexamples on both compiled versions.

## Try the web app

Use Node.js 24.22.1 and npm. Run each example from the repository root.

```sh
cd app
npm ci --ignore-scripts
npm run build
npm start
```

Open the [loan demo](http://localhost:4173/#tour), save the default payment and try rounding the monthly rate. The payment rises from ₹2,027.64 to ₹2,029.55. Undo the edit to see the rule pass again. The demo reads a [fixed version of the calculator](docs/loan-demo.md) from GitHub. No login or API key is required.

## Try the fee comparison

The CLI needs Rust 1.88, a native linker and Z3 on your `PATH`.

```sh
cargo build --locked --release
export PATH="$PWD/target/release:$PATH"
parallax doctor

fees=examples/fees
parallax compare --spec "$fees/spec.json" --base "$fees/before.rs" --candidate "$fees/after.rs"
parallax compare --spec "$fees/spec.json" --base "$fees/before.rs" --candidate "$fees/threshold.rs"
```

The first comparison proves all five rules. The second deliberately breaks `FEE-01`, prints a replay command and exits with status 1. Z3 may pick a different payment at the same threshold.

## Results and limits

- All 27 [synthetic finance cases](docs/finance-v2.md) matched expectations in three runs, including all 18 deliberate faults. Proofs cover only the specified rules and modeled inputs.
- Given one question per [public TypeScript project](benchmarks/rulebook/questions/README.md), the app answered 3 of 48 on the first pass and 9 of 48 after tuning on those projects. Each answer covered a tested example. Unsupported behavior stays unchecked.

[Engineering guide](docs/README.md) · [CLI reference](SPEC.md#2-current-implementation) · [Apache 2.0](LICENSE-APACHE)
