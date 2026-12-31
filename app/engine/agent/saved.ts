import { sameOperation } from '../commitments.ts'
import type { Catalog } from '../catalog.ts'
import type { Rule } from '../rules.ts'
import { equal } from '../types.ts'

// Never use the original answer as a substitute for fresh evidence.
// The proposal, active rule, operation and exact question must still agree.
export function savedObservation(map: Catalog, rules: Rule[], question: string) {
  const active = rules.filter((r) => r.active && !r.pending && r.fixture?.agent?.question === question)
  if (active.length !== 1) return
  const rule = active[0]
  const matches = [...map.items, ...(map.assisted ?? [])].filter((i) => sameOperation(i, rule))
  if (
    matches.length !== 1 ||
    matches[0].gap ||
    matches[0].examples.length !== 1 ||
    rule.points.length !== 1
  )
    return
  const item = matches[0]
  return { item, rule, conflict: !equal(item.examples[0].value, rule.points[0].expected) }
}
