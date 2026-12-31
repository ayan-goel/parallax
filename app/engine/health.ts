import { within, violates } from './bounds.ts'
import { sameOperation } from './commitments.ts'
import type { Catalog } from './catalog.ts'
import { inputKey, type Rule } from './rules.ts'
import { display, equal } from './types.ts'
export type Health = {
  status: 'Proven' | 'Tested' | 'Not checked' | 'Broken' | 'Pending' | 'Browser'
  description: string
}
// Maps are immutable snapshots. Multiple rules on an operation can share
// its exact lookup table until a different snapshot replaces it.
const cache = new WeakMap<Catalog['items'][number], Map<string, import('./types.ts').Atom>>()
export function health(map: Catalog | undefined, r: Rule): Health {
  if (r.pending)
    return {
      status: 'Pending',
      description: r.pr ? 'Activates on the reviewed merge.' : 'Needs a second maintainer.',
    }
  if (r.source === 'playground')
    return {
      status: 'Browser',
      description: 'Recheck this rule by comparing the same function in the playground.',
    }
  const gap = (description: string): Health => ({ status: 'Not checked', description })
  if (!map) return gap('Refresh the behavior map for this project.')
  const assisted = r.fixture?.agent ? map.assisted?.filter((item) => sameOperation(item, r)) : []
  const matches = assisted?.length
    ? assisted
    : map.items.filter((i) => i.path === r.path && i.name === r.operation)
  if (matches.length > 1) return gap('The operation mapping needs review.')
  const item = matches[0]
  if (!item || item.gap) return gap(item?.gap ?? 'Inspect this operation in the map to check it.')
  if (!sameOperation(item, r)) return gap('The language, units or scenario changed. Review the mapping.')
  const inputs = (input: Rule['points'][number]['input']) =>
    Object.entries(input)
      .map(([key, value]) => key + ' = ' + display(value, r.unit))
      .join(', ')
  // Cached examples cannot justify a universal. Bind the proof to the exact
  // domain, and require all stored point values for an example-only rule.
  if (r.limit) {
    const limit = r.limit
    const fact = item.facts.find(
      (f) =>
        f.field === limit.field &&
        f.proof &&
        (f.direction ?? 'upper') === (limit.direction ?? 'upper') &&
        !!f.isolated === !!limit.isolated,
    )
    if (
      (!limit.isolated && JSON.stringify(limit.domains) !== JSON.stringify(item.domains)) ||
      (limit.isolated && !!fact && !fact.domains)
    )
      return gap('The domain differs from the reviewed inputs.')
    const bad = item.examples.find(
      (p) => within(limit.domains, p.input) && violates(limit.direction, p.value, p.input[limit.field]),
    )
    if (bad)
      return {
        status: 'Broken',
        description:
          'For ' +
          inputs(bad.input) +
          ' the return value ' +
          (limit.direction === 'lower' ? 'fell below ' : 'exceeded ') +
          limit.field +
          '.',
      }
    return fact && JSON.stringify(fact.domains ?? item.domains) === JSON.stringify(limit.domains)
      ? { status: 'Proven', description: fact.proof!.scope }
      : gap('No verified bound for this revision.')
  }
  if (!r.points.length) return gap('No recorded expectations.')
  const examples =
    (item.additional?.length ? undefined : cache.get(item)) ??
    new Map(
      [...item.examples, ...(item.additional ?? [])].map((p) => [
        inputKey({ input: p.input, expected: p.value }),
        p.value,
      ]),
    )
  cache.set(item, examples)
  let missing = 0
  for (const point of r.points) {
    const key = inputKey(point)
    if (!examples.has(key)) {
      missing++
      continue
    }
    if (!equal(examples.get(key), point.expected))
      return {
        status: 'Broken',
        description:
          'For ' +
          inputs(point.input) +
          ' the rule requires ' +
          display(point.expected, r.unit) +
          ' but the snapshot returned ' +
          display(examples.get(key)!, r.unit) +
          '.',
      }
  }
  return missing
    ? gap(
        (missing === 1 ? 'One input is' : missing + ' inputs are') +
          ' absent from the map. Recheck via preflight.',
      )
    : {
        status: 'Tested',
        description:
          r.points.length === 1
            ? 'Matched the saved expectation.'
            : 'Matched all ' + r.points.length + ' saved expectations.',
      }
}
