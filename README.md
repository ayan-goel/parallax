# Diffstone

**Formal verification for software changes**

When you change one rule, what else changes with it? Diffstone checks that the new behavior matches an approved requirement where the change applies and preserves the old behavior everywhere else in scope.

Today you describe both calculations in a [typed model](docs/model-format.md). Diffstone checks each claim with Z3, replays counterexamples in Rust and gives you a report you can inspect without an AI account.

The first example is a merchant discount. An enterprise customer qualifies when prior monthly settlements **exceed** $1 million. Change `>` to `>=` and a $100 payment at exactly the threshold now costs $2.50 instead of $2.90. Diffstone identifies the broken requirement, shows the inputs and checks the four remaining requirements independently.

## Try the fee comparison

Use the pinned Rust 1.88 toolchain and install Z3 on your `PATH`. Verification runs locally without credentials.

```sh
cargo build --locked --release
export PATH="$PWD/target/release:$PATH"
diffstone doctor

# All five requirements hold. Exit 0.
diffstone verify --spec examples/fees/spec.json --model examples/fees/correct.json

# FEE-01 fails at the exact threshold. Exit 1.
diffstone verify --spec examples/fees/spec.json --model examples/fees/threshold.json
```

The solver can pick any payment that exposes the bug. Reproduce the 40-cent difference directly with the following command.

```sh
diffstone evaluate --spec examples/fees/spec.json --model examples/fees/threshold.json \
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
diffstone review examples/fees/rule.txt
```

This command sends the selected text to Codex using your local ChatGPT login and consumes subscription usage. It returns draft findings, ambiguities and boundary cases. It cannot approve requirements or decide a proof. There is no API-key fallback. See [agent setup and constraints](docs/agents.md).

## Scope

**Working today.** Both calculations live in one model. Each verification run starts fresh. The compiled Rust examples test agreement on selected inputs. A model proof cannot establish that a production program implements the model.

**Next.** [Milestone 2](docs/incremental-verification.md) will explain which claims depend on an edit. For the threshold change, four claims read the new fee even though only one fails. The fifth checks the old fee independently. First we will test those predictions against full runs, then review changes to requirements before enabling any reuse of prior proofs.

Later milestones cover independently supplied Rust revisions, a resource scheduler outside finance, checked module contracts and stateful systems.

[Specification](SPEC.md) · [Engineering guide](docs/README.md) · [Contributing](AGENTS.md) · [Apache-2.0](LICENSE-APACHE)
