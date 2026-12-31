# 0142 · A guided loan quote and a reversible rounding change

**Accepted for the web preview · 2026-12-30** · [Specification](../../SPEC.md#1-product) · [Presenter guide](../loan-demo.md)

## Context and choice

A first conversation with a team that owns a calculator needs to show why a specific result matters and whether the rule survives an edit. The [personal planner](0141-personal-planner.md) requires owner pairing and can decline. A recorded sequence of answers would hide whether the checker works. Use one public repository, a prepared binding and a reversible edit. The reader can vary the inputs and choose the reason. There is no model call or release decision.

## Contract

The [tour](../../app/server/tour.ts) uses the browser session and the existing same-site API. Connecting via `POST /api/tour` fetches the pinned [Lend-Easy file](https://github.com/PraveenMarappan/Lend-Easy/blob/a976563bbab3f4d698e6ff88c789b66d1d1428de/src/pages/EmiCalculator.tsx#L23-L43) from the anonymous GitHub reader or its 12-hour cache. Verify its digest and a unique original rate expression on every read. A missing file or mismatch stops the run.

`GET /api/tour/:id` resumes a walkthrough only in its originating session. `POST /api/tour/:id` requires the current version. Asking uses the existing question parser with a restricted monthly payment or EMI question. Accept one principal from 1 to 10,000,000 rupees with at most two decimal places, annual interest from 0.1% to 100%, and 1 to 50 whole years. Reject unsupported qualifiers. Show the loan, rate, term in months and substitute screen update. A changed question requires new consent.

Approval executes the isolated original handler in the bounded worker with text form fields and one captured setter. Only its monthly amount enters the observation. Require the existing trace, repeat and output dependency checks. Saving separately reruns the handler, requires the same result and a reason, and creates one active example rule with the standard decision record. The walkthrough and its rule persist together in temporary SQLite storage, separate from public projects, paired access and installations. Recheck the version after asynchronous work. Retained rows can expire after 12 hours and are inaccessible after the session expires.

The change rounds the monthly percentage to two decimals in a disposable copy of the file. Undo checks the original bytes again. Both paths use the saved fixture and the normal source comparison and enforcement workers. Only a complete check of the one stored input can yield a match or a violation. Displayed currency is rounded. Comparison uses full precision. This excludes rendering, surrounding component behavior, other fields and actual billing.

## Compatibility and validation

The change adds a route and reuses the version 5 export. No schema migration, extra package, provider or change to an existing project is required. The tour is deliberately narrower than Map. It depends on a known source revision and cannot establish general onboarding quality.

From `app`, run `node --test test/tour.test.ts test/agent-web.test.ts test/agent-plan.test.ts test/agent.test.ts` and `npm run build`. The offline tests supply different arithmetic to detect canned answers. They check unsupported questions, stale consent, concurrent saves, browser isolation, tampering, missing source, matching and broken rules and restoration. Follow the presenter guide at 8% and 6%. A version 5 export checked against the pinned checkout must pass before the edit, fail on the changed payment and pass after restoration. The surrounding React component is independently unchecked on the modified file.
