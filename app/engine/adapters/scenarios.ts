import { declarationSlice } from './slice.ts'
// A fixture is reviewed data plus a probe, supplied only by the protected
// base. Both revisions see the same probe and explicitly listed substitutes.
import type { Atom, Domain, Row } from '../types.ts'
import type { Executable, Job, Scan } from './contract.ts'
import { compileOperation, replayModule } from './module.ts'
import { inventory } from './typescript.ts'
import { summarize } from '../analyze.ts'
export type Scenario = {
  literalTest?: string
  title: string
  symbol: string
  inputs: Record<string, Atom>[]
  probe: string
  mocks?: Record<string, string>
  aliases?: Record<string, string>
  isolate?: string
  doubles?: Record<string, string>
}
function points(s: Scenario) {
  const names = Object.keys(s.inputs[0] ?? {})
  if (
    !names.length ||
    names.length > 8 ||
    s.inputs.length > 256 ||
    JSON.stringify(s).length > 24000 ||
    names.some((k) => !/^\w+$/.test(k))
  )
    throw Error('Use 1–256 named example inputs.')
  const data = s.inputs.map((row) => {
    if (JSON.stringify(Object.keys(row)) !== JSON.stringify(names))
      throw Error('Examples need identical input names in order.')
    return names.map((k) => row[k])
  })
  const domains: Record<string, Domain> = Object.fromEntries(
    names.map((k, i) => [k, { values: [...new Set(data.map((d) => d[i]))] }]),
  )
  return { names, data, domains }
}
export async function applyScenario(job: Job, scenario: Scenario, report: Scan) {
  const { symbol } = scenario
  const f = report.findings.find((v) => v.symbol === symbol)
  if (!f || f.tier !== 'unchecked') return
  const { names, data, domains } = points(scenario)
  const prep = async (side: Job['base']) => {
    if (scenario.isolate) {
      if (scenario.isolate !== symbol.split('.')[0]) throw Error('Unrelated fixture target')
      const entries = Object.entries(scenario.doubles ?? {})
      if (entries.some(([name]) => !/^[a-zA-Z_$][a-zA-Z0-9_$]*$/.test(name)))
        throw Error('Expected a simple fixture name.')
      const code = declarationSlice(
        side.path,
        side.files[side.path],
        scenario.isolate,
        entries.map(([name]) => name),
      )
      side = { path: side.path, files: { [side.path]: code } }
      // Append the declarations after the instrumented original slice to
      // retain locations. These dependencies are explicit in the review.
      for (const [name, body] of entries) side.files[side.path] += '\nconst ' + name + ' = ' + body + ';'
    }
    const node = inventory(side.path, side.files[side.path]).get(symbol)
    if (!node) throw Error('One revision has no matching declaration.')
    const plain = await compileOperation(side, 'observe', names, scenario)
    const raw = replayModule(plain, data)
    const traced = await compileOperation(side, 'observe', names, scenario, node.body)
    const reached: boolean[] = []
    const check = replayModule(traced, data, reached)
    if (JSON.stringify(check) !== JSON.stringify(raw))
      throw Error('Instrumentation changed the outcome.')
    return { raw, plain, source: node.source, reached }
  }
  const a = await prep(job.base),
    b = await prep(job.head)
  if ([...a.raw, ...b.raw].every((v) => typeof v === 'object' && 'threw' in v))
    throw Error('No successful observations for this fixture.')
  const indices = data.flatMap((_, i) => (a.reached[i] && b.reached[i] ? [i] : []))
  if (!indices.length) throw Error('No common input reached both revisions.')
  const result = summarize(
    symbol,
    domains,
    indices.map((i) => data[i]),
    indices.map((i) => a.raw[i]),
    indices.map((i) => b.raw[i]),
    indices.length,
    'plain',
  )
  result.sampled = true
  const mocks = [...Object.keys(scenario.mocks ?? {}), ...Object.keys(scenario.doubles ?? {})]
  const conditions =
    scenario.title +
    (scenario.isolate
      ? ' · isolated declaration · observed through the probe'
      : ' · observed through the probe') +
    (mocks.length ? ' · test doubles: ' + mocks.join(', ') : '')
  result.gaps.push(conditions)
  f.tier = 'tested'
  f.reason = conditions + ' · ' + indices.length + ' shared inputs'
  f.reached = indices.length
  // One reviewed assertion may exercise several nested functions. Only the
  // parent observation becomes a decision, even when many callbacks ran.
  const parent = report.comparisons.find(
    (item) => symbol.startsWith(item.result.name + '.') && item.runner?.artifact === b.plain.artifact,
  )
  if (parent) {
    f.via = parent.result.name
    f.reason += ' · shared with ' + f.via
    return
  }
  b.plain.fixture = scenario
  // Storing the exact bundle permits later replay of the same scenario.
  report.comparisons.push({ before: a.source, after: b.source, path: f.path, result, runner: b.plain })
}
