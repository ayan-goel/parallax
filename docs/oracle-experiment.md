# The caller experiment failed its adoption threshold

**31 December 2026 · 12 TypeScript projects · 24 pinned revisions**

The caller workflow answered **2 of 12** questions on both revisions. One was an application and one was a library. Both simpler baselines scored zero. Three additional pairs worked with intervention. Even the combined **5/12** falls short of the eight automatic pairs required to continue with zero-configuration onboarding for this population.

The two automatic successes are worth studying. One exercised invoice creation, a currency-only update and a read through an in-process application backed by SQLite. The other invoked a salary calculator through its public workflow node. These were observations of actual behavior. They establish neither that the underlying rule was right nor that the software always followed it.

## Frozen decision

[Registration at 646efa5](https://github.com/ayan-goel/parallax/blob/646efa573f263f18e1f4f9d31d28599f3f8a038b/benchmarks/oracle/README.md) preceded the search. [Questions and immutable revision pairs at 0df142f](https://github.com/ayan-goel/parallax/blob/0df142f1514f975fcbb0518589710a388b2e3cd4/benchmarks/oracle/pairs.json) and the [separate scoring rubric](../benchmarks/oracle/rubric.json) preceded source access. The [original proposal](oracle-research.md#the-first-experiment) requires all three conditions.

| Condition | Required | Observed | Verdict |
| --- | ---: | ---: | --- |
| Automatic paired answers | ≥ 8/12 | 2/12 | Fail |
| Application answers | ≥ 3/6 | 1/6 | Fail |
| Extra pairs over the better simple baseline | ≥ 3 | 2 | Fail |

The 12 predeclared searches returned 588 rows and 576 distinct pull requests after filtering and deduplication. The first 71 ranked rows filled both strata. Six applications and six reusable packages came from 12 different owners. All 24 public archives were obtained and pinned. No case was replaced. See the [selection ledger](../benchmarks/oracle/selection.md) and [archive inventory](../benchmarks/oracle/archive-inventory.json).

## What ran

Each pair had an active budget of 900 seconds per arm, two CPUs and 4 GiB of memory. Source acquisition was common to all arms. Package fetch was separated from execution. Third-party code ran in disposable unprivileged containers without credentials, host mounts or external networking. No external service or live financial operation was needed for a successful case.

| Arm | Strict pairs | Applications | Libraries | Median seconds per pair | Longest pair | CPU seconds, summed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| A · Six-file map and question | 0/12 | 0/6 | 0/6 | 15.3 | 36.6 | 191 |
| B · Map plus existing test-import replay | 0/12 | 0/6 | 0/6 | 18.1 | 58.3 | 193 |
| C · Recover and execute upstream callers | 2/12 | 1/6 | 1/6 | 93.0 | 703.5 | 1,017 |
| Diagnostic · B given C's target paths | 0/12 | 0/6 | 0/6 | 37.1 | 90.8 | 319 |

A selected 134 file-revision paths and recorded samples for 148 operations across the 24 revisions. B selected 235 and recorded 240. The counts include the same operation on different revisions. They exclude repeated runs. Both found *something* on both sides of nine projects. Neither had a qualifying answer to the actual question. Giving B the caller arm's target paths did not recover an answer either. This weakens an explanation based on file ranking alone. The methods still load dependencies differently.

C installed locked dependencies for both revisions in 11 projects. Its separate upstream test control completed on 16 of 24 revisions. C used about 2,312 summed seconds across all pairs, including 1,369 seconds to install and capture dependency layers. The largest pair used about 664 seconds on just that step. Timings include contention on a shared four-CPU machine. Production latency remains unmeasured.

## Every enrolled pair

The IDs below correspond to the [pinned questions](../benchmarks/oracle/pairs.json). A and B earned zero on every row. Each C success required the same scenario, a relevant public decision, two clean runs per revision and agreement with a traced result. The last column is diagnostic only. No hand-built project fixture was used.

| ID | Requested observation | Automatic C result | Bounded follow-up |
| --- | --- | --- | --- |
| A1 | Fractional yen on a donation form | Miss. The workspace build lacked a prerequisite and the test runtime could not load a native binding. | The full submission test also expects database and cache services. No confirmed pair. |
| A2 | Outstanding club fees after a payment | Miss. The generated observer failed TypeScript checking and the selected unit boundary did not report the admin balance. | The existing HTTP integration test failed environment setup. No confirmed pair. |
| A3 | Save eligibility for a sub-cent journal | Miss. The balance predicate ran, but the transaction store's save decision was missing. A different display test also failed on the parent. | **Recovered.** Selected the existing store test and bound the frozen debit and credit to its row parameters. The trace reached the save gate and balance predicate. |
| A4 | Seller eligibility at a payout threshold | Miss. The selected payment tests never reached payout eligibility. | The available SQL regression inspects a procedure definition. It does not execute the requested seller state. |
| A5 | Saved invoice line after a currency-only edit | **Paired.** Reduced an upstream example to the requested line. The trace reached the update handler, repository write and readback on both revisions. | No assistance. |
| A6 | Irish VAT on a GBP quote | Miss. The parent had no comparable order quote. | Checked the parent API and entry points. A new operation cannot supply an old observation. |
| L1 | Merchant fee with a minimum and maximum | Miss. The parent exposed a simpler percentage calculation. | It could not encode the full agreement. Equal arithmetic at one input would leave the contract unmatched. |
| L2 | Historical refund import without a grant | Miss. The lockfile required locally built CMS dependencies absent from the checkout. | Reviewed the additional pinned build, patches and upstream grant scenario. No matching offline replay was established. |
| L3 | Annual payroll income tax | Miss under the clean-run rule. The target itself returned the same scoped value repeatedly, but a different generated case had inconsistent period totals and the worker failed. | **Recovered.** Restricted the same generated driver to the existing salary test. Both clean repeats and the trace agreed. |
| L4 | Three-way payment allocation | Miss. No allocation entry existed on the parent. | The earlier package contained example components and no comparable money operation. |
| L5 | Serialized invoice rounding adjustment | Miss. The generator changed the amount without maintaining all dependent invoice fields. | **Recovered.** Reconciled dependent inputs in the generator and used the project's recorded transport boundary. Both versions emitted the same requested adjustment. |
| L6 | Monthly withholding from annual salary | **Paired.** The package's own workflow harness invoked the compiled public node. The annual input, default contribution setting and monthly output were checked separately. | No assistance. |

For L3, giving credit to the successful individual case inside a failed batch would move C to 3/12 and leave the experiment failed. The primary result keeps the stricter interpretation. For A5 the newly added test did not exist on the parent. The same derived driver ran on the parent and merge. A fresh V8 counter run recovered the missing worker trace without changing the scenario. The automatically observed line and the traced line agreed. Missing worker coverage was also rechecked on A4, L3 and L5.

## What to do with the result

**Stop treating arbitrary repository access as the next product milestone.** In this sample, installing packages was much easier than finding and binding the right decision. Three parent revisions lacked a comparable operation or contract. More setup work alone could never have recovered those pairs. Keeping them in the denominator is essential for the original claim about arbitrary changes.

The narrowly supported next experiment is an owner-supplied CI adapter. Give it an existing command and the public operation to observe, then test whether it can carry one decision through later edits with no new fixture work. Charge all integration minutes and compare with simply preserving the same upstream test. Keep new-feature checks in a separate prospective study where an explicit new requirement can replace the missing prior behavior. Do not rescore these 12 on an easier definition.

This experiment says little about willingness to pay, proof quality or the technical ceiling of every possible tool. It measures a particular workflow on a small date-biased sample. The questions were pinned before source access, but the generic drivers were developed on these projects. There was one operator, with a separate scoring program and semantic audit. There was no independent human evaluator. The assisted count measures only the recoveries demonstrated here. A specialist might recover more.

[Methods, sandbox and accounting](../benchmarks/oracle/method.md) · [Per-pair evidence and timings](../benchmarks/oracle/results.json) · [Scoring checks](../benchmarks/oracle/results.test.mjs)
