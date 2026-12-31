# 0141 · Personal Codex fallback for missing examples

**Accepted for the private preview · 2026-12-30** · [Specification](../../SPEC.md#1-product) · [Unattended evaluation](../../benchmarks/rulebook/automatic/README.md)

## Context

The [supervised experiment](../../benchmarks/rulebook/agent/README.md) gained four answers on ten projects. It missed its original threshold. The product owner chose to test an automatic version despite that result. It is an experiment in the signed-in personal preview. It has no production release authority.

## Decision

Keep the [existing deterministic checks](0140-assumptions.md) and guided inputs first. On an eligible unanswered finance question about a public TypeScript project, ask one dedicated Codex planner for a structured call. If the current map contains an active checked case for the exact question, show its result and rule instead. Preserve alternatives when the planner declines or fails.

The planner may choose a source target by index, arguments, a linked module or an isolated declaration, named helpers, synthetic state or receiver, a form-value substitute, a single setter capture and a result projection. It may decline. A predicted answer, arbitrary program, unknown key, unavailable source or changed target cannot supply evidence. The planner has no interface to write a rule or approve a test. This choice sacrifices generality in exchange for a smaller execution surface than unbounded generated scripts.

## Approval and execution

* An operator pairs a private browser through a one-use, 60-second sign-in path. Pairing lasts at most the 12-hour browser session. The web service only uses an existing restricted session on the connected ChatGPT plan. The default image has no planner. Ordinary visitors, private installations and the synthetic demo cannot request model work. Stop dispatch at five percent weekly capacity remaining or if plan status cannot be checked. The check happens before each request. It cannot predict the consumption of an already started turn.
* Only a submitted question can trigger the fallback. Send the question and up to 16 selected public files as bounded excerpts, with at most 54,500 source characters and 130 candidate operations. Rank likely paths, omit tests, strip comments and reject some sensitive names. This is not comprehensive secret detection. Use public, nonsensitive samples. The worker receives untrusted data, is instructed not to use tools and has no granted account connections. Reject a response containing a tool call, a different model, a partial reply or a different turn. This check on a transcript does not isolate the planner host. Use a private development computer. A multi-tenant deployment needs a separate unprivileged model service and tenant-specific credentials.
* `POST /api/map/:id/agent` accepts the current SHA, map version and one phase. Planning creates a 15-minute review bound to this session, project, revision and question. Show the exact call, inputs, state, stand-ins and provisional interpretation. The reader can discard it or approve the run. The browser cannot replace the server's proposed call or submit an observed value. Scores from the offline evaluator have no web credentials or approval authority.
* Compile only the pinned code and the checked data bindings in a bounded worker. Guest execution uses QuickJS WebAssembly with no host calls. For a slice, copy the selected declaration by its syntax span, then compare the body bytes. Disclose the omitted initialization. Require a matching traced result, fresh execution, a different result after disabling the body, and a selected value that follows a temporary marker returned by the body. Both interventions use disposable copies. These checks establish dependence on the code. They cannot establish that an input interpretation, business label or simulated condition is appropriate.
* A successful case is **Tested**. Save is a separate decision with a reason. Re-run before saving. Preserve the reviewed binding in version 5 exports. Rebind and verify the current target on refresh and preflight without another model turn. An unavailable binding must remain a gap. One active mapping per operation is supported for this path. Existing rules are never displaced by a proposal.

## Compatibility and validation

Existing versions 1–4 remain readable. A version 5 call cannot be downgraded to a reader that lacks this binding. The service and paired browser instructions are in [the app guide](../../app/README.md#personal-codex-preview). No new runtime dependency or hosted model API key was added. Run the app tests and production build from `app`. Tests cover unpaired requests, replay and save gates, stale revisions, the plan floor, tool-free responses, invalid records, dataflow interventions, the live local checkout and earlier export versions. The separate review found a misleading proposal even though the computation was right. Keep the human decision mandatory.
