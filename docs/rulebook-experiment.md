# First experiment · Can a reviewer trust a short list of changes?

**Proposed protocol, no results yet.** Run before building the hosted app. The [product](product.md) depends on reviewers understanding what changed without reading every execution path or writing a specification first. The premise fails if real changes are too hard to translate, too numerous to summarize or too ambiguous to classify.

## Choose the language and freeze the cases

Start with **Rust**, where Parallax already has checked integer semantics, native replay and Git integration. That makes it possible to separate problems with the review experience from the cost of building a second language adapter. Rust adoption among our eventual buyers remains an assumption.

At `fed2ebf`, [file-level inspection](decisions/0120-repository-graphs.md) accepted 25 of 30 purpose-built example files and none of 147 files under Parallax's own crate source directories. This measures standalone input shape. No conclusion about the number of correct functions or commercial demand follows. Requiring teams to extract and rewrite code for a demo would hide the most likely failure.

1. Pre-register a selection window, project list, source queries and a deterministic ordering before testing. Use published, merged changes to money calculations, balances or quantitative limits with documented expected behavior. Include known fixed mistakes, intentional changes and apparently behavior-preserving refactors. Use benign historical revisions and published examples only.
2. Freeze **30 pairs** from at least three independently maintained repositories. Use 10 for design and seal 20 for evaluation, including an entire unseen project. Aim for 12 documented changes and eight intended refactors in the sealed set, with at least half the set directly about money. Record the actual mix. If this inventory is unattainable, report that product constraint before spending on a new frontend.
3. Pin the exact before and after commit IDs, operation, original build environment, tests, domain, observable values and evidence of intended behavior. Include adjacent unaffected operations. A reviewer independent of the implementation prepares expected differences and unchanged controls before seeing Parallax's answers. Keep disputed intent visible. Do not select for parser success or small files.
4. Candidate leads include [rust-decimal's published rounding fix](https://github.com/paupino/rust-decimal/pull/541) and [Rust's checked duration arithmetic fix](https://github.com/rust-lang/rust/pull/103056). The second is an arithmetic control outside finance. Neither counts as covered until both original revisions run. Decimal internals and mixed signed arithmetic are likely to be difficult. If the available product code is predominantly TypeScript, separately evaluate [Dinero.js rounding](https://github.com/dinerojs/dinero.js/pull/711) and [Medusa discount allocation](https://github.com/medusajs/medusa/pull/3244). Keep language cohorts separate.

## Run it in two passes

**First test access to the code.** Try the ten design pairs without bespoke source rewrites. Record the exact failure stage, dependency closure, build time, integration minutes and manual mapping needed. Require at least five pairs from two projects to run both original implementations within a proposed 30 minutes of operator setup per pair. If that fails, pause the UI. Decide whether reusable extraction, a narrower operation class or a different language would materially change access. Keep failures in the original count. Run published builds under the [worker isolation constraints](roadmap.md#hosting-constraints). No production data or external service calls.

Before building a general enumerator, try to write the best truthful review sheet by hand for each runnable pair. Include the exact conditions, examples, scope gaps and the number of distinct decisions. This tests whether a readable account is even possible. Label it as manual, charge all preparation time to the experiment and give it no automated coverage credit. If the best human account is too long or ambiguous for reviewers, stop there.

**Then test the decisions.** Freeze the translator, predicates, budget, summary templates and optional AI settings before unsealing. Run the original versions against the same inputs in an isolated environment. Show a reviewer the operation, change request, cards and gaps. Hide the patch, solution, added regression tests and expected classifications until scoring. Use a separate comparison group with the ordinary diff, existing CI output and the same change request. Rotate cases between reviewers so nobody sees the same change twice. Record time, questions, corrections, splits and decisions, including “cannot tell.”

Afterward reveal the original regression tests and compare them with the account of changes. A human-written model, source excerpt or replay using a reimplemented function is useful for diagnosis but earns no original-source credit. Verify every displayed example against both actual versions. Preserve any mismatch. Separately score whether the product found a difference, explained it, and supported the right decision.

## Establish what “complete” means

- Freeze a reference outside the product. For small finite domains, independently execute every admissible input pair and compare the exact union of card regions to the observed differences. Include unchanged controls and check the stated relationship within each region.
- For larger domains, use a separately reviewed reference relation and independent checking of coverage, both directions of set inclusion and the card claims. Require the product's own unsatisfiable remainder as well. Record translation assumptions. A solver running the identical formula twice is replay, not an independent reference.
- Where neither reference exists, report **completeness unmeasured**. Examples, tests, reviewer consensus and random sampling can expose a miss but cannot certify absence. A missed documented behavior or disagreement on an unchanged control disqualifies the claim. Keep such pairs in the 20-case denominator.
- Score one decision per independently meaningful outcome. If one card mixes an intended change and a defect, count the required split and the missed decision. Count every underlying decision a reviewer must inspect, including those behind collapsed rows. No credit for shorter lists achieved by hiding unsupported scope.

## Proposed go or stop criteria

These are product bets for a small decision study, not measured performance or statistical guarantees. Freeze them before the holdout run and publish counts beside percentages. A pilot needs all of the following.

| Question | Proposed minimum on the sealed set | Why this matters |
| --- | --- | --- |
| Can we use real code? | At least 15 of 20 pairs run on both original revisions. At least 12 of 20 have independently checked complete accounts, including at least six money cases. | A polished report on a few handpicked files cannot justify installation. |
| Can a reviewer trust the word complete? | Zero false completeness claims, zero incorrect native examples, zero missed known differences labeled unchanged. Every skipped case names its gap. | One false assurance stops any merge-gating plan. Investigate it before rerunning on fresh cases. |
| Is the list short? | At least 80% of independently complete **changed** pairs need at most five decisions after splitting. Report the median, maximum and raw list lengths. | A one-screen review should be normal. Zero-change cases cannot improve this metric. |
| Is it understandable? | At least three independent engineers participate. Across at least eight complete changed pairs, two reviewers per pair, at least 90% of decisions correctly identify the affected inputs, outcome and intended or bug classification. Count abstentions as misses and report reviewer disagreements. | Matching a label by chance is insufficient. Ask reviewers to predict one unseen boundary example. |
| Does it save work? | Median review time at least 25% lower than the matched diff-and-CI comparison, with no drop in classification accuracy. Include all reviewable pairs in the timing comparison. Count incomplete reviews at a predeclared time limit. Report setup and author effort separately. | A clearer explanation that shifts more work onto the author is a weak product. |
| Does it persist? | Recheck at least five accepted decisions against a later historical revision or explicitly labeled controlled edit. Detect every reintroduction, preserve benign rewrites and report stale bindings. | The rulebook must keep paying off after the initial PR. |

Do not count the persistence test as a second independent holdout. At this stage replay saved expectations manually to test their value before automating storage or approvals.

If the underlying behavior cannot be described by short, faithful groups even on the supported pairs, stop the broad behavior review concept. Do not add more AI prose to disguise the failure. If the list works but source coverage fails, isolate that engineering risk. If it works but reviewers do no better than the baseline, reconsider the workflow. A successful experiment still leaves willingness to pay untested. Require repeat use and a named budget owner before forecasting revenue.
