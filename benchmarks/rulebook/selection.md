# TypeScript pilot selection, 2026-12-30

Recorded before querying candidates or testing code. Window 2020-01-01 through
2025-12-31 UTC. Query GitHub merged PRs by title in dinerojs/dinero.js,
medusajs/medusa and date-fns/date-fns (reserve project), in that order.
Use #711 and #3244 from the proposal as the first two development leads, then
alternate Dinero and Medusa, first eligible PR per turn, to ten. Prefer one
intended refactor in each project's next slot. Reserve the next 20, alternating
all three projects and preferring refactors until eight, then changes. Exhausted
queues may be skipped. Preserve failed attempts after selection.

Query each keyword separately, first 100 hits sorted by creation ascending,
union by PR and order by increasing PR number. For Dinero use round, rounding,
allocate, scale, distribute, multiply, divide, convert, refactor. For Medusa
use rounding, discount, tax, totals, refund, refactor. For date-fns use round,
rounding, difference, refactor. Include changes to existing numeric TypeScript
operations in money or quantity calculations with stated intent or an
illustrative test. Include intended behavior-preserving implementation changes.
Exclude translations, docs, type-only, infrastructure, release, tests only,
new operations and unrelated changes. Exclude sensitive subjects. Screen by
PR descriptions and changed paths, inspect diff to resolve ambiguity. Never
filter by parser support, source size, dependencies or ability to execute.
Record deviations, actual mix, and missing evidence. No substitution after
testing starts. No human review study or holdout scoring during development.

## Inventory amendment before inspecting source or running tests

The initial search yielded four date-fns titles, none describing relevant
numeric operations. Dinero returned ten titles, with three historical fixes
likely on the earlier JavaScript branch, one TypeScript lead and no numeric
refactor. To retain a quantitative comparison group, keep both nominated
leads, then cycle **es-toolkit, Medusa, Remeda, Dinero** for development.
Reserve date-fns exclusively for holdout. Extend date-fns terms to
roundToNearestMinutes, differenceInDays, differenceInMonths, differenceInHours,
differenceInMinutes, differenceInYears, differenceInWeeks, differenceInSeconds,
differenceInBusinessDays, hoursToMinutes, daysToWeeks, secondsToMinutes,
millisecondsToSeconds. Add toss/es-toolkit and remeda/remeda using clamp,
round, floor, ceil, sum, mean, median, range, randomInt, average, minBy, maxBy,
chunk, take, drop. For these utility repositories count quantity limits on
arrays and ranges, including nonpositive bounds. Exclude random generation.
Prefer the first intended numeric refactor per project where available, then
the first eligible changes. For Medusa begin at the documented totals service
TypeScript migration (#911), excluding the migration itself. Keep all other
rules. Attempts to find 20 reserved candidates are inventory work only.

## Reserve inventory clarification after development replay

The amendment added repositories without specifying holdout rotation among
them. For provisional inventory only, take ten Medusa slots (Dinero had no
remaining eligible TypeScript hits) and ten non-money slots in cycles of
date-fns, es-toolkit and Remeda. Prefer refactors within each project, then
take changes in PR order. Reserve complete module candidates by PR metadata
and changed paths only. Date-fns had no development exposure. Do not load
these sources in the analyzer or native runner. This is an unscored reserve
list, pending an independent adjudicator, full operation and test mapping,
and a separate holdout freeze. It is not a blinded experiment.

## Screening record and limitations

The GitHub REST query for each term was `GET /search/issues` with
`q=repo:<name> is:pr is:merged in:title <term> merged:2020-01-01..2025-12-31`,
`sort=created`, `order=asc`, `per_page=100`. The Medusa tax query returned
144 matches, so its last 44 were outside that term's window. Verify merge
metadata with `/repos/<name>/pulls/<number>` and first parent with
`/repos/<name>/git/commits/<merge_commit_sha>`. Several changes landed on
intermediate branches. They need not represent independent production releases.

- Dinero #85, #424 and #628 changed JavaScript. Only #711 qualified.
- Medusa #950 and #951 landed on the tax feature branch. #979 included the
  JavaScript-to-TypeScript transition on develop and overlapped those changes.
  #1017 affected JavaScript. The next eligible change was #1236. No pure
  behavior-preserving Medusa refactor was identified for the development
  turn by the original refactor keyword. Mixed fixes and migrations were
  excluded from that slot.
- es-toolkit #167 and Remeda #288 were performance rewrites. The next
  es-toolkit runtime changes were #79 and #218. Remeda #309 altered only
  types, so #564 followed #288.
- The reserve is provisional. Date-fns migrations and earlier JavaScript
  fixes did not count. For Medusa we skipped new pricing or response fields,
  flag plumbing, non-TypeScript code and umbrella merges of selected changes.
  Cleanup and performance work found via tax and totals titles is labeled
  tentatively. Remeda #785 mixes typing and optimization. es-toolkit #701
  mentions type compatibility alongside new tests, so runtime eligibility
  needs confirmation. A reserve candidate can fail screening.

This is an internal, mutable registration, with no external timestamp.
The initial selection text had SHA-256
`8630152c9546fc930c6500283d37b867d39e268e580e8b607c8792a37fe3d1ac`.
Through the inventory amendment it was
`ce6948d437104e5ba415dd4c02e125376f284d2724a0768e5d4dfd500f2fbbd3`.
The development cases including sample inputs were frozen as
`e9203bb5b533b46e6ec420209bb70e2d061ce2619a9139f63b3c606648c9cb90`
before native replay. This records the order of work and does not prove
blinding.
