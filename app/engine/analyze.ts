import { describe } from './describe.ts'
import { domainFor, evaluate, parse } from './runtime.ts'
import {
  display,
  equal,
  type Atom,
  type Options,
  type Domain,
  type Result,
  type Row,
  type Change,
} from './types.ts'
export const LIMIT = 12000
function size(d: Domain) {
  return 'values' in d ? d.values.length : d.max - d.min + 1
}
function enumerate(d: Domain, count: number, thresholds: number[]) {
  if ('values' in d) return d.values.slice(0, count)
  if (size(d) <= count) return Array.from({ length: size(d) }, (_, i) => d.min + i)
  const nums = new Set<number>()
  for (const x of [
    d.min,
    d.max,
    0,
    ...thresholds.flatMap((t) => [Math.floor(t), Math.floor(t) - 1, Math.floor(t) + 1]),
  ]) {
    if (x >= d.min && x <= d.max && nums.size < count) nums.add(x)
  }
  for (let i = 1; i <= count && nums.size < count; i++)
    nums.add(d.min + Math.floor((size(d) - 1) * (i / (count + 1))))
  return [...nums].sort((a, b) => a - b)
}
export function plan(program: ReturnType<typeof parse>, options: Options, thresholds: number[]) {
  const params = program.params
  const domains = Object.fromEntries(
    params.map((p) => [p.name, domainFor(p, options.domains?.[p.name])]),
  )
  if (Object.keys(options.domains ?? {}).some((x) => !Object.hasOwn(domains, x)))
    throw Error('Input names changed. Reset the range to match your function.')
  const total = Object.values(domains).reduce((a, d) => a * size(d), 1)
  // Allocate the shortest dimensions first to preserve Boolean combinations.
  let budget = LIMIT
  const counts = new Map<string, number>()
  const sorted = [...params].sort((a, b) => size(domains[a.name]) - size(domains[b.name]))
  sorted.forEach((p, i) => {
    const n = Math.min(size(domains[p.name]), Math.floor(budget ** (1 / (sorted.length - i))))
    counts.set(p.name, n)
    budget = Math.floor(budget / n)
  })
  const axes = params.map((p) => enumerate(domains[p.name], counts.get(p.name)!, thresholds))
  let points: Atom[][] = [[]]
  for (const axis of axes) points = points.flatMap((t) => axis.map((x) => [...t, x]))
  return { domains, total, points }
}
function card(rows: Row[], domains: Record<string, Domain>, unit: string, sampled: boolean): Change {
  const first = rows[0]
  const fixed = rows.every((r) => equal(r.before, first.before) && equal(r.after, first.after))
  const title = fixed
    ? display(first.before, unit) + ' → ' + display(first.after, unit)
    : typeof first.before === 'number' && typeof first.after === 'number'
      ? first.after > first.before
        ? 'Higher return values'
        : 'Lower return values'
      : 'Different results'
  const examples = [...new Set([rows[0], rows[Math.floor(rows.length / 2)], rows.at(-1)!])]
  return { title, when: describe(rows, domains, unit), count: rows.length, rows, examples }
}
export function analyze(before: string, after: string, options: Options = {}): Result {
  const a = parse(before),
    b = parse(after)
  if (a.name !== b.name || JSON.stringify(a.params) !== JSON.stringify(b.params))
    throw Error('Both functions need the same name and ordered parameter names and types.')
  const { domains, total, points } = plan(a, options, [...a.thresholds, ...b.thresholds])
  const inputs = a.params.map((p) => p.name)
  const values = evaluate(a, points),
    next = evaluate(b, points)
  const result = summarize(a.name, domains, points, values, next, total, options.unit)
  if (
    result.exhaustive &&
    total <= 1200 &&
    Object.values(domains).filter((d) => 'min' in d).length === 1 &&
    a.params.filter((p) => p.kind !== 'number').every((p) => p.kind === 'boolean') &&
    inputs.length <= 2
  ) {
    result.mapRows = points.map((p, i) => ({
      input: Object.fromEntries(inputs.map((name, j) => [name, p[j]])),
      before: values[i],
      after: next[i],
    }))
  }
  return result
}
export function summarize(
  name: string,
  domains: Record<string, Domain>,
  points: Atom[][],
  values: Atom[],
  next: Atom[],
  total: number,
  format?: string,
): Result {
  const inputs = Object.keys(domains)
  const rows = points.map((point, i) => ({
    input: Object.fromEntries(inputs.map((k, j) => [k, point[j]])),
    before: values[i],
    after: next[i],
  }))
  const changed = rows.filter((r) => !equal(r.before, r.after))
  const exhaustive = points.length === total
  const unit = ['usd', 'cents'].includes(format ?? '') ? format! : 'plain'
  const gaps = exhaustive
    ? []
    : ['The input space exceeds the run budget. Only the shown examples were checked.']
  // Group by exact transitions first. For high-cardinality arithmetic keep
  // the direction and every exact witness instead of inventing a formula.
  const pairCount = new Set(changed.map((r) => JSON.stringify([r.before, r.after]))).size
  const groups = new Map<string, Row[]>()
  for (const row of changed) {
    const key =
      pairCount <= 8
        ? JSON.stringify([row.before, row.after])
        : typeof row.before === 'number' && typeof row.after === 'number'
          ? row.after > row.before
            ? 'higher'
            : 'lower'
          : 'different'
    if (!groups.has(key)) groups.set(key, [])
    groups.get(key)!.push(row)
  }
  const changes = [...groups.values()]
    .map((rs) => card(rs, domains, unit, !exhaustive))
    .sort((x, y) => x.count - y.count)
  return {
    name,
    parameters: inputs,
    domains,
    unit,
    checked: points.length,
    total,
    exhaustive,
    changed: changed.length,
    changes,
    gaps,
    examples: rows
      .filter((r, i) => equal(r.before, r.after) && i % Math.max(1, Math.ceil(rows.length / 128)) === 0)
      .slice(0, 128),
  }
}
