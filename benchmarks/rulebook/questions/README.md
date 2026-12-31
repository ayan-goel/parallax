# Can a fresh repository answer one finance question?

**December 30, 2026.** The first pass answered **3 of 48** questions without a fixture supplied by a developer. All three were monthly loan payments. After adapting the software using the earlier cases, the same projects gave **9 direct answers**, **1 request for a missing date** and **38 unanswered questions**. Every answer was tested. None was a proof.

## Method

I chose four groups of twelve public TypeScript projects from GitHub repository searches for income tax, mortgage, loan EMI and expense approval. I selected three previously unused names in each category per round. This was a convenience sample of calculators and applications. It is not a random sample of companies or a study with customers.

I fixed the URLs and English questions before looking at each group’s results. I used the anonymous source reader, default six-file map, question matcher and isolated worker. I compared the [previous version](https://github.com/ayan-goel/parallax/commit/2fb0b19c415915bf63f4de25e90ef281418f0030) with successive development builds. The first-pass column pools the first run on each new group, before I inspected those projects. The implementation improved between groups. I kept the last twelve separate from implementation work until the first run. The final replay uses the current code on the same revisions, so it measures what this build can do on known cases. It is not an independent estimate of success.

| Question | Earlier version | First pass | Final replay |
| --- | ---: | ---: | ---: |
| How much income tax on 50000? | 0/12 | 0/12 | 0/12 |
| What is the monthly payment on 200000 at 5% for 30 years? | 0/12 | 0/12 | 2/12 |
| How much is the EMI on 100000 at 8% for 5 years? | 0/12 | 3/12 | 7/12 |
| Can a manager approve an expense? | 0/12 | 0/12 | 0/12 |

| Round | First pass | Final replay | Detail |
| --- | ---: | ---: | --- |
| 1 | 1/12 | 4/12 | Typed input records and isolated React handlers helped after inspection. |
| 2 | 0/12 | 3/12 | Object form inputs, memoized callbacks and term conventions helped. One further project asks for a start date. |
| 3 | 1/12 | 1/12 | An unreadable archive file initially stopped one map. The final replay reports the missing source and keeps other files. |
| 4 | 1/12 | 1/12 | Only a direct loan calculation answered. |

A direct answer requires an observed result for the requested computation and inputs, with no follow-up click or assumption supplied by the tester. The script does not count a code location, an unrelated proof, a suggested alternative, a required choice or another calculation as an answer. Two archives were unavailable to the original harness. They remain in the first-pass denominator. One exceeded the compressed size limit and required the anonymous tree reader. The other contained invalid UTF-8. All 48 source selections loaded on the final replay. A worker cleanup assertion on a generated long schedule was also reproducible on the earlier version. The current adapter avoids that speculative schedule grid. No result was inferred from the error.

Four final answers used direct function calls, four used simulated React input state and one supplied a typed record. The simulated cases capture the value written by the original handler. They do not check the rendered application. For one mortgage calculator the code had two explicit nonempty repayment choices. Both appeared, with 1,073.64 for repayment and 833.33 for interest only. The reported numbers are software observations, with no claim about a real loan contract or an appropriate currency.

## Reproduce

[The pinned cases](revisions.json) give the revision, question and outcome on each pass, plus the observed input and output of each current answer. From the [app](../../../app/README.md), run the following with Node 24. The only external reads are public GitHub sources. The script neither installs dependencies from those projects nor uses a GitHub write token.

```bash
node scripts/first-questions.ts --all
```

A round number or one listed owner/repo can replace `--all`. Reruns exercise the current build. GitHub availability and runtime limits can change which operations finish. The full run uses the same domain logic as the preview. Browser interaction was checked separately on selected examples.

## What this means

The calculator workflow can preserve a result that a reviewer understands. Coverage remains weak across whole applications. Even though one [earlier expense project](../usability/README.md) now runs two sets of synthetic manager decisions, none of the twelve new expense projects answered the fixed question. Many rely on services or stored records, or have no callable role check. The tax apps need complete input objects, tables or application-specific rules. A loan example is more predictable because the question supplies three common scalar values.

A useful next evaluation would start from a team's known decision and its existing test or redacted fixture. Measure time to the first correctly scoped result and whether an independent reviewer can save a rule that catches a published regression. Score automatically answered questions separately from decisions that need a human to supply context.
