# Ten unseen repositories with an automatic Codex fallback

**December 30, 2026.** The standard question flow answered **0 of 10**. The unattended planner produced four executable examples. A separate reviewer accepted **two outright**, found **one useful only under stated assumptions**, and flagged **one misleading interpretation**. Six questions had no result. This is a small pilot. It does not establish an improvement rate for typical repositories.

| Independent verdict | Cases | What the check established |
| --- | --- | --- |
| Correct as asked | 4, 5 | Both mortgage helpers returned 1,073.64 per month on 200,000 at 5% for 30 years. One took an annual percentage and years. The other took a monthly decimal rate and 360 payments. |
| Conditional | 3 | The tax helper returned ₹0 for ₹50,000 of annual taxable income after deductions under the selected regime. The question never specified gross versus taxable income. |
| Misleading | 2 | The ₹0 computation matched the supplied inputs. The agent confused the configuration’s default tax regime with what the app recommends on a tie. It also omitted required fields unused on that branch. This counts as an error. |
| Unanswered | 1, 6–10 | In two cases the planner declined. Three runs did not confirm a finished turn in time to accept a proposal. The last case yielded no candidate function. |

**The useful number is two strict answers out of ten.** Including the conditional tax example gives three. Four verified observations would overstate answer quality. All four came from direct module calls. No complex stand-in won on this sample. The earlier [supervised trial](../agent/README.md) used different projects and considerably more per-project work. Its five successes are not the baseline for this trial.

## What was held fixed

The [protocol](protocol.md), [selection](selection.json) and [questions at exact revisions](revisions.json) were recorded before source inspection. Each method received the same three income-tax, two mortgage, two loan-instalment and three expense-approval projects. The existing map and question flow ran first. A missing answer triggered the product planner. The first method gets its normal six-file inspection. The fallback can inspect a larger, ranked set of excerpts on the same commit. The experiment compares workflows, including that additional budget.

One dedicated Codex session on the connected ChatGPT subscription planned the cases serially using GPT-6.3 Astra at max. It received bounded public source excerpts and instructions to handle each question independently. Reusing one session does not guarantee independent model context between cases. No one selected a function, filled an argument, patched a harness or retried a failed proposal during scoring. No payment, role change, live service or upstream write took place.

A separate GPT-6.3 Astra Codex reviewer received [the cases](cases.json), the bounded public files available to the harness and the original questions and assumptions for each proposed test. It did not receive a proposed grade. It inspected the code, did independent numerical checks and recorded the [case-by-case assessment](review.md). The reviewer was another model session, not a human or a second model family. Its audit identified missed opportunities in two loan calculators and one approval workflow.

The scoring process ran proposals in isolation without a live user's confirmation. It wrote no approvals or rules. **The web app asks for review before any proposed harness runs.** A strict score here means the plan gave a relevant answer without a human supplying new data. It does not mean the UI bypasses consent or that a proof was obtained.

## Audit and subsequent fixes

* [Original results](results.json) retain the plans, program outputs, evidence checks, gaps and timing. The SHA-256 of the untouched results is `fdfe647df3dda2b8d856ad7548569c408b553aea0c6d52d6d8ac4cc571a5d235`. [Evaluation hashes](evaluation.sha256) identify the first-run implementation before the changes below.
* The three messages saying “No completed plan within three minutes” were inaccurate. Those cases took about five or six seconds. The integration failed to establish final status, and the worker transcripts subsequently showed skip replies. The provider now checks the exact turn and final state separately without resending the question. One guest cleanup assertion also appeared on stderr during the initial map pass. No result was inferred from a failed operation. The record does not localize that diagnostic to one project.
* After the independent review we labeled the proposed interpretation as unverified, instructed the planner to describe chosen settings without claiming an application default, and checked required fields on resolvable argument records. Replaying the same four proposals rejected case 2 for incomplete arguments and reproduced the numbers in cases 3–5. This is a post-review regression check. It does not change the original score.
* From `app`, run `node scripts/recheck-agent.ts` to re-read the pinned public revisions and recheck the original proposals without a model turn. [The trial driver](../../../app/scripts/agent-trial.ts) records new runs separately. A new model call can choose a different example and uses plan capacity. The recorded source excerpts and raw transcripts are excluded from this repository.
