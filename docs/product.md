# Parallax · The living rulebook

**Product direction accepted December 30, 2026.** The company rulebook is the product. The [web preview](../app/README.md) and local engine implement part of this target. GitHub checks are one integration. [SPEC §1](../SPEC.md#1-product) owns the product contract. The [roadmap](roadmap.md) proposes delivery stages and the [first experiment](rulebook-experiment.md) tests whether this experience is possible.

> When code changes, show me what a customer will experience differently. Let me decide what was supposed to change. Remember that decision the next time a person or an agent edits the code.

## Start from the current system

1. **Map.** Select a repository and a revision. See operations in plain language, examples, evidence strength, the input scope and unchecked files. Distinguish what was observed from what was approved. A default branch snapshot must be useful before the first PR.
2. **Ask.** A finance colleague can ask “Can a refund exceed the charge?” Show [matching active rules](decisions/0129-answers-and-rules.md) separately from what the code returned. An answer should show the operation, one real example and any exact proof boundary. Give an honest “not checked” for unsupported questions, services or extra conditions.
3. **Rulebook.** Write the expected result for an input or adopt a checked relationship such as an upper bound. Keep who decided, why, the evaluated revision and which behavior that rule protects. Open [the snapshot status](decisions/0127-snapshot-health.md) to see which rules already hold, which disagree with the current code and which need more evidence, even without a diff.
4. **Enforce.** A coding agent can check a worktree before showing an edit. GitHub can check a PR. Both should identify the same active obligations. [Decision 0126](decisions/0126-current-behavior.md) defines the initial map and standalone approvals.
5. **Later.** Compare redacted production observations with active rules under an explicit event mapping and alert on drift. Verify rewrites against the same operations across adapters. Runtime examples alone can neither promote policy nor prove equivalence.

The current [question and rule workflow](decisions/0139-first-use.md) can replay one new input on a supported calculator. A returned record, a user-approved expectation and a clue from an unchecked source file are distinct. The [first-use trials](../benchmarks/rulebook/usability/README.md) track questions that remained unanswered.

[Guided inputs](decisions/0140-assumptions.md) expose the conditions behind an example. A complete request can trigger a fresh test. A missing term, rate convention or jurisdiction should prompt a specific question. A simulated decision can support a narrow rule but cannot establish real production access. The [48-project check](../benchmarks/rulebook/questions/README.md) separates direct first answers from guided and post-development results.

The [private Codex preview](decisions/0141-personal-planner.md) can propose a specific call for an unanswered question. The reader must see and approve every substitute before execution. Keep a tested value separate from a proposed business interpretation. The [unattended trial](../benchmarks/rulebook/automatic/README.md) shows why both are needed.

The [guided loan demo](loan-demo.md) shows one complete decision on a fixed public calculation. The input mapping and later edit are prepared. Approval, execution, rule creation and replay are live. The [walkthrough contract](decisions/0142-loan-demo.md) keeps the example separate from a team’s rulebook.

## Who needs this

A payments engineer changes a fee threshold. The diff is one character. A reviewer needs to know which customers pay a different amount, whether an unrelated price changed and why the previous team chose that boundary. The answer may be scattered across a ticket, a test and a conversation with someone who left. The next AI rewrite can erase that decision in seconds.

Start with the team that owns pricing, fees or balance adjustments. Its engineering lead is responsible for losses and review time. A designated human owns each rule. A developer or coding agent proposes a change. A reviewer decides intent, and an auditor can reconstruct that decision later. The first comparison must be useful before the reviewer writes a formal specification.

**The unit of review is a decision about observable behavior.** It may span many lines or many input values. The durable asset is the approved rule and its history. A pull request is one occasion to consult or change it.

## What a reviewer sees

Imagine the original plan charges 2.9%. A proposed enterprise discount should start **above** $1 million in prior settled monthly volume. The patch starts it **at** $1 million. The issue supplies the intended boundary. The two programs alone cannot tell us which side of it the business meant.

| Proposed review of the fee change | Concrete replay | Human decision |
| --- | --- | --- |
| Enterprise merchants above $1 million enter the 2.5% tier. | At $1,000,000.01 of prior volume, a $100 payment costs $2.90 before and $2.50 after. | **Intended**. Preview the new pricing rule. |
| Enterprise merchants exactly at $1 million also get the discount. | At $1,000,000.00 of prior volume, the same payment costs $2.90 before and $2.50 after. | **Bug**. Keep the original fee at equality. |

These are illustrative cards for the [fee fixture](fees.md). Each card shows its exact condition and rounding rule on expansion. Both rates round down to cents. A one-cent payment costs zero under either rate. It belongs to neither set of **changed outputs**, even though the pricing formula changed. Include that example as a boundary control. Say which payments **can** cost less, never that every eligible payment costs less.

Without the intended threshold, the first draft might group the entire inclusive tier. Show the inclusive endpoint, a point on either side and a **Split here** control. A human must be able to accept one part and reject another. One broad card with a single example can conceal a second decision.

After the author fixes the comparison, recheck the same baseline. The equality case must disappear from the differences, remain visible as a resolved bug and survive as a regression rule. The approved rate must hold throughout the intended region, including payments whose rounded fee did not change. The next refactor must still satisfy both obligations even if the function is renamed.

### What remains in the rulebook

After review and the corrected merge, a future engineer opening **Merchant fee** should be able to read these decisions without recovering the original Rust.

| Stable rule | What must hold on every future implementation | Example retained |
| --- | --- | --- |
| Enterprise rate | For enterprise merchants with more than 100,000,000 prior settled cents this month, charge the whole-cent floor of 250 times payment cents divided by 10,000. | A $100 payment at $1,000,000.01 of prior volume costs $2.50. |
| Standard rate | For everyone else, including the exact threshold, use 290 in the same formula. | A $100 payment at $1,000,000 costs $2.90. One cent below also costs $2.90. |

The change from a flat rate to two tiers is a one-time transition. The table records the lasting policy. The old flat-rate assertion stays attached to that historical baseline. Requiring every new baseline to still charge a flat rate would reject the next correct change. If a new proposal changes the standard rate to 2.8%, show the existing standard-rate rule, the newly affected region and a concrete old/new price before offering a replacement.

## Surfaces and workflow

| Surface | User action | What Parallax must return |
| --- | --- | --- |
| **Connect a repository** | Install on selected repositories. Choose a protected branch, owners and one operation worth protecting. | Preview readable files, supported and skipped paths, inferred units and observable results. Ask the owner to confirm uncertain mappings. Show why a file is unsupported. |
| **First comparison** | Pick a historical PR or a current branch. Confirm the inputs and observations. | Compare the two versions even with an empty rulebook. Show existing behavior as evidence. Never silently adopt the old implementation as policy. |
| **Agent preflight** | A developer or agent checks a proposed patch before requesting review. | Return rule IDs, exact inputs, before and after values, failing conditions, unclassified differences and coverage gaps. An agent can revise and rerun. It cannot approve an exception. |
| **GitHub Check** | Open or update a PR. | One summary pinned to the exact commits and rulebook revision. Show broken rules, newly observed changes, unchanged areas with evidence, and unchecked areas. Link to the review. Supersede stale runs. |
| **Behavior review** | Expand, split or classify each card as **Intended** or **Bug**. Leave uncertain cases pending. | Plain language, units, one real replay, nearby controls, affected rules, evidence strength, assumptions and source locations. Preview exactly what future changes would have to satisfy. |
| **Rulebook** | Find an operation, edit a rule or inspect its history. | Show active and proposed versions, who approved each, when and why, examples on both sides of each boundary, mapped implementations, last verified revision and unresolved conflicts. |
| **Coverage and evidence** | Investigate a gap or reproduce a decision. | Show the denominator, omitted observations, unverified dependencies, timeouts, evidence inputs and reproduction instructions. Separate proof scope from repository coverage. |

A possible first view is **2 changes · 1 broken rule · 1 unchecked dependency**. Counts can overlap. A broken rule may refer to the same change card. The reviewer should never need to count duplicate solver findings or interpret JSON. A known rule can also be broken by both versions even when there are zero differences.

## What “every change” can mean

For one operation, freeze the base and candidate, the admissible inputs, relevant initial state and environment, input mapping, observable fields, units, error semantics and assumptions. Include result tags, error codes and declared effects as well as values. Validate that the domain is nonempty. Report newly accepted or rejected inputs as changes. Never silently intersect two different domains, assume away a failing input or drop an observation because one version cannot produce it.

If the changed source has no trusted mapping, list that source as unchecked even when all mapped operations pass. If the issue says to change behavior but the candidate leaves it unchanged, show the unmet requirement separately. Difference discovery alone cannot spot an omitted change.

A **card** describes a set of inputs and the exact before/after relationship for all observations on that set. Its example is one member. The following is a proposed algorithm for deterministic, total operations.

1. **Construct the difference.** For agreed inputs `X`, let `B(x)` and `C(x)` be the two typed observation records. Define `Δ(x) = X(x) ∧ B(x) ≠ C(x)`. Include ordinary errors as explicit outcomes. An unmodeled panic, unresolved mapping or undefined operation leaves a gap. It cannot serve as an ordinary unequal value or a proof of equality.
2. **Find one real case.** Ask the solver for a difference outside all verified cards so far. Replay the exact input through both original versions in isolation. Compare the native results with the model. A discrepancy invalidates the affected translation and its dependent claims. A model-only example must be labeled as such.
3. **Generalize carefully.** Propose a readable condition from branch boundaries, existing rule guards and observed relationships. Include rounding, sign, error and eligibility boundaries. Split when a different action or rule is implicated. An AI may suggest labels or partitions. A deterministic checker must validate each one.
4. **Check every card.** Prove that its condition is feasible, implies a real difference and entails the displayed before/after relationship. Keep the verified regions disjoint, or subdivide overlaps into explicit intersections. Represent simultaneous changes to multiple fields together. If a generalization fails, narrow it or retain just the example.
5. **Check what remains.** Ask whether `Δ ∧ ¬(R₁ ∨ … ∨ Rₙ)` is satisfiable. A witness starts the next card. Only a conclusive unsatisfiable remainder, checked cards and complete mappings justify **Complete for the stated model and scope**. A search budget, failed replay, timeout or unreadable residual yields **Partial** with the reason. Zero examples alone never means unchanged.

Block whole verified regions between queries. Blocking individual inputs can produce billions of redundant cards. Prefer a short exact formula and a boundary example. Combine regions only when the merged condition is equivalent to their union, the same explanation holds and the reviewer can still separate distinct decisions. Preserve the detailed partition. An overview may collapse cards with an explicit count. Never truncate the underlying list to make the metric look good.

Render the condition, direction, units and quantities from checked data. Free-form AI prose stays advisory. Reject a summary that swaps `>` for `≥`, hides an exception or calls a returned value a payment actually sent. Keep examples, model proofs, native confirmation and unchecked scope visible as separate facts. [Current engine semantics](../SPEC.md#paired-obligations) cover supplied claims. The discovery and completeness loop above is new work.

## How a decision becomes a lasting rule

**Intended.** Show a proposed rule in plain English beside its exact predicate, assumptions and examples. Ask whether it applies to one example, an entire region or a durable invariant. A click on a sample alone records only that sample. Require explicit human confirmation of a broader rule. Verify that the new implementation satisfies it and preserves required behavior elsewhere. Store the enduring obligation against a stable operation and reference formula. “May differ here” alone is too weak to protect the next release.

**Bug.** Preserve the failing example immediately. Block resolution until the expected result is specified or linked to an existing rule. The reviewer can choose the old behavior only after confirming it was right. A fix must satisfy the approved expectation and all unaffected rules. Rejecting a PR must not erase the bug record. A regression example can be retained independently of that PR through rule review.

**Rule change.** Compare the old and proposed scope, guard, assertion, units, dependencies and exceptions. Exhibit an input that loses protection where possible. Detect overlapping obligations with incompatible outputs and identify the affected owners. Keep both visible and block activation if conflict checking is inconclusive. No last-writer-wins rule. An explicit replacement must identify the superseded revision, the retained region, its justification and the new approval. Retirement and narrowing are reviewable changes.

**Authority and history.** A designated human independent of the proposal author approves a specific rule revision and its exact scope. AI may draft, critique and suggest repairs. Commit messages, copied flags, an agent response or a passing solver cannot authorize product policy. Record stable IDs, parent revisions, organization and reviewer identities, role at decision time, reason, timestamp, PR, exact revisions, rule and mapping digests, proof inputs, tool versions and replay references in an append-only history. Protect access and minimize retained code and sensitive examples.

Keep the old rulebook active while a replacement is pending. Evaluate a proposed transition against the protected version and separately check the proposed rules. Revalidate against the exact merge result before activation. A rebase, new commit, dependency change, concurrent policy edit or revoked authority invalidates affected pending decisions. Recompute and show the difference. Activate only the reviewed transition for the resulting revision. An abandoned PR activates nothing. Retain prior decisions and record any rollback as another revision.

**Merge status.** Start advisory. A future required check passes only when all required rules hold, reviewed intent covers every difference, all required scope has been checked and the run matches the current revision. Show **Broken rule**, **Needs decision**, **Incomplete** and **Tool error** separately, even when several apply. Never convert an unknown into approval. GitHub branch protection remains a separate customer decision.

## What exists and where trust stops

| Available in the local engine | Work needed for the hosted product |
| --- | --- |
| [Starter and repository checks](repository.md) read pinned Git objects, keep the base policy and flag uncovered Rust paths. | Discover relevant operations across real modules, explain unsupported dependencies and avoid forcing owners to create a manifest first. |
| [Typed claims and Z3](model-format.md), [fallible Rust](fallible-rust.md) and [call graphs](graph-sources.md) check supplied properties and replay selected inputs. | Enumerate differences, justify the completeness of a short list, reproduce them in existing builds and retain source mappings. Graph callers today are inspected only. |
| [Policy comparison](policy-replay.md), [signed records](signed-approvals.md), [history](history.md) and [replay](source-replay.md) support local review and evidence. | Authenticate human decisions, handle concurrent approvals and keep a durable, versioned rulebook. Existing approval flags and local records are insufficient for hosted authority. |
| [Agent workflows](agents.md) can draft, critique and propose edits. [CI output](ci.md) can report selected checks. | Give agents the same protected preflight as humans, add the GitHub App, reviewer inbox, evidence access and isolated workers. |
| [State verification](state-replay.md) checks explicit reset and transition models. [Trace comparison](trace-comparison.md) compares supplied histories. | Establish which real transactions and external effects the model represents. Report unverified gaps between the model and deployed services. |

### State, external systems and rewrites

For a refund retry, the balance alone can agree while two transfers were issued. Compare ordered effects, state and responses over the same event history. Show reset assumptions, timing and any bound on retries or interleavings. A modeled inductive argument needs valid initial states and preservation at every step. Finite trace agreement cannot establish that.

For databases, specify isolation, uniqueness, failure and commit boundaries. A proof assuming atomic reservation cannot establish that two independent workers use one transaction. For providers, freeze the agreed behavior of duplicate requests, late acknowledgements and timeouts. Record discrepancies in simulated or recorded responses separately. Never invoke a live payment endpoint to replay a PR. If relevant behavior depends on an unmodeled service, name the gap.

For a rewrite, keep a language-independent operation ID, versioned types, state, error taxonomy, units and observation contract. Each implementation needs a reviewed adapter. Check mapping coverage, integer width, overflow, rounding, nulls, ordering, side effects and exceptions before comparing. Run the same boundary examples on both implementations and prove only what the accepted semantics cover. Retain the human rule and history. Regenerate the implementation evidence. A translated test suite alone cannot justify a claim of cross-language equivalence.
