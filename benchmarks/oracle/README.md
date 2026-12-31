# Can a caller recover a money decision?

**Registration, 2026-12-31.** This is the [first experiment](../../docs/oracle-research.md#the-first-experiment). Freeze this plan before searching, then freeze the selected pairs and questions before any source read or attempt. This study is separate from the rulebook reserve.

## Decision

Six TypeScript libraries and six applications, 12 different owners, one change each. C passes only if it earns **at least 8/12**, including **3/6 applications**, and **C − max(A, B) ≥ 3**. No substitution after enrollment. A withdrawal, time limit, unavailable checkout, disputed score, unsupported case or unfilled slot earns zero. A repeat or a second observation on the same pair earns no additional credit. If A or B already clears both absolute thresholds, prefer the simpler approach unless C also clears the margin.

## Sampling before opening source

Use GitHub REST issue search, public metadata as at 31 December 2026, 22:17 UTC. Window from 1 January 2026 00:00 UTC through that cutoff. Each query starts with the following qualifiers.

```text
is:public is:pr is:merged language:TypeScript merged:2026-01-01..2026-12-31 in:title
```

Append each line as written, request the first 50 ordered by creation descending, filter merge timestamps to the window, and deduplicate by case-insensitive repository plus PR number.

```text
"currency" "rounding"
"money" "rounding"
"price" "rounding"
"rounding" "amount"
"fee" "calculation"
"calculate" "fee"
"discount" "total"
"tax" "calculation"
"refund" "amount"
"repayment" "amount"
"fee" "SDK"
"tax" "rate"
```

Rank by ascending SHA-256 of `parallax-caller-1|owner/repo#number` with lower-case slug, decimal number and no newline. First eligible in each stratum wins. If the first pool lacks either stratum, continue with a second separately ranked pool using the same qualifiers and order, 100 per query for `"rounding"`, `"fees"`, `"discount"`, `"taxes"`, `"repayment"`, `"refund"`. If still short, search public nonfork unarchived repositories with primary language TypeScript and phrases `money`, `currency`, `tax calculator`, `payment sdk`, `invoice` in name or description (first 100 per term, stars descending). Visit in seeded repository order using the same prefix without PR number. Search each missing-stratum candidate with the window above scoped to that repo and title terms `fee OR discount OR tax OR repayment OR rounding OR refund`, newest 50. Apply the same seeded ordering within each repository.

Use repository metadata, titles, PR explanations and linked requests only. Require a public, nonfork, nonarchived TypeScript project with no prior appearance in Parallax studies or examples at 6f7de7d. A library is reusable package or SDK code for consumers. An application serves an end user or runs a service. Classify a monorepo by the external target of the request. Skip unclear ownership or category, blockchain and trading protocols, nonmonetary rounding, presentation-only or tooling work, and changes without an identifiable external monetary calculation, refund or payment decision. Do not screen on tests, dependencies, build system, language features, popularity or likely success. Keep a reason ledger, anonymized where appropriate. Use the merge commit and its first parent, including for squash merges.

Before opening files, give each pair a concrete user question, units, relevant state and required outer observation from its request. Prefer the first documented numerical example. Otherwise specify an ordinary example of the named decision, including any qualifying state. Inputs are a task description. No executable fixture, edited source, test, per-project build recipe, symbol, path or answer can be supplied by the operator. Freeze a separate scoring record. Withhold later changes and post-change test answers from the driver. With one operator and no additional reviewers, use a separate deterministic evaluator and a final semantic audit. Report the absence of an independent human replication.

## Matched comparison

Use the pinned implementation at 6f7de7d with a common snapshot cache. Give all arms the same question, the pinned public revisions and evidence available at the change. Do not give them reference answers. For each arm allow up to 900 seconds per pair across both sides, two CPUs and 4 GiB memory. Charge setup and replay to that arm. Report common source acquisition separately. No project-specific interventions, credentials, paid models or external services.

* **A** runs the existing six-file map followed by the direct question flow, including exact preview when the current implementation supports it. No extra source suggestions.
* **B** runs that map plus the existing one batch of up to six test-import suggestions and automatic scenario replay. Use existing recorded inputs too if they exactly match the question. No manual binding. For a same-files diagnostic, also score B and C with the same available application files and identify discovery gaps. Keep this diagnostic separate from the primary score.
* **C** recovers the complete setup from public package metadata, CI and existing test or example callers. Run the real public entry in the project runtime. Start with upstream tests, then generalize automatically where their call can be bound to the requested scenario. Use lockfiles when present. Do not give credit for an isolated reimplementation, extracted declaration, invented collaborator, or merely passing a test suite. No model arm in this experiment.

Only isolated, credential-free execution, with no network during project setup scripts, tests or replay. Fetch public packages separately with lifecycle scripts off. Deny privileged access, Docker mounts, host directories and external state. Record the environment and all missing dependencies. Pause on unexplained suspicious behavior.

Require the same admissible scenario and verified route from the outer entry to the intended decision, with two clean runs per revision and matching traced and uninstrumented outer results. Match units, defaults and state. Compare the actual output or required effect, never an expected value copied from a test. An unchanged result qualifies. Wrong or incomplete observations earn zero. Keep timing, CPU, files, gaps and counts, without publishing third-party source, sensitive traces or unpublished defects.

If all three miss the absolute bar, allow a single bounded expert diagnosis per missed case under the same isolation, without hand-building fixtures. Only successful assisted replays count toward the observed assisted ceiling. Keep them out of every automatic score. Separate lack of evidence from limitations of the experiment. Report the result even on failure.
