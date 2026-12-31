import { demoOperations } from './catalog.ts'
import type { Job } from '../engine/adapters/contract.ts'
import { randomUUID } from 'node:crypto'
import { run, check, scan } from './run.ts'
import { record, revokePending, closeReview, status, type Space, type Review } from '../engine/review.ts'
import { presets } from '../engine/examples.ts'
import type { Pair } from '../engine/types.ts'
export type Pull = {
  number: number
  head: string
  base: string
  title: string
  author: string
  gaps: string[]
  pairs: (Pair & { path: string })[]
  jobs?: Job[]
  sources?: Record<string, string>
}
export async function refresh(space: Space, pr: Review) {
  const violations = []
  for (const f of pr.files) {
    const rules = space.rules.filter(
      (r) => r.active && r.path === f.path && r.operation === f.result.name,
    )
    if (rules.length) violations.push(...(await check(f.after, rules, f.runner)))
  }
  for (const rule of space.rules)
    if (rule.active && !pr.files.some((f) => f.path === rule.path && f.result.name === rule.operation)) {
      const demo = pr.base.startsWith('demo')
        ? demoOperations.find((o) => o.name === rule.operation)
        : undefined
      if (demo) {
        violations.push(...(await check(demo.source, [rule])))
        continue
      }
      violations.push({
        id: rule.id,
        failed: 0,
        checked: 0,
        gap: 'Source missing from this comparison.',
      })
    }
  pr.violations = violations
}
export async function ingest(space: Space, pull: Pull) {
  const old = space.reviews.find((r) => r.number === pull.number)
  if (old && old.head === pull.head && old.base === pull.base && old.state === 'open') {
    await refresh(space, old)
    return old
  }
  if (old) revokePending(space, old, 'Parallax')
  const { pairs, jobs, ...meta } = pull
  const pr: Review = {
    ...meta,
    state: 'open',
    updated: new Date().toISOString(),
    files: [],
    violations: [],
    decisions: {},
  }
  pr.findings = []
  for (const job of jobs ?? []) {
    try {
      const result = await scan(job)
      pr.findings.push(...result.findings)
      pr.gaps.push(...result.gaps)
      pr.files.push(...result.comparisons)
    } catch {
      pr.gaps.push(job.head.path + ' · file inspection did not finish within limits.')
    }
  }
  for (const pair of pairs) {
    try {
      const result = await run(pair)
      if (JSON.stringify(result).length > 1500000)
        throw Error('Evidence is too large. Narrow the domain.')
      pr.files.push({ ...pair, result })
      pr.findings.push({
        path: pair.path,
        line: 1,
        language: 'typescript',
        symbol: result.name,
        tier: result.proof ? 'proven' : 'tested',
        reason: result.proof?.scope ?? result.checked + ' selected examples',
      })
    } catch (e) {
      pr.gaps.push(pair.path + ' · ' + (e as Error).message)
    }
  }
  await refresh(space, pr)
  space.reviews = [pr, ...space.reviews.filter((r) => r.number !== pull.number)]
  record(space, pr, 'Parallax', old ? 'Rechecked' : 'Opened', pull.title)
  return pr
}
export async function demo(space: Space, operation: string) {
  const path = 'src/shipping.ts',
    original = presets['Shipping fees']
  const fix = original.after
    .replace('>= 100', '> 100')
    .replace('return 6;', 'if (member && subtotal === 100) return 8;\n  return 6;')
  const prior = space.reviews[0]
  if (operation === 'merge') {
    if (!prior || status(prior) !== 'Checks passed') throw Error('Resolve all review items first.')
    closeReview(space, prior, true, 'You')
    return
  }
  if (operation === 'start' && prior) return
  if (!['start', 'fix', 'retry'].includes(operation)) throw Error('Unknown demo action.')
  const source =
    prior?.state === 'merged' ? prior.files[0].after : (prior?.files[0]?.before ?? original.before)
  const after = operation === 'fix' ? fix : original.after
  const number = !prior ? 42 : prior.state === 'merged' ? prior.number + 1 : prior.number
  await ingest(space, {
    number,
    title: number === 42 ? 'Adjust member shipping rates' : 'Revisit the shipping threshold',
    author: 'Mira',
    base: 'demo' + number,
    head: randomUUID().replaceAll('-', ''),
    gaps: [],
    pairs: [{ ...original, path, before: source, after }],
  })
}
