import type { Behavior, Example } from '../catalog.ts'
import { title, readable } from '../catalog.ts'
import type { Snapshot } from './contract.ts'
import { inventory, typescript } from './typescript.ts'
import { proveEqual } from './proof.ts'
import { parse, evaluate } from '../runtime.ts'
import { plan, summarize } from '../analyze.ts'
import { display, type Options, type Result } from '../types.ts'

function summary(name: string, rows: Example[], unit: string) {
  const label = title(name)
  if (!rows.length) return 'No usable examples.'
  const x =
    rows.find(
      (r) => typeof r.value === 'number' && r.value > 0 && new Set(Object.values(r.input)).size > 1,
    ) ??
    rows.find((r) => typeof r.value !== 'object') ??
    rows[0]
  const sentence = Object.entries(x.input)
    .map(([k, v]) => readable(k) + ' is ' + display(v, unit))
    .join(' and ')

  const outcome =
    typeof x.value === 'object' && !Array.isArray(x.value)
      ? 'raises ' + x.value.threw
      : 'returns ' + display(x.value, unit)
  return 'In one example, ' + label + ' ' + outcome + ' when ' + sentence + '.'
}
export function unknown(path: string, name: string, gap: string): Behavior {
  return {
    path,
    name,
    language: typescript.language,
    label: title(name),
    summary: gap,
    unit: 'plain',
    domains: {},
    examples: [],
    count: 0,
    facts: [],
    gap,
  }
}

export async function mapFile(snapshot: Snapshot, options: Options = {}): Promise<Behavior[]> {
  const { path, files } = snapshot,
    source = files[path]
  const all = inventory(path, source)
  if (!all.size) return [unknown(path, path.split('/').at(-1)!, 'No executable function bodies found.')]
  try {
    const p = parse(source),
      axes = plan(p, options, p.thresholds)
    const rows = axes.points
    const values = evaluate(p, rows)
    const names = p.params.map((x) => x.name)
    const result: Result = summarize(
      p.name,
      axes.domains,
      rows,
      values,
      values,
      axes.total,
      options.unit,
    )
    const points: Example[] = rows.map((point, i) => ({
      input: Object.fromEntries(names.map((n, j) => [n, point[j]])),
      value: values[i],
    }))
    // Preserve the actual checked points on compact domains, especially
    // exact boundaries a reviewer may later want to pin as a rule.
    const item: Behavior = {
      path,
      name: p.name,
      language: typescript.language,
      label: title(p.name),
      unit: result.unit,
      domains: result.domains,
      count: points.length,
      examples: points,
      facts: [],
      summary: summary(p.name, points, result.unit),
    }
    for (const key of names.slice(0, 3)) {
      if (
        !points.every(
          (x) =>
            typeof x.input[key] === 'number' && typeof x.value === 'number' && x.value <= x.input[key],
        )
      )
        continue
      const comparison = { ...result, proof: undefined as Result['proof'] }
      await proveEqual(source, source, comparison, key)
      if (comparison.proof) {
        const witness =
          points.find(
            (x) =>
              Number(x.input[key]) > 0 &&
              x.value === x.input[key] &&
              Object.values(x.input).some((v) => Number(v) > Number(x.value)),
          ) ?? points.at(-1)!
        item.facts.push({ field: key, proof: comparison.proof, example: witness })
      }
    }
    if (item.facts.length)
      item.summary =
        title(p.name) +
        ' never exceeds ' +
        item.facts.map((f) => readable(f.field)).join(' or ') +
        ' within the selected range.'
    return [item]
  } catch {
    /* Richer modules must earn tested status through real isolated calls. */
  }
  const scan = await typescript.scan({
    base: snapshot,
    head: snapshot,
    watch: [...all.keys()],
    baseline: true,
  })
  return scan.findings.map((f) => {
    const found = scan.comparisons.find((c) => c.result.name === f.symbol)
    if (!found) return unknown(path, f.symbol, f.reason)
    const r = found.result
    const examples = (r.mapRows ?? r.examples).map((v) => ({ input: v.input, value: v.after }))
    return {
      name: f.symbol,
      language: f.language,
      label: title(f.symbol),
      path,
      fixture: found.runner?.fixture,
      omitted: r.omitted?.map((x) => x.input),
      summary: found.runner?.fixture
        ? 'Scenario only. ' + found.runner.fixture.title + '.'
        : summary(f.symbol, examples, r.unit),
      unit: r.unit,
      domains: r.domains,
      examples,
      count: r.checked,
      facts: [],
      context: f.reason,
    }
  })
}
