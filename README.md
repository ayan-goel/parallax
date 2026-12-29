# Vergil

**Formal verification for financial infrastructure**

Vergil checks whether a change to a financial calculation does exactly what its requirements allow. It proves properties of [typed models](docs/model-format.md) with Z3 and replays counterexamples using checked Rust arithmetic.

The first example is a merchant discount. An enterprise customer qualifies when prior monthly settlements **exceed** $1 million. Change `>` to `>=` and a $100 payment at exactly the threshold now costs $2.50 instead of $2.90. Vergil identifies the broken requirement, shows the inputs and checks the four remaining requirements independently.

## Try the fee comparison

Use the pinned Rust 1.88 toolchain and install Z3 on your `PATH`. Verification runs locally without credentials.

```sh
cargo build --locked --release
export PATH="$PWD/target/release:$PATH"
vergil doctor

# All five requirements hold. Exit 0.
vergil verify --spec examples/fees/spec.json --model examples/fees/correct.json

# FEE-01 fails at the exact threshold. Exit 1.
vergil verify --spec examples/fees/spec.json --model examples/fees/threshold.json
```

The solver can pick any payment that exposes the bug. Reproduce the 40-cent difference directly with the following command.

```sh
vergil evaluate --spec examples/fees/spec.json --model examples/fees/threshold.json \
  --inputs '{"amount":"10000","monthly_volume":"100000000","enterprise":"true"}'
```

`evaluate` shows one input, outputs and the guard and assertion for each rule. A successful evaluation can show a violation. Use `verify` for a decision across the whole domain.

| `verify` exit | Meaning |
| --- | --- |
| 0 | All required claims approved and proven, at least one required |
| 1 | Confirmed violation of an approved required claim |
| 2 | Incomplete, including unknown, unsupported or unapproved required work |
| 3 | Execution or infrastructure error |

Add `--format json` for [replayable evidence](docs/model-format.md#evidence). Use `--timeout-ms` to change the 5,000 ms budget per solver query. See [the worked example](docs/fees.md) for unsupported and timeout runs.

## Optional Codex review

```sh
codex login status
vergil review examples/fees/rule.txt
```

This command sends the selected text to Codex using your local ChatGPT login and consumes subscription usage. It returns draft findings, ambiguities and boundary cases. It cannot approve requirements or decide a proof. There is no API-key fallback. See [agent setup and constraints](docs/agents.md).

## Scope

Milestones 0 and 1 cover the finance workspace and checked mathematical models. Compiled Rust fixtures test agreement on sampled inputs. Vergil does not yet translate arbitrary Rust programs or establish that a production system implements the model. Next comes specification drafting, critique and human approval.

[Specification](SPEC.md) · [Engineering guide](docs/README.md) · [Contributing](AGENTS.md) · [Apache-2.0](LICENSE-APACHE)
