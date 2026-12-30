# TypeScript historical access pilot · 2026-12-30

**7 of 10** development pairs ran as isolated operations from whole original
TypeScript modules. **2 of 5** money pairs ran. Five pairs in two projects
ran with ordinary relative imports alone. The two money successes required
manual import bindings, and one also used a fixed feature flag. No upstream
builds or test suites ran. No results here establish whole-project behavior,
exhaustive coverage, an automatic translation, a human verdict or time saved.

[Selection](selection.md) records the search and amendments.
[Cases](cases.json) records the first parent (`base`) and merged commit
(`head`), source path, entry point, test path at the merge, reason for
inclusion and ordered argument lists. Combine these fields as
`https://github.com/<repo>/blob/<head>/<test>` for the published tests.
[Observations](observations.json) v1 uses the same pair and input order.
Observe return data or error name and message, retaining negative zero
explicitly. The sample excludes effects, type-level API changes and mutation.
A missing pair carries a gap instead of empty result arrays.

## Manual review sheet

Six of 33 paired calls differed across four fixes. Three intended refactors
matched on their examples. This is a manual description of the tested points,
with **completeness unmeasured** even when a predicate seems simple.

| Merged PR and operation | Reviewable question and native examples | Paired calls changed / run | Base + head seconds |
|---|---|---:|---:|
| [Dinero #711](https://github.com/dinerojs/dinero.js/pull/711) · up | Should positive exact quotients and zero avoid the extra unit? With divisor 10, amounts 0, 10, 20 went from 1, 2, 3 to 0, 1, 2. Amount 15 stayed 2. Negative 1 stayed negative zero. | 3 / 8 | 0.792 + 0.822 |
| [Medusa #3244](https://github.com/medusajs/medusa/pull/3244) · calculate | Should tax use the line discount once? Three units at 100, tax 25%, line discount 2 and rounded unit discount 1 produced 74 → 75. Discount 1 with unit discount 0 still produced 75. | 1 / 4 | 0.728 + 0.555 |
| [es-toolkit #167](https://github.com/toss/es-toolkit/pull/167) · sum | Did changing the iteration preserve dense array sums? Empty stayed 0. The sum of 0.1 and 0.2 stayed 0.30000000000000004. | 0 / 4 | 0.652 + 0.681 |
| [Medusa #950](https://github.com/medusajs/medusa/pull/950) · getTaxTotal | Manual cart taxes should be deferred unless forced. Service graph unavailable. | — | — |
| [Remeda #288](https://github.com/remeda/remeda/pull/288) · chunk | Did the allocation rewrite preserve positive integral chunk sizes? Grouping four values by three kept a final group of one. | 0 / 4 | 0.598 + 0.771 |
| [es-toolkit #79](https://github.com/toss/es-toolkit/pull/79) · round | Should fractional precision raise an error? For 1.2345 at precision 3.1, 1.2343860767615331 became an Error with message “Precision must be an integer.” Precision 3 stayed 1.235. | 1 / 4 | 0.603 + 0.686 |
| [Medusa #951](https://github.com/medusajs/medusa/pull/951) · getTaxTotal | Does order completion retain the correct tax lines? Direct effect of new cart and order guards uncertain. Service graph unavailable. | — | — |
| [Remeda #564](https://github.com/remeda/remeda/pull/564) · chunk | Did the loop rewrite preserve positive integral chunk sizes? Four values grouped by two still yielded two equal-sized groups. | 0 / 4 | 1.152 + 0.610 |
| [es-toolkit #218](https://github.com/toss/es-toolkit/pull/218) · drop | Should a negative count keep everything? On [1,2,3], −1 changed [3] to [1,2,3]. At −3 both kept all three. | 1 / 5 | 0.692 + 0.930 |
| [Medusa #1236](https://github.com/medusajs/medusa/pull/1236) · getAllocationItemDiscounts | Include adjustments matching the discount. Service graph unavailable. | — | — |

Each runnable row presents one manual review question. These counts give no
automatic decision credit. Deriving grouping rules independently, testing
whether reviewers agree and measuring baseline review times remain open.

## Scope and effort

- Declared TypeScript versions on both sides were 4.8.4 in Dinero (Turbo),
  ^4.4.4 in Medusa's package (Jest), ^5.4.5 in es-toolkit (Vitest, Yarn 4.2.2),
  ^4.7.2 in Remeda #288 and ^5.3.3 in #564 (Vitest). Exact historical CI
  environments and resolved lockfiles were not reconstructed. Source is
  transpiled to ES2022 modules without type checking using the pinned current
  compiler. No source functions were reimplemented or extracted.
- Dinero uses its original number calculator and comparison enum. The loader
  binds three original utility exports directly and bypasses unrelated barrel
  exports. Only `up` with denominator 10 was exercised. Other rounding modes,
  other calculators and public API wiring remain unchecked.
- Medusa #3244 binds the original tax utility directly and injects an always-off
  flag router. The synthetic case has one non-inclusive line and no shipping.
  Its observable is tax, not the cart discount or total in the upstream
  integration test. The three skipped services require an unreviewed runtime
  including `medusa-interfaces`, model imports and provider wiring. Stopped at
  dependency review before invoking those services.
- es-toolkit uses three standalone modules. Remeda uses the original `purry`
  helper with data-first calls. All arrays are ordinary dense arrays. No claims
  about sparse arrays, callbacks, absent arguments beyond the round default,
  nonpositive chunk sizes, `dropRight` or the rest of any PR.
- [Adjacent checks](controls.json) were added **after** the first replay.
  One unchanged operation per runnable pair matched its specified output at
  both revisions. These checks are separate from the 33 main calls.
- The timed repeat spent 10.272 seconds total in 14 worker invocations,
  including loading the compiler, transpilation, module linking, input/output
  and controls. Network acquisition is separate. Shared discovery, mapping
  and harness construction took approximately ten minutes of agent wall time
  through repeat replay. There was no per-pair operator stopwatch or human
  setup measurement. The [experiment](../../docs/rulebook-experiment.md)
  setup-time criterion remains unverified.

## Reproduce from the repository root

Tested with unprivileged Linux x86-64 (Ubuntu, kernel 6.8, Landlock ABI 4),
libseccomp2 2.5.5, Python 3.12.3, Node 24.22.1 and TypeScript 5.9.3 from
the app lockfile. Use the official Linux Node binary with the library paths
listed in [isolate.py](isolate.py). If app dependencies are absent, first run
`npm ci --prefix app --ignore-scripts --no-audit --no-fund`. This installs
the local app dependencies only. Use a new private cache.

```bash
python3 -B benchmarks/rulebook/test_trial.py
cache="$(mktemp -d)"
python3 -B benchmarks/rulebook/replay.py --fetch "$cache"
python3 -B benchmarks/rulebook/replay.py "$cache" > "$cache/run.json"
cmp benchmarks/rulebook/observations.json "$cache/run.json"
```

The first command with `--fetch` only downloads public source at the selected
commit IDs and checks [SHA-256 pins](sha256.json) and the control digests.
The second uses the cache offline and rechecks the bytes. Missing sources,
unexpected dependencies or a failed isolation step stop the run. Timings go
to stderr. Compare the complete output byte for byte, including the gaps.

[The worker](worker.mjs) runs once per revision with an empty environment,
no inherited descriptors beyond stdio, a system call allowlist excluding
sockets, Landlock file access limited to the runtime and libraries, no new
privileges and Node permissions enabled. The compiler and selected sources
arrive via stdin. Limits per process include three CPU seconds, five wall
seconds, 1.5 GiB address space, 96 MiB V8 old space and 64 KiB per output
file. Only reviewed pins belong here. This harness has no tenant isolation
or independent security audit and is unsuitable for arbitrary submissions.

## Reserve inventory

[Twenty provisional additional pairs](reserve.json) across four projects
include ten money cases, five likely refactors and fifteen likely changes.
The target was eight refactors. Two date-fns pairs introduce a project absent
from development. These are PR metadata and path candidates only. No
execution, analyzer results or holdout scoring. Multiple PRs touch related
operations, and they may be correlated. For example, several change Medusa's
tax-inclusive pricing. Independent review must confirm eligibility, exact
operation and test mappings, labels and controls before sealing the evaluation.
Do not use these candidates for engineering feedback.

## General playground comparison

The first scalar-only parser accepted zero of these ten whole files. After adding explicit errors, numeric defaults, arrays, simple sums and slices, the [playground results](playground.json) record three accepted pairs out of ten. All three are utility code. None of the five money pairs ran in the general playground. This is an in-sample measurement with deliberately selected example inputs after inspecting the development set. The comparison for PR 79 includes precision 3.1. PR 218 includes negative counts. No alternate source, custom import wiring or extracted body was passed to this path.

From app/ run `node scripts/measure.ts /path/to/pinned/cache` with the raw files from the reproduction above. The observed 32 inputs on the three pairs differ from the independent native run's 33 across seven pairs. No holdout scoring or human review was performed. The need for manual setup on both runnable money cases is a serious adoption risk. The evidence does not establish shorter review time or completeness.
