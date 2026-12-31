import { relation, within, violates, type Direction } from './bounds.ts'
import { readable, type Behavior, type Example } from './catalog.ts'
import { inputKey, type Rule } from './rules.ts'
import { display, equal } from './types.ts'

export type Match = { rule: Rule; requirement: string; conflict?: boolean }
type Question = { field: string; direction?: Direction } | { point: Example }

// The first stored catalogs predate language metadata and contain TypeScript
// only. Never transfer their evidence to a different adapter or unit.
export function sameOperation(item: Behavior, rule: Rule) {
  return (
    rule.operation === item.name &&
    rule.path === item.path &&
    rule.unit === item.unit &&
    !!rule.defaultExport === !!item.defaultExport &&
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
      const requirement = 'Result must be ' + relation(rule.limit.direction) + ' ' + readable(field)
      if ('field' in question) {
        const fact = item.facts.find(
          (f) => f.field === field && (f.direction ?? 'upper') === (question.direction ?? 'upper'),
        )
        if (
          question.field === field &&
          (question.direction ?? 'upper') === (rule.limit.direction ?? 'upper') &&
          !!fact?.isolated === !!rule.limit.isolated &&
          JSON.stringify(domains) === JSON.stringify(fact?.domains ?? item.domains)
        )
          matches.push({ rule, requirement })
        continue
      }
      const { input, value } = question.point
      if (!within(domains, input) || typeof input[field] !== 'number') continue
      matches.push({ rule, requirement, conflict: violates(rule.limit.direction, value, input[field]) })
    } else if ('point' in question) {
      const row = rule.points.find((p) => inputKey(p) === key)
      if (row)
        matches.push({
          rule,
          requirement:
            typeof row.expected === 'object' && 'record' in row.expected
              ? 'This rule covers all ' + Object.keys(row.expected.record).length + ' returned fields.'
              : 'Required result ' + display(row.expected, rule.unit),
          conflict: !equal(row.expected, question.point.value),
        })
    }
  }
  return matches
}
