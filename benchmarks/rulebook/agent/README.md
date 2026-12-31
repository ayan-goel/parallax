# Can a Codex-written harness answer the first question?

**Stop at this experiment.** On December 30, 2026, the Codex arm answered **5 of 10** questions correctly and the current Parallax workflow answered **1 of 10**. Both got that one right. Four additional answers fell below the [preselected threshold](protocol.md) of five. No further tuning or additional cohort followed the comparison.

| Outcome | Parallax | Codex harness |
| --- | ---: | ---: |
| Correct, scoped, tested answer | 1 | 5 |
| Wrong or misleading answer found | 0 | 0 |
| Unanswered, including partial observations | 9 | 5 |
| Proven | 0 | 0 |

The paired counts were four wins for Codex, zero losses, one shared answer and five shared abstentions. The two-sided exact sign test on the four discordant pairs gives 0.125. A directional gain in this small sample is insufficient to establish reliability or justify a product rollout. The same agent that authored the fixtures reviewed the results. Zero detected mistakes is weak evidence about the future error rate.

## What ran

This session's GPT-6.3 Astra Codex agent read the repository files and wrote ten project-specific harnesses on the existing subscription. The mortgage service had two payment modes. This was a supervised feasibility trial with substantial per-project attention. No production agent, second model or external model API participated.

