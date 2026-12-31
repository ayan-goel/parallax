# Parallax engineering guide

[The specification](../SPEC.md) owns the requirements, delivery order and acceptance criteria.

- [The living rulebook](product.md) describes the proposed hosted experience and the evidence behind each reviewer decision.
- [Interface review](interface-review.md) covers the design checklist, first use and mobile behavior.
- [Loan demo](loan-demo.md) gives the presenter script and setup checklist for a real calculation and a simulated edit.
- [First experiment](rulebook-experiment.md) tests the idea on existing code before building the app.
- [Draft a first check](repository.md#draft-a-first-check) from a committed source without solver or provider access.
- [Check your repository](repository.md) runs an ordered list of Rust checks under a protected base commit.
- [Offline fee review](fee-review.md) follows one policy change and compiled regression through a verified fix.
- [Architecture](architecture.md) explains component responsibilities and trust boundaries.
- [Policy replay](policy-replay.md) rechecks saved coverage and assertion witnesses on local or committed manifests.
- [Signed approval records](signed-approvals.md) verify a detached reviewer signature under a current policy.
- [Late settlement](../examples/late-settlement/README.md) distinguishes provisional timeouts from irreversible declines.
- [Recovery between payment and receipt](../examples/provider-gap/README.md) compares two identical local restart states with different external postings.
- [Two in-flight keys](../examples/inflight/README.md) checks wrong-key replies and delayed duplicates across local crashes.
- [Delivery after a crash](../examples/delivery/README.md) models replies and duplicate dispatches separately.
- [Agent workflow](agents.md) covers offline inspection, typed drafts, critique and optional Codex access.
- [Rust advisor](rust-advice.md) tests one comparison edit without writing to the source file.
- [Strategy checks](strategy.md) validate case splits and one-binding repairs.
- [Fallible Rust methods](fallible-rust.md) compare success tags and payloads under checked integer arithmetic.
- [Rust replay](source-replay.md) reconstructs the model and repeats compiled observations.
- [Reviewed replay](reviewed-replay.md) rechecks baseline reviews, model receipts and signed authority.
- [Trace reduction](trace-reduction.md) removes state-preserving loops before an observed failure.
- [State replay](state-replay.md) regenerates reset and successor obligations from the original system.
- [Contract replay](composition-replay.md) checks prerequisites, the abstract attempt and any refinement.
- [Inspection spans](expression-spans.md) locate arithmetic expressions and branch conditions.
- [Rust helper correspondence](rust-helper.md) checks a selected function against its graph body and contract.
- [Rust caller inspection](rust-calls.md) compares straight-line dependencies with an explicit graph.
- [Graph assembly](assembly.md) connects separately supplied modules under pinned interfaces.
- [Graph replay](graph-replay.md) checks the evidence at each dependency.
- [Graph benchmark](graph-benchmark.md) measures the cost of checking concrete predecessors.
- [State search measurements](state-search-cost.md) compare the same histories with shared preparation.
- [Evidence history](history.md) archives and replays local model, induction and Rust comparison results.
- [Pull request reports](ci.md) explains summaries and revision-bound annotations.
- [Financial evaluation v2](finance-v2.md) adds five state families and a concrete history per state case.
- [Financial evaluation](financial-evaluation.md) measures proof coverage and known regressions.
- [Git evidence replay](git-audit.md) verifies saved comparisons and their CI summaries.
- [Git revisions](revisions.md) compares committed functions against a base policy.
- [Overlapping refunds](../examples/interleaving/README.md) tests stale reads and conflicting retries.
- [Shared reservations](../examples/reservations/README.md) covers two pending refunds across a crash.
- [Product roadmap](roadmap.md) separates proposed delivery stages from existing engine capabilities.
- [Development](development.md) covers tools, tests and documentation.
- [Model and report v1](model-format.md) specifies operators, checks and evidence.
- [Refunds](../examples/refunds/README.md) shows how conservation can hold despite a duplicate credit.
- [Merchant fees](fees.md) defines the financial example and boundary cases.
- [Incremental verification](incremental-verification.md) describes milestone 2 and the limits on reuse.
- [Cache benchmark](cache-benchmark.md) compares 4,096-node workloads with forced verification.
- [Evaluation](evaluation.md) defines metrics and evidence quality.
- [Milestone 0](milestone-0.md) records the reset and release decision tests.

## Decision register

| Record | Status |
| --- | --- |
| [0006 · Intentional change](decisions/0006-verification-scope.md) | Change semantics retained. Migration superseded by 0008. |
| [0007 · Repository structure](decisions/0007-repository-structure.md) | Documentation conventions retained. Layout superseded by 0008. |
| [0008 · Financial verification](decisions/0008-finance.md) | Workspace retained. Roadmap revised by 0011. |
| [0009 · Checked models and evidence](decisions/0009-model-evidence.md) | Accepted model semantics and report v1 |
| [0010 · Commands and Codex review](decisions/0010-cli-and-review.md) | Accepted command boundaries and first agent |
| [0011 · Parallax and continuous verification](decisions/0011-parallax.md) | Accepted name, scope and milestone order |
| [0012 · Impact diagnostics](decisions/0012-impact.md) | Accepted fresh comparison and diagnostic v1 |
| [0013 · Specification approval](decisions/0013-review.md) | Accepted comparison and trusted baseline gate |
| [0014 · Local proof reuse](decisions/0014-local-reuse.md) | Opt-in, private storage and report v2 |
| [0015 · Restricted Rust](decisions/0015-restricted-rust.md) | Accepted paired source grammar and compiled replay |
| [0016 · Composition](decisions/0016-composition.md) | One modeled call, prerequisite checks and optional refinement |
| [0017 · State invariants](decisions/0017-induction.md) | Supplied invariants and finite histories |
| [0018 · Delegated review](decisions/0018-delegated-review.md) | Independent agents can approve project requirements |
| [0019 · Two-key ledger](decisions/0019-ledger.md) | Shared refund cap and durable per-key credits |
| [0020 · Settlement](decisions/0020-settlement.md) | First matching notification and delivery order |
| [0021 · Recovery](decisions/0021-recovery.md) | Lost acknowledgement and provider deduplication |
| [0022 · Bounded search](decisions/0022-bounded-search.md) | Shortest observed failure over a finite event alphabet |
| [0023 · Call graphs](decisions/0023-call-graphs.md) | Concrete call sites and joint contract assumptions |
| [0024 · Rust branches](decisions/0024-branch-returns.md) | Nested return expressions and lossless scales |
| [0025 · Evidence replay](decisions/0025-evidence-replay.md) | Input digests, concrete observations and fresh Z3 agreement |
| [0026 · Store coordination](decisions/0026-store-coordination.md) | Durable quarantine, eviction and process coordination |
| [0027 · Agent workflow](decisions/0027-agent-workflow.md) | Draft and critique proposals, check case coverage and replay repairs |
| [0028 · Approval records](decisions/0028-approval-records.md) | Optional exact-file review gate with independent roles |
| [0029 · Subscription transport](decisions/0029-codex-transport.md) | Proxy settings and bounded Codex event processing |
| [0030 · Git revisions](decisions/0030-git-revisions.md) | Immutable local Git inputs and protected policy |
| [0031 · Shared reservations](decisions/0031-reservations.md) | Two commitments and durable issuance across crashes |
| [0032 · Dependency discovery](decisions/0032-discovery.md) | Validate impact against fresh typed graph checks |
| [0033 · CI reports](decisions/0033-ci.md) | Protected policy, summaries and annotations |
| [0034 · History](decisions/0034-history.md) | Archive model evidence and replay ordered revisions |
| [0035 · Finance corpus](decisions/0035-finance-corpus.md) | Frozen cases, coverage and performance |
| [0036 · Agent sessions](decisions/0036-agent-session.md) | Private requests for an existing agent session |
| [0037 · Overlapping refund attempts](decisions/0037-interleaving.md) | Two workers recheck capacity and keys at commit |
| [0038 · Rust replay](decisions/0038-source-replay.md) | Regenerate a restricted comparison and compiled witnesses |
| [0039 · Contract replay](decisions/0039-composition-replay.md) | Rebuild a single-call proof chain |
| [0040 · Graph benchmark](decisions/0040-graph-benchmark.md) | Measure prerequisite checks separately from downstream reuse |
| [0041 · Expression spans](decisions/0041-expression-spans.md) | Locate source expressions and their enclosing branches |
| [0042 · Graph replay](decisions/0042-graph-replay.md) | Replay every site and the caller from a typed graph |
| [0043 · Source history](decisions/0043-source-history.md) | Archive Rust pairs and explicitly enable compiled replay |
| [0044 · Search preparation](decisions/0044-search-compilation.md) | Share compiled programs within a bounded search |
| [0045 · Graph assembly](decisions/0045-graph-assembly.md) | Resolve typed dependencies across explicit module files |
| [0046 · Cold conflicts](decisions/0046-cold-conflicts.md) | Reconcile competing solver results before cache publication |
| [0047 · Git evidence replay](decisions/0047-git-audit.md) | Reconstruct protected Git inputs and CI output |
| [0048 · Session review](decisions/0048-review-session.md) | Review prose rules in an existing agent session |
| [0049 · Delivery](decisions/0049-delivery.md) | Check conflicting retries and delayed replies through crashes |
| [0050 · Branch coverage](decisions/0050-branch-coverage.md) | Compare guarded return paths with compiled Rust |
| [0051 · Impact memory](decisions/0051-impact-memory.md) | Measure sampled process-tree memory and tail latency |
| [0052 · Signed approval](decisions/0052-signed-approval.md) | Bind a detached signature to the protected policy and review |
| [0053 · Reviewed replay](decisions/0053-reviewed-replay.md) | Reconstruct baseline and approval checks before replay |
| [0054 · Input modes](decisions/0054-input-modes.md) | Enforce exclusive CLI modes and named agent fields |
| [0055 · Publication pressure](decisions/0055-publication-pressure.md) | Check eviction and per-claim origins under competing writers |
| [0056 · State replay](decisions/0056-state-replay.md) | Bind induction evidence to the original system and claims |
| [0057 · Rust guards](decisions/0057-rust-guards.md) | Check unsigned comparisons, negated flags and short-circuit alternatives |
| [0058 · Rust advice](decisions/0058-rust-advice.md) | Recheck a proposed operator edit and every old counterexample |
| [0059 · Advisor evidence](decisions/0059-advisor-evidence.md) | Retain verification on provider file errors and replay compiled violations while approval is pending |
| [0060 · Model advice inputs](decisions/0060-advice-input-errors.md) | Distinguish invalid requests before login from direct Codex failures |
| [0061 · Draft comparison](decisions/0061-draft-comparison.md) | Compare successive proposals, their assumptions, citations and examples under local review |
| [0062 · Draft revision](decisions/0062-draft-revision.md) | Preserve prior IDs, scope and typed observations before critique |
| [0063 · Committed modules](decisions/0063-git-modules.md) | Verify implementation changes under a fixed caller across local Git revisions |
| [0064 · Two in-flight keys](decisions/0064-inflight.md) | Distinguish equal refunds by key through delivery, crash and completion |
| [0065 · Implementation sharing](decisions/0065-shared-callees.md) | Share passing proofs within one graph and replay each independently |
| [0066 · Induction history](decisions/0066-state-history.md) | Replay original system documents across revisions and preserve changed invariants |
| [0067 · Chained guards](decisions/0067-chained-guards.md) | Check up to four guard terms while preserving older Rust replay |
| [0068 · Rust advice replay](decisions/0068-rust-advice-replay.md) | Recheck a suggestion, both compiled comparisons and the original violations |
| [0069 · Cross-claim consistency](decisions/0069-cross-claim.md) | Reject a proof contradicted by any observed assignment in its model run |
| [0070 · Model advice replay](decisions/0070-strategy-replay.md) | Rebuild splits, diagnoses and model suggestions under the original policy |
| [0071 · Repair consistency](decisions/0071-repair-consistency.md) | Compare every replacement proof with all original counterexamples |
| [0072 · Git policy review](decisions/0072-git-policy.md) | Compare requirements at two exact Git revisions independently of the implementation |
| [0073 · Inspection at one input](decisions/0073-inspection-inputs.md) | Identify evaluated comparisons and the selected scale for one assignment |
| [0074 · Focused advice](decisions/0074-focused-advice.md) | Filter candidate comparisons at a compiled violation before requesting a suggestion |
| [0075 · Offline fee review](decisions/0075-fee-review.md) | Exercise local policy, source checks, advice and history together |
| [0076 · Transfer before receipt](decisions/0076-provider-gap.md) | Distinguish a lost payment from a duplicate after a crash |
| [0077 · Bounded search prefixes](decisions/0077-search-prefixes.md) | Reuse only identical event positions from the previous successful history |
| [0078 · Trace reduction](decisions/0078-trace-reduction.md) | Shorten a history while preserving every retained transition and the first failure |
| [0079 · Late settlement](decisions/0079-late-settlement.md) | Prevent two outstanding attempts while permitting retry after final decline |
| [0080 · Financial reachability](decisions/0080-finance-reachability.md) | Check first failing histories separately from the proof corpus |
| [0081 · Policy replay](decisions/0081-policy-replay.md) | Reproduce changed policy witnesses and verify Git identities |
| [0082 · Rust caller wiring](decisions/0082-rust-call-wiring.md) | Compare typed calls to the source argument order without executing the caller |
| [0083 · Committed Rust callers](decisions/0083-committed-callers.md) | Check both caller sources and retain the two graph decisions |
| [0084 · Rust helper correspondence](decisions/0084-rust-helper.md) | Check an individual modeled helper against restricted Rust and compiled observations |
| [0085 · Rust helper replay](decisions/0085-helper-replay.md) | Reconstruct each obligation and compiled observation for the selected site |
| [0086 · Helper arithmetic](decisions/0086-helper-methods.md) | Round up and saturate a sum in whole-body u64 helper functions |
| [0087 · Graph source coverage](decisions/0087-graph-sources.md) | Check every helper, caller wiring and the complete graph together |
| [0088 · Graph source replay](decisions/0088-graph-sources-replay.md) | Audit all selected sources together and retain the original outcome |
| [0089 · Committed graph sources](decisions/0089-committed-graph-sources.md) | Pin a base graph and every proposed Rust file to immutable Git objects |
| [0090 · Receipt retirement](decisions/0090-receipt-retirement.md) | Expose a second payment from an old duplicate or a new send after cleanup |
| [0091 · State strategies](decisions/0091-state-strategy.md) | Freeze reset and transition guarantees across a model edit or case split |
| [0092 · State advice](decisions/0092-state-advice.md) | Check an advisor’s edit against every business rule and both state obligations |
| [0093 · Trace comparison](decisions/0093-trace-comparison.md) | Locate the first changed value per output and the first failure on each side |
| [0094 · State impact](decisions/0094-state-impact.md) | Identify changes to business, reset and transition claims with fresh verification |
| [0095 · State proof reuse](decisions/0095-state-cache.md) | Separate system-bound proof keys and replay every query without the store |
| [0096 · State review](decisions/0096-state-review.md) | Review the invariant and the ordered state and event inputs together |
| [0097 · Reviewed induction](decisions/0097-reviewed-induction.md) | Require the same reviewed bytes for state verification and replay |
| [0098 · Git impact](decisions/0098-git-impact.md) | Bind model and state impact to two immutable implementation revisions |
| [0099 · Split consistency](decisions/0099-split-consistency.md) | Check original and generated proofs against each other’s concrete samples |
| [0100 · Repair samples](decisions/0100-repair-samples.md) | Challenge proofs in both models with original and replacement inputs |
| [0101 · Rust repair samples](decisions/0101-rust-repair-samples.md) | Recheck translated proofs across both sides of a suggested Rust edit |
| [0102 · Prepared evaluation](decisions/0102-prepared-evaluation.md) | Retain type-checked programs within a batch of independent assignments |
| [0103 · Committed state policies](decisions/0103-committed-state-review.md) | Pin all four state policy inputs before comparison and replay |
| [0104 · Refund review](decisions/0104-refund-review.md) | Check a recorded edit, both payment histories and the resulting verified revisions |
| [0105 · Subscription client](decisions/0105-subscription-events.md) | Reject conflicting logins and tool activity in direct Codex requests |
| [0106 · Rust input diagnostics](decisions/0106-rust-input-diagnostics.md) | Explain why a source item falls outside the restricted grammar |
| [0107 · Module identity](decisions/0107-module-identity.md) | Translate a closed trait implementation and compare independent native observations |
| [0108 · Finite conversions](decisions/0108-amount-specialization.md) | Validate exact outputs and reverse conversions for seven reviewed calls |
| [0109 · Percentage examples](decisions/0109-percentage-examples.md) | Preserve binary64 values and error contexts for the direct constructor cases |
| [0110 · Percentage rule](decisions/0110-percentage-rule.md) | Prove the post-parse decision over all binary64 encodings and u8 precisions |
| [0111 · Module replay](decisions/0111-module-replay.md) | Reconstruct the complete module report and replay the exact proof |
| [0112 · Percentage JSON](decisions/0112-percentage-json.md) | Distinguish value and field errors and compare the original JSON test sequence |
| [0113 · Fallible Rust](decisions/0113-fallible-rust.md) | Compare closed tuple wrappers with checked arithmetic and replay both result fields |
| [0114 · Fallible revisions](decisions/0114-fallible-revisions.md) | Pin fallible method comparison and audit to the same committed objects |
| [0115 · Private helper methods](decisions/0115-fallible-helpers.md) | Bind private method calls and argument order to both revisions |
| [0116 · Custom errors](decisions/0116-custom-errors.md) | Distinguish explicit fieldless errors in model and native replay |
| [0117 · External trait declarations](decisions/0117-external-trait.md) | Compile a separately checked signature and bind both implementations to it |
| [0118 · Repository checks](decisions/0118-repository-checks.md) | Run a protected check list and audit every selected Git comparison |
| [0119 · Starter checks](decisions/0119-init-check.md) | Draft unapproved equivalence policies and validate the complete source grammar |
| [0120 · Repository graph checks](decisions/0120-repository-graphs.md) | Bind reviewed graphs and their complete candidate helper inventory to repository checks |
| [0121 · The living rulebook](decisions/0121-living-rulebook.md) | Accepted product direction and proposed experiment. No runtime change. |
| [0122 · TypeScript playground](decisions/0122-typescript-playground.md) | Compare isolated functions over explicit finite selections |
| [0123 · Review workspaces](decisions/0123-review-workspace.md) | Check versioned repository decisions and retain history |
| [0124 · Language adapters](decisions/0124-language-adapters.md) | Separate model proofs, replayed examples and unverified operations |
| [0125 · Scenario replay](decisions/0125-scenario-replay.md) | Separate shared execution reach from distinct observations and rule decisions |
| [0126 · Current behavior](decisions/0126-current-behavior.md) | Make the map, evidence-backed questions and independent rules available before a pull request |
| [0127 · Snapshot rule status](decisions/0127-snapshot-health.md) | Compare approved expectations with a mapped revision and preserve scenario scope |
| [0128 · Partial observations](decisions/0128-partial-observations.md) | Preserve paired samples and list every omitted generated input |
| [0129 · Answers and rules](decisions/0129-answers-and-rules.md) | Show obligations and disagreements alongside matching observations |
| [0130 · Codex Stop hook](decisions/0130-codex-stop.md) | Connect optional local preflight to the end of an agent turn |
| [0131 · Typed calls](decisions/0131-typed-calls.md) | Use bounded, traced receiver and record examples while retaining unresolved inputs |
| [0132 · Numeric limits in modules](decisions/0132-numeric-limits.md) | Distinguish tested inputs and lower or upper bounds on an isolated integer declaration |
| [0133 · Structured test inputs](decisions/0133-literal-inputs.md) | Replay documented literal argument trees with exact scenario identity and bounded record observations |
| [0134 · Boundaries and exact integer calls](decisions/0134-boundary-inputs.md) | Check adjacent rounding values, imported records, anonymous defaults and exact BigInt arguments |
| [0135 · Larger public repositories](decisions/0135-large-maps.md) | Read selected public files at an immutable GitHub revision when an archive exceeds the bounded download |
| [0136 · Test setup replay](decisions/0136-test-setups.md) | Run a bounded setup and require the exact selected operation and assertion result on each revision |
| [0137 · Local offline dependency replay](decisions/0137-native-cases.md) | Replay a reviewed package pack in an isolated owner-selected container with no release authority |
| [0138 · Test-linked operation discovery](decisions/0138-test-discovery.md) | Check a bounded set of further source files from a pinned map and retain active rule scenarios through refresh |
| [0139 · From a question to one checked rule](decisions/0139-first-use.md) | Rank observed behavior, separate source clues from results and replay a chosen input against a pinned module before accepting its rule |
| [0140 · Questions with missing inputs](decisions/0140-assumptions.md) | Recheck fully specified calculations, ask for missing inputs and mark simulated decisions separately from live application behavior |
| [0141 · Personal Codex fallback](decisions/0141-personal-planner.md) | Review agent-selected inputs, verify a real call and replay the approved case on a later revision |
| [0142 · Guided loan demo](decisions/0142-loan-demo.md) | Replay one approved quote against a temporary rounding edit and undo it without a live planner |
| [0143 · Workspace navigation](decisions/0143-workspace.md) | Separate the map, questions and repository setup while preserving scope and approvals |

Record the next decision under `docs/decisions/`. Document context, alternatives, tradeoffs, migration and validation. Update this register, the affected guide and the spec in the same change.
