// A fixture is reviewed data plus a probe, supplied only by the protected
// base. Both revisions see the same probe and explicitly listed substitutes.
import type { Atom, Domain, Row } from '../types.ts'
import type { Executable, Job, Scan } from './contract.ts'
import { compileOperation, replayModule } from './module.ts'
import { inventory } from './typescript.ts'
import { summarize } from '../analyze.ts'
export type Scenario = {
  title: string
  symbol: string
  inputs: Record<string, Atom>[]
  probe: string
  mocks?: Record<string, string>
  aliases?: Record<string, string>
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
    const node = inventory(side.path, side.files[side.path]).get(symbol)
    if (!node) throw Error('One revision has no matching declaration.')
    const plain = await compileOperation(side, 'observe', names, scenario)
    const raw = replayModule(plain, data)
    const traced = await compileOperation(side, 'observe', names, scenario, node.body)
    const check = replayModule(traced, data)
    if (JSON.stringify(check) !== JSON.stringify(raw))
      throw Error('Instrumentation changed the outcome.')
    return { raw, plain, source: node.source }
  }
  const a = await prep(job.base),
    b = await prep(job.head)
  if ([...a.raw, ...b.raw].every((v) => typeof v === 'object' && !Array.isArray(v)))
    throw Error('No successful observations for this fixture.')
  const result = summarize(symbol, domains, data, a.raw, b.raw, data.length, 'plain')
  result.sampled = true
  const mocks = Object.keys(scenario.mocks ?? {})
  const conditions =
    scenario.title +
    ' · observed through the probe' +
    (mocks.length ? ' · test doubles: ' + mocks.join(', ') : '')
  result.gaps.push(conditions)
  f.tier = 'tested'
  f.reason = conditions
  // Storing the exact bundle permits later replay of the same scenario.
  report.comparisons.push({ before: a.source, after: b.source, path: f.path, result, runner: b.plain })
}