Both arms used the [same ten commits](revisions.json) and the four questions from the [earlier study](../questions/README.md). The baseline used [2f61aeb](https://github.com/ayan-goel/parallax/commit/2f61aebbb58c2edb35184c52b0f0c64d4a9e6eea) with its ordinary six-file start and automatic question path. The only harness changes for collecting that baseline were the input manifest and module locations. Codex could examine the broader repository, UI and tests to locate the operation. This measures the whole assisted workflow, including that extra inspection budget. It cannot isolate the value of model reasoning alone.

[Selection](selection.json), [protocol](protocol.md) and revisions were fixed before source inspection. The [baseline output](baseline.json) was written before the plans ran and opened only after the [agent output](observations.json) and arithmetic checks were fixed. This was an internal blind comparison without independent registration. All eleven probes ran on their first attempt. No substitutions or repairs were made after seeing baseline outcomes.

## Results and assumptions

Every numerical result below is a **tested example from repository code**. These are software observations only. The public source names in the tables link to the tested revisions.

| Project | Observation | Supplied context and stand-ins |
| --- | --- | --- |
| [SirJohnGabriel](https://github.com/SirJohnGabriel/IncomeTaxCalculator/tree/b222c51510883c8d11758dc6d2b86d64e5bd00e2) | **Tested.** Monthly income tax was ₱5,208.33 on a monthly basic salary of ₱50,000. | The UI labels the input monthly and defaults to employed, graduated taxation and no extra untaxable pay. The harness read the original SSS table as a raw string and selected the BIR component. The question left the period unspecified, so this interpretation is essential. |
| [mandnArgiTech](https://github.com/mandnArgiTech/IncomeTaxCalculator/tree/278200c0844b5b924fd4ba4df9afb22b384e2809) | **Tested.** Annual salary of ₹50,000 gave ₹0 income tax under both regimes. | Tax year 2026–27. Real project defaults for age 30, resident, zero other income and zero additional deductions. No stand-in. A higher-income control reproduced the published ₹208,000 tax example. |
| [swoogie](https://github.com/swoogie/fe-mortgage-calculator/tree/ed97ae14b17932267d90676ac4a3e09c65033144) | **Tested.** €200,000 at 5% over 30 years gave €1,074 monthly on the default annuity schedule. Linear payments started at €1,389. | Real form lookup keys supplied by a synthetic Angular form. An inert injection decorator replaced the framework. Real service arithmetic and rounding, with UI validation and rate selection omitted. Both schedules count together as one answer. |
| [cpnsingh7011-tech](https://github.com/cpnsingh7011-tech/emi-calculator/tree/db874b6facc80be53ab7577ec35798b533444c5c) | **Tested by both.** Principal 100,000 at 8% for five years returned a rounded monthly instalment of 2,028. | Passed 60 months to the original function. No stand-in. |
| [ksysctl](https://github.com/ksysctl/expense-approval/tree/ac4a04313273d030dcb857dacfe08357d4691c70) | **Tested with synthetic infrastructure.** A manager submitting approval of another person's pending report got status 202 and an approval was dispatched to a recorder. Own-report and non-manager controls were rejected. | Synthetic upstream user context, pending report and waiting workflow handle. The handler base, logger, environment, data store and workflow client were stand-ins. The original user parser, manager check, decision validation, ownership check and handler ran. No account, persistent approval or actual workflow was used. |

A stricter reader who requires an explicit pay period in the question could exclude the first result. Excluding the workflow example as well leaves three numeric answers including the shared one. Neither reading reverses the decision.

| Project | Why it remained unanswered | Stand-ins used to identify the boundary |
| --- | --- | --- |
| [osadchiiserhii](https://github.com/osadchiiserhii/IncomeTaxCalculatorFEAngular/tree/24f1a11079541ef7dd2a9d736644e415ba8b0ffc) | The client submitted an annual salary to a separate tax service. | Original method on a synthetic receiver with an offline HTTP double that throws. No tax result supplied. |
| [nikivavlt](https://github.com/nikivavlt/mortgage-loan-calculator/tree/7f173b8531737e658933d7e5d217b6247ce8c1d7) | The service that computes the requested mortgage payment was external. | Synthetic Angular receiver and form with a 250,000 home, 50,000 down and the requested loan, rate and term. Offline HTTP double that throws. |
| [amit-k-yadav](https://github.com/amit-k-yadav/EMI-Calculator/tree/4c582655047fc1b6348af5984d52d8cbe48f181c) | The observed chart ends at 140,000 after five years. No monthly payment was returned. Dividing the chart total by 60 would invent the missing calculation. | Original method on a synthetic receiver with a 100,000 bike, zero down, empty model and inert logging. |
| [Leeuhyuk](https://github.com/Leeuhyuk/expense-approval/tree/537b2ed1134ef72111544562e243acd4be73337f) | The default policy contains an approver role, without an established mapping from the job title “manager.” | Real role lookup with two declared role names. No stand-in and no inferred manager permission. |
| [nehabalani27](https://github.com/nehabalani27/Expense-Approval/tree/a58d61f7f25cde5a4add54f75ede10315377675f) | The client delegates approval to a Python service outside the fixed TypeScript sandbox. | Original isolated event handler, fictional item, empty client state, inert refresh, message capture and an offline transport that throws. A visible approval button earned no credit. |

## Verification and reproduction

[Call plans](plans.mjs) list every input, assumption and substitute. [File digests](files.json) bind the selected code to content read from the registered revisions. The verifier selects intact original methods by syntax span or loads the original modules. It runs them in QuickJS inside a read-only container without networking, account data or host code execution. Repeated and reversed calls must agree. The target must be entered for every input and its removal must invalidate the observation. On each scored result, a return-value intervention must put a marker in the observed output. For the report approval it also removes each supporting decision dependency in turn. These checks establish a dependency on the operation. They cannot establish that a substitute reproduces production behavior or that the author interpreted the question correctly.

The [independent checks](judge.mjs) use separate payment arithmetic, stated tax brackets, a published control, and approval contrasts. Run the following from the checkout root with Node 24, the app dependencies installed and the existing application image built locally as `parallax-local:current`. The retrieval stage reads only the pinned public files and checks their digests. The original trial used pinned archives, a pinned tree for the oversized mortgage repository and source reads for additional assets. The reproduction reader was tested with that local source bundle. No upstream source is committed.

```bash
trial=benchmarks/rulebook/agent
inputs=$(mktemp -d)
node "$trial/obtain.mjs" "$inputs"
docker run --rm --network=none --read-only --user "$(id -u):$(id -g)" \
  --cap-drop ALL --security-opt no-new-privileges --pids-limit 64 --memory=768m --cpus 1 \
  --tmpfs /tmp:rw,noexec,nosuid,size=24m -v "$inputs:/inputs:ro" \
  -v "$PWD/$trial:/bench:ro" parallax-local:current node /bench/replay.mjs > "$inputs/result.json"
node "$trial/judge.mjs" "$inputs/result.json"
cmp "$trial/observations.json" "$inputs/result.json"
```
