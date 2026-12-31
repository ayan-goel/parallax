import { type Bound, within, violates } from './bounds.ts'
import type { Scenario } from './adapters/scenarios.ts'
import { equal } from './types.ts'
import type { Atom, Result, Row } from './types.ts'
export type Decision = 'Intended' | 'Bug'
export type Assertion = { input: Row['input']; expected: Atom }
export type Rule = {
  limit?: Bound
  lang?: string
  defaultExport?: boolean
  fixture?: Scenario
  pr?: number
  pending?: boolean
  id: string
  operation: string
  path: string
  decision: Decision
  reason: string
  scope: string
  owner: string
  created: string
  points: Assertion[]
  unit: string
  active: boolean
  source: string
}
export type Violation = {
  id: string
  failed: number
  checked: number
  first?: Assertion & { actual: Atom }
  gap?: string
}
// Older readers cannot rebuild a form from the candidate handler. Refuse
// the export instead of treating its captured value as a direct call.
export function exportVersion(rules: Rule[]) {
  const active = rules.filter((r) => r.active)
  if (active.some((r) => r.fixture?.agent)) return 5
  if (active.some((r) => r.fixture?.recipe)) return 4
  if (active.some(requiresV3)) return 3
  return active.some((r) => r.limit?.direction === 'lower' || r.limit?.isolated) ? 2 : 1
}
export function requiresV3(r: Rule) {
  return (
    !!r.defaultExport ||
    r.points.some((p) =>
      [...Object.values(p.input), p.expected].some(
        (v) => typeof v === 'object' && v !== null && ('bigint' in v || 'record' in v),
      ),
    )
  )
}
export function assertions(rows: Row[], decision: Decision) {
  return rows.map((r) => ({ input: r.input, expected: decision === 'Intended' ? r.after : r.before }))
}
export function inputKey(a: Assertion) {
  return JSON.stringify(Object.entries(a.input).sort(([a], [b]) => a.localeCompare(b)))
}
export function conflict(rules: Rule[], candidate: Rule) {
  if (candidate.limit)
    return rules.find(
      (r) =>
        r.active &&
        r.path === candidate.path &&
        r.operation === candidate.operation &&
        (r.limit?.field === candidate.limit?.field ||
          (!r.limit &&
            r.points.some(
              (p) =>
                within(candidate.limit!.domains, p.input) &&
                violates(candidate.limit!.direction, p.expected, p.input[candidate.limit!.field]),
            ))),
    )
  const index = new Map(candidate.points.map((a) => [inputKey(a), a.expected]))
  return rules.find(
    (r) =>
      r.active &&
      r.operation === candidate.operation &&
      r.path === candidate.path &&
      (r.limit
        ? candidate.points.some(
            (p) =>
              within(r.limit!.domains, p.input) &&
              violates(r.limit!.direction, p.expected, p.input[r.limit!.field]),
          )
        : r.points.some((a) => index.has(inputKey(a)) && !equal(index.get(inputKey(a)), a.expected))),
  )
}
export function selection(result: Result, index: number, single?: number) {
  const group = result.changes[index]
  if (!group) throw Error('Unknown change.')
  const rows = single === undefined ? group.rows : [group.rows[single]]
  if (!rows[0]) throw Error('Unknown example.')
  return { rows, scope: single === undefined ? group.when : JSON.stringify(rows[0].input) }
}
