# Parallax

**A living rulebook for software behavior**

[Product direction](docs/product.md) · [Staged roadmap](docs/roadmap.md) · [First experiment](docs/rulebook-experiment.md)

[Show the 90-second loan demo](docs/loan-demo.md). Connect a public calculator, review the inputs, save a quote and check whether a rounding edit changes the monthly payment. No pairing required.

Start with the [web preview](app/README.md). Browse current behavior, ask questions and turn examples or verified limits into rules. Ask about an input to see its current result beside any matching active rules. Check them again during a GitHub review or with the [optional Codex hook](app/README.md#optional-codex-stop-hook). The [evidence guide](docs/decisions/0128-partial-observations.md) explains which inputs could be checked. See [discovery through tests](app/README.md#discover-more-from-tests), [stateful examples](app/README.md#stateful-examples), [rounding and exact integer tests](docs/decisions/0134-boundary-inputs.md), [structured examples from tests](docs/decisions/0133-literal-inputs.md), [specific numeric limits](docs/decisions/0132-numeric-limits.md) and [real repository coverage](benchmarks/rulebook/maps/README.md). Large public repositories can use [pinned file reads](docs/decisions/0135-large-maps.md). The hosted service has not been deployed.

[Try a real repository](app/README.md#try-a-real-repository). Compare two delivery orders, save one expectation or run another amount on a supported calculator. See [what worked and what stayed unchecked](benchmarks/rulebook/usability/README.md) across public finance projects.

The [guided question flow](app/README.md#questions-with-missing-inputs) can run a fully specified calculation or ask for missing inputs. See the [48-project first-question results](benchmarks/rulebook/questions/README.md) for the current limitations.

The [personal Codex preview](app/README.md#personal-codex-preview) proposes inputs for unanswered finance questions. Review the assumptions before running the code. See the [independent ten-project assessment](benchmarks/rulebook/automatic/README.md).

When you change one rule, what else changes with it? Parallax checks that the new behavior matches an approved requirement where the change applies and preserves the old behavior everywhere else in scope.

Supply two [standalone Rust functions](docs/decisions/0015-restricted-rust.md) in the [supported subset](docs/agents.md#inspect-the-implementation) or describe both calculations in a [typed model](docs/model-format.md). Parallax checks each claim with Z3, replays counterexamples in Rust and gives you a report you can inspect without an AI account.

The first example is a merchant discount. An enterprise customer qualifies when prior monthly settlements **exceed** $1 million. Change `>` to `>=` and a $100 payment at exactly the threshold now costs $2.50 instead of $2.90. Parallax identifies the broken requirement, shows the inputs and checks the four remaining requirements independently.

For fallible methods, [compare a debit and a signed ledger adjustment](docs/fallible-rust.md). The checker distinguishes a rejected debit from a successful zero balance, including after [private helper extraction](docs/fallible-rust.md#follow-private-helpers). [Check a changed rejection reason](docs/fallible-rust.md#distinguish-custom-errors) even when the balance and success flag agree.

Use [committed method comparison](docs/fallible-rust.md#compare-commits-under-the-base-policy) to keep the original requirements when a proposed revision changes the policy file. A [shared trait crate](docs/fallible-rust.md#use-a-separate-trait-crate) can supply the method signature for both revisions.

## Try the TypeScript playground

Run the [web app](app/README.md) locally for a no-login, finite behavior comparison. Review the [pilot results](benchmarks/rulebook/README.md) before assuming a repository is supported.

## Check your own repository

Start with `parallax init-check --id fees --path src/fee.rs` to [draft an unapproved equivalence policy](docs/repository.md#draft-a-first-check) from a supported committed file. Review the rules before adopting them.

[Configure your repository once](docs/repository.md) with a protected list of functions, Result methods and [reviewed call graphs](docs/repository.md#include-a-caller-with-several-helpers). Run `parallax check-repo --base refs/heads/main --candidate HEAD` from the repository root. The report shows each rule and any changed Rust files outside the list. Use `--format json` for replayable evidence.

## Try the fee comparison

Use the pinned Rust 1.88 toolchain and install Z3 on your `PATH`. Verification runs locally without credentials.

```sh
cargo build --locked --release
export PATH="$PWD/target/release:$PATH"
parallax doctor

# All five requirements hold. Exit 0.
parallax verify --spec examples/fees/spec.json --model examples/fees/correct.json

# FEE-01 fails at the exact threshold. Exit 1.
parallax verify --spec examples/fees/spec.json --model examples/fees/threshold.json
```

The same five requirements also hold for the [Rust exclusion guard](docs/fees.md#an-exclusion-guard), which uses negation and short-circuit OR. The [chained guard](docs/fees.md#three-conditions-in-one-guard) checks membership, volume and the first whole-cent fee together.

The solver can pick any payment that exposes the bug. Reproduce the 40-cent difference directly with the following command.

```sh
parallax evaluate --spec examples/fees/spec.json --model examples/fees/threshold.json \
  --inputs '{"amount":"10000","monthly_volume":"100000000","enterprise":"true"}'
```

`evaluate` shows one input, outputs and the guard and assertion for each rule. A successful evaluation can show a violation. Use `verify` for a decision across the whole domain.

| `verify` exit | Meaning |
| --- | --- |
| 0 | All required claims approved and proven, at least one required |
| 1 | Confirmed violation of an approved required claim |
| 2 | Incomplete, including unknown, unsupported or unapproved required work |
| 3 | Execution or infrastructure error |

If a sample for one claim contradicts a proof for another, [verification exits 3](docs/decisions/0069-cross-claim.md). The result identifies the conflicting query and preserves its concrete inputs.

Add `--format json` for [replayable evidence](docs/model-format.md#evidence). Use [`replay-evidence`](docs/model-format.md#replay-a-saved-verification) to check a conclusive model report against its inputs and rerun its queries. You can also [recheck approvals](docs/reviewed-replay.md), [rebuild a Rust comparison](docs/source-replay.md) or [audit a contract check](docs/composition-replay.md) from its original inputs. Use `--timeout-ms` to change the 5,000 ms budget per solver query. See [the worked example](docs/fees.md) for unsupported and timeout runs.

## Review a change

Run the [offline review walkthrough](docs/fee-review.md) after the release build. It finds a policy change that hides the fee regression, reproduces the error on compiled Rust, checks a recorded suggestion, then verifies the corrected file independently. Requires Git, Python 3.9 or later, Z3 and the Rust toolchain.

```sh
python3 -B tools/demo_fee_review.py
```

Use [signed approvals](docs/signed-approvals.md) to check an independent review against a protected project policy. Run the disposable demo to see a valid review pass and revocation stop verification before the solver runs.

To trace a duplicate payment through a proposed repair and replay the resulting history, run the [offline refund review](docs/refund-review.md). It checks all eleven obligations and both example payment sequences.

```sh
python3 -B tools/demo_state_review.py
```

## Optional Codex review

Already working in Codex? Use the [session workflow](docs/agents.md#work-in-an-existing-codex-session) for rule reviews, independent drafting and critique, proof splits or repairs. Parallax checks named JSON replies locally. Use `--retain-ids` with `draft --session` to keep previous requirement IDs.

Use [draft revision](docs/agents.md#revise-a-draft-with-the-same-interface) when a new proposal must keep the same scope, inputs and outputs. Keeping an ID can still hide a change in meaning. [Compare two drafts](docs/agents.md#compare-two-drafts) locally to see changed assumptions and examples and find previously covered inputs that the new rule excludes.

The [Rust advisor](docs/rust-advice.md) can check a proposed comparison edit against the full specification and replay the original failures on compiled code. [Both translations are checked](docs/decisions/0101-rust-repair-samples.md) on every observed input. [Focus the request](docs/rust-advice.md#focus-the-advisor-on-a-compiled-example) on edits that can resolve the selected input, skipping the request if there are none. [Audit a saved suggestion](docs/rust-advice.md#audit-a-saved-suggestion) against the original source files and a separately retained reply. For direct requests, use a [compatible client](docs/decisions/0105-subscription-events.md) with `--no-subagents` support and a separate ChatGPT login. To review a rule directly, run the following commands.

```sh
codex login status
parallax review examples/fees/rule.txt
```

This command sends the selected text to Codex using your local ChatGPT login and consumes subscription usage. It returns draft findings, ambiguities and boundary cases. It cannot approve requirements or decide a proof. There is no API-key fallback. See [agent setup and constraints](docs/agents.md).

## Scope

**Check a misdirected reply.** [Two in-flight refunds](examples/inflight/README.md) have the same amount. A reply for A reaches B. Check why B must verify the key even when its own receipt exists.

**Check a stateful repair.** [Recheck reset and transitions](docs/strategy.md#include-state-invariants-in-a-proposed-edit-or-split) along with the business rules after changing one binding. [Ask the model advisor](docs/agents.md#ask-for-advice-on-a-state-transition) about a failed transition.

**Retire a receipt safely.** [Queued retries](examples/receipt-retirement/README.md) show how an old duplicate or a later send can pay the same key twice after cleanup.

**Check a timeout.** [A transfer can settle late](examples/late-settlement/README.md). The example catches a premature second attempt before either payment moves money.

**Separate a transfer from its receipt.** [Two crashes](examples/provider-gap/README.md) leave identical local records. A blind retry pays twice in one history and assuming success leaves the other customer unpaid.

**Compare two histories of the same requests.** [Replay a repair](docs/trace-comparison.md) to see the first changed state and the later change in credit.

**Shorten a failing history.** [Replay the late duplicate](docs/trace-reduction.md) in seven events instead of 17 while preserving the completed refund that preceded it.

**Check retries across crashes.** The [delivery example](examples/delivery/README.md) demonstrates a late duplicate after local completion. It explicitly separates the provider payment from the reply.

**Check overlapping refunds.** The [two-worker example](examples/interleaving/README.md) finds a duplicate credit and an overpayment in four events each. The corrected model rechecks the key and available funds at commit.

**Check the complete source selection.** [Run one graph check with all four Rust functions and their caller](docs/graph-sources.md). [Check one committed proposal](docs/graph-sources.md#check-a-candidate-commit-under-a-protected-graph) against a trusted base graph. [Replay the complete selection](docs/graph-sources.md#replay-the-entire-selection) to reproduce a failure.

**Check a pinned module.** [Verify the minor-unit identity converter](docs/module-profiles.md) against the unchanged Rust module and separate native observations. Check [seven published conversions](docs/module-profiles.md#published-amount-conversions) and [ten percentage examples](docs/module-profiles.md#published-percentage-constructor-cases) on the same snapshot. [Prove the general percentage decision](docs/module-profiles.md#the-general-percentage-decision-rule) under explicit parsing assumptions and [check single-entry JSON](docs/module-profiles.md#single-entry-percentage-json) separately. [Replay the complete report](docs/module-profiles.md#audit-a-complete-module-report) against the original inputs.

**Check a Rust helper.** [Check all four payment helpers](docs/rust-helper.md) and reproduce a one-cent source discrepancy with compiled Rust. [Audit the saved failure](docs/rust-helper.md#audit-a-saved-helper-check) with the original inputs.

**Inspect a Rust caller.** [Compare the calls and their ordered arguments](docs/rust-calls.md) with the payment graph. Use [committed callers](docs/rust-calls.md#check-both-callers-from-git) to inspect both revisions without switching branches. Even a swap that preserves the edge list is visible.

**Check a chain of calls.** [Assemble modules](docs/assembly.md) using their exact interface revisions. [Compare committed implementations](docs/assembly.md#compare-committed-modules) under the same caller. For repeated helpers, [share a passing implementation proof](docs/graph-replay.md#replay-a-graph-with-repeated-implementations) within one run. Run the graph verifier and [replay the evidence](docs/graph-replay.md) for every prerequisite and caller.

**Compare Rust revisions.** With `rustc` and a native linker installed, run the [source example](docs/fees.md#milestone-3--restricted-rust-comparison). This checks both functions using a restricted translator and confirms the solver's examples on compiled code. The subset includes [nested conditional returns](docs/decisions/0024-branch-returns.md) with lossless fixed scales. Use [expression spans](docs/expression-spans.md) to see which branches evaluate a calculation. Use [point inspection](docs/expression-spans.md#inspect-one-assignment) to see which comparisons a witness reaches.

```sh
parallax compare --spec examples/fees/spec.json --base examples/fees/before.rs --candidate examples/fees/after.rs
```

Use [`parallax revisions`](docs/revisions.md) to compare committed Rust functions without switching branches. Both the original function and the policy come from the selected base commit.

Add [`--ci`](docs/ci.md) for a readable pull request summary and revision-bound annotations. [Replay a saved check](docs/git-audit.md) against the exact Git objects with `--audit FILE`. [Archive and replay model and Rust evidence](docs/history.md) to identify the first observed failure and distinguish a fix from a change to the requirements.

**Try the agent workflow offline.** [Inspect a Rust function, review a draft or check a repair](docs/agents.md) using the recorded examples. Run this from the repository root to reproduce the threshold violation and check its proposed fix. The JSON includes both attempts and the concrete witness. If Parallax cannot read the advisor reply, it keeps the original verification in the JSON and exits 3.

```sh
parallax advise --spec examples/fees/spec.json --model examples/fees/threshold.json --id FEE-01 --recorded examples/agents/repair-advice.json
```

A split must [agree with every original proof](docs/decisions/0099-split-consistency.md) on samples from both checks. A repair that fixes one counterexample can still violate a different guarantee. Parallax [checks both models](docs/decisions/0100-repair-samples.md) on every observed input. Parallax checks every replacement proof at each original counterexample. [Replay a saved model suggestion](docs/strategy.md#audit-a-saved-strategy) with the same ID, input files and separately retained reply. This also works for standalone splits and repairs.

With `advise --codex`, an invalid target or oversized request returns exit 2 before the CLI starts Codex. Provider failures return exit 3.

For independently reviewed model changes, add [`--approval-record FILE`](docs/decisions/0028-approval-records.md) to `verify`. The record must come from a trusted source. See the [proposed integration roadmap](docs/roadmap.md) for Git and CI acceptance criteria.

**Model reuse.** Verification starts fresh by default. Add [`--cache-dir DIR`](docs/incremental-verification.md#3-reuse-only-validated-evidence) to reuse proven claims from a dedicated [private directory](docs/decisions/0026-store-coordination.md). Add `--fresh` to recheck them. The compiled Rust examples test agreement on selected inputs. A model proof cannot establish that a production program implements the model.

**Compare committed models.** [Select two Git revisions](docs/incremental-verification.md#compare-models-at-two-git-revisions) to check a candidate under the original specification and optional state system.

**See what the change affects.** [Impact analysis](docs/incremental-verification.md) runs the full verifier twice. Four claims read the new fee even though only one fails. The fifth checks the old fee independently. Impact is a diagnostic and can exit successfully when the second model fails. Use `verify` for a release decision. For state models, [include the original system](docs/incremental-verification.md#find-affected-state-guarantees) to check how the edit affects initialization and preservation.

```sh
parallax impact --spec examples/fees/spec.json \
  --before examples/fees/correct.json --after examples/fees/threshold.json
```

**Review changes to state guarantees.** [Compare a proposed invariant](docs/state-review.md) with the trusted one and check for changes to the event inputs. [Select both pairs from Git](docs/state-review.md#compare-state-policies-from-git) for a committed change. [Require that review before induction](docs/state-review.md#require-the-review-before-induction) to block an altered proposal.

**Review a proposed rule.** A copied approval flag can mask a weaker guarantee. Keep a trusted baseline from a protected revision and use `--baseline-spec` in CI. This example exits 2 before checking the model because the proposal removes protection at equality.

```sh
parallax verify --baseline-spec examples/fees/spec.json \
  --spec examples/fees/weakened.json --model examples/fees/threshold.json
```

To inspect policies without a checkout, [review both committed manifests](docs/revisions.md#review-committed-requirements-separately) at the same two commit IDs used for code verification.

Use [`review-spec`](docs/incremental-verification.md#2-review-the-requirements-themselves) to inspect the difference separately. Use [`review-spec --audit`](docs/policy-replay.md) to reproduce the saved policy decision and any lost coverage. Plain `verify` assumes its manifest is already trusted.

The [capacity example](examples/capacity/) checks a scheduler policy through the same Rust frontend. [Checked contracts](docs/decisions/0016-composition.md) let Parallax reuse a caller proof across a helper refactor after rechecking the helper and its arguments. Use `parallax compose --help` for options. The [payment split](examples/graph/README.md) uses `parallax graph` to check four calls with a shared dependency.

**Check stateful behavior.** [Refunds](examples/refunds/README.md) shows a retry that credits money twice while preserving the balance equation. Use `parallax induct` to prove initialization and preservation for a supplied invariant. [Reuse unchanged proofs](docs/state-replay.md#reuse-proofs-under-one-fixed-system) in a private local store with `--cache-dir`. Use [state replay](docs/state-replay.md) to audit a saved proof, [history](docs/history.md#replay-an-induction-history) to track a regression across revisions and `parallax trace` to reproduce the two events from reset.

The [two-key ledger](examples/ledger/README.md) checks two independent refund keys against one balance. Replay a conflicting retry and an over-budget request followed by a corrected amount. The [settlement example](examples/settlement/README.md) adds early refunds, delayed funding and duplicate notifications.

Use [dependency discovery](examples/graph/README.md#discover-affected-calls) to compare two typed graphs, or run the [financial benchmark](docs/financial-evaluation.md) to measure known faults and proof reuse.

The [extended financial benchmark](docs/finance-v2.md) checks all 27 cases with the holdout enabled. It separately reproduces each state fault from reset.

The [shared reservations example](examples/reservations/README.md) combines settlement and recovery for two refunds in flight. It reproduces overbooking, a lost reservation and a second payment after a crash.

The [recovery example](examples/recovery/README.md) interrupts processing after a credit. It shows how retrying can pay twice when the provider lacks durable deduplication. Use [search](examples/recovery/README.md#find-a-shorter-failure) to find a shortest failing history over a supplied event list.

[Specification](SPEC.md) · [Engineering guide](docs/README.md) · [Contributing](AGENTS.md) · [Apache-2.0](LICENSE-APACHE)
