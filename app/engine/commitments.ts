import { readable, type Behavior, type Example } from './catalog.ts'
import { inputKey, type Rule } from './rules.ts'
import { display, equal } from './types.ts'

export type Match = { rule: Rule; requirement: string; conflict?: boolean }
type Question = { field: string } | { point: Example }

// The first stored catalogs predate language metadata and contain TypeScript
// only. Never transfer their evidence to a different adapter or unit.
export function sameOperation(item: Behavior, rule: Rule) {
  return (
    rule.operation === item.name &&
    rule.path === item.path &&
    rule.unit === item.unit &&
    (rule.lang ?? 'typescript') === (item.language ?? 'typescript') &&
    JSON.stringify(rule.fixture) === JSON.stringify(item.fixture)
  )
}

// A witness for a general claim is only one input. Keep that input
// separate from the claim so approving a point never approves a range.
export function commitments(item: Behavior, rules: Rule[], question: Question): Match[] {
  const matches: Match[] = []
  const key =
    'point' in question
      ? inputKey({ input: question.point.input, expected: question.point.value })
      : undefined
  for (const rule of rules) {
    if (!rule.active || rule.pending || rule.source === 'playground' || !sameOperation(item, rule))
      continue
    if (rule.limit) {
      const { field, domains } = rule.limit
      const requirement = 'Result must be at most ' + readable(field)
      if ('field' in question) {
        if (question.field === field && JSON.stringify(domains) === JSON.stringify(item.domains))
          matches.push({ rule, requirement })
        continue
      }
      const { input, value } = question.point
      if (Object.keys(input).length !== Object.keys(domains).length) continue
      const applies = Object.entries(domains).every(([k, domain]) => {
        if (!Object.hasOwn(input, k)) return false
        const v = input[k]
        if ('values' in domain) return domain.values.some((x) => equal(v, x))
        return typeof v === 'number' && Number.isSafeInteger(v) && v >= domain.min && v <= domain.max
      })
      if (!applies || typeof input[field] !== 'number') continue
      matches.push({ rule, requirement, conflict: typeof value !== 'number' || value > input[field] })
    } else if ('point' in question) {
      const row = rule.points.find((p) => inputKey(p) === key)
      if (row)
        matches.push({
          rule,
          requirement: 'Required result ' + display(row.expected, rule.unit),
          conflict: !equal(row.expected, question.point.value),
        })
    }
  }
  return matches
}
