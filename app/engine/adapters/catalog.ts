import { plansFor } from './forms.ts'
import { replayRequests } from './trials.ts'
import { approvalProbe } from './approval.ts'
import { compileOperation, replayModule } from './module.ts'
import { attachTrials } from './trials.ts'
import type { TrialInput } from '../trials.ts'
import { sourceHints } from './source-hints.ts'
import ts from 'typescript'
import { recordSummary } from '../record-answer.ts'
import { observations } from './numeric.ts'
import { relation, within, violates } from '../bounds.ts'
import type { Behavior, Example } from '../catalog.ts'
import { title, readable, representative, recordedQuote, testStep } from '../catalog.ts'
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
    rows.find((r) => typeof r.value !== 'object' || !('threw' in r.value)) ??
    rows[0]
  const sentence = Object.entries(x.input)
    .map(([k, v]) => readable(k) + ' is ' + display(v, unit))
    .join(' and ')

  const outcome =
    typeof x.value === 'object' && 'threw' in x.value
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

export async function mapFile(
  snapshot: Snapshot,
  options: Options = {},
  scenarios: import('./scenarios.ts').Scenario[] = [],
  requests: TrialInput[] = [],
): Promise<Behavior[]> {
  const { path, files } = snapshot,
    source = files[path]
  const all = inventory(path, source)
  if (!all.size) return [unknown(path, path.split('/').at(-1)!, 'No executable function bodies found.')]
  let exactName: string | undefined
  try {
    if (scenarios.length) throw Error('An active rule requires its stored call setup.')
    const p = parse(source)
    if (options.domains || options.unit) exactName = p.name
    const axes = plan(p, options, p.thresholds)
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
    await discoverLimits(source, item, result, points, false)
    const target = all.get(item.name)
    if (target?.standalone && !target.dynamicStep)
      attachTrials(
        snapshot,
        item,
        target.parameters,
        { parameters: names },
        requests.slice(0, 8),
        (rows) => evaluate(p, rows),
      )
    return [item]
  } catch (e) {
    // A module sampler has different input points and units. Once the
    // selected operation was bound, a failed domain cannot fall through.
    if (exactName)
      return [
        {
          ...unknown(
            path,
            exactName,
            'Could not check the requested inputs. ' +
              (e instanceof Error ? e.message.slice(0, 160) : 'Check the domain and runtime limits.'),
          ),
          unit: options.unit ?? 'plain',
        },
      ]
    /* Richer modules must earn tested status through real isolated calls. */
  }
  // Keep reviewed scenarios first. Suggestions only affect the map,
  // never a comparison that already has a reviewed call shape.
  const decisions = new Map<string, NonNullable<ReturnType<typeof approvalProbe>>>()
  for (const [name, node] of all) {
    if (!node.standalone || node.async || node.generator || node.dynamicStep || decisions.size >= 4)
      continue
    const proposal = approvalProbe(name, node.parameters, snapshot)
    if (proposal) decisions.set(name, proposal)
  }
  const recipes = plansFor(snapshot, [...all.keys()])
  const generated = [...decisions.values(), ...[...recipes.values()].map((x) => x.fixture)]
    .filter((p) => !scenarios.some((s) => s.symbol === p.symbol))
    .slice(0, Math.max(0, 8 - scenarios.length))
  const scan = await typescript.scan({
    base: snapshot,
    head: snapshot,
    watch: [...all.keys()],
    baseline: true,
    scenarios: [...scenarios, ...generated],
  })
  const items: Behavior[] = []
  const hints = sourceHints(ts.createSourceFile(path, source, ts.ScriptTarget.ES2022, true))
  let attempts = 0
  for (const f of scan.findings) {
    const found = scan.comparisons.find((c) => c.result.name === f.symbol)
    if (!found) {
      const node = all.get(f.symbol)
      items.push({
        ...unknown(path, f.symbol, f.reason),
        sourceHint: node ? hints.get(node.body[0]) : undefined,
      })
      continue
    }
    const r = found.result
    const examples = (r.mapRows ?? r.examples).map((v) => ({
      input: v.input,
      value: v.after,
      context: found.contexts?.[String(v.input.step)],
    }))
    const item: Behavior = {
      name: f.symbol,
      language: f.language,
      defaultExport: found.runner?.defaultExport,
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
      context: [f.reason, ...scan.gaps.filter((g) => g.startsWith(f.symbol + ' · '))].join(' '),
    }
    const recipe = recipes.get(item.name)
    if (
      recipe &&
      found.runner &&
      JSON.stringify(recipe.fixture) === JSON.stringify(item.fixture) &&
      item.examples.length === recipe.fixture.inputs.length
    ) {
      item.assumptions = recipe.fixture.title
      item.editable = recipe.controls
      item.percentages = recipe.percentages
      item.years = recipe.years
      item.months = recipe.months
      replayRequests(item, found.runner, requests.slice(0, 8), (rows) =>
        replayModule(found.runner!, rows),
      )
    }
    const decision = decisions.get(item.name)
    if (
      decision &&
      JSON.stringify(decision) === JSON.stringify(item.fixture) &&
      item.examples.length === decision.inputs.length &&
      item.examples.every((x) => typeof x.value === 'boolean')
    )
      item.approval = true
    if (snapshot.bindings && found.runner && !found.runner.isolated) {
      const linked = Object.entries(snapshot.bindings).filter(([, p]) =>
        found.runner!.dependencies.includes(p),
      )
      if (linked.length)
        item.context +=
          ' Linked via root tsconfig paths: ' + linked.map(([a, b]) => a + ' → ' + b).join(', ') + '.'
    }
    if (item.fixture && item.examples.length) {
      const row = representative(item)
      const step = testStep(item, row)
      item.summary = step
        ? 'A test using ' +
          item.name +
          ' produced ' +
          display(row.value, item.unit) +
          '. Setup from ' +
          step.path +
          ', line ' +
          step.line +
          '.'
        : (recordedQuote(item, row)?.text ??
          'In a test scenario, ' +
            item.name +
            ' returned ' +
            display(row.value, item.unit) +
            '. ' +
            item.fixture.title +
            '.')
    }
    item.proofGap = item.fixture
      ? 'Only the outcome of a scenario was observed.'
      : item.omitted?.length
        ? 'One or more generated results could not be represented.'
        : !item.examples.every((x) => typeof x.value === 'number')
          ? 'Numeric limits require a numeric result on every input.'
          : 'This module has no supported closed numeric selection for this operation.'
    const model = found.runner?.numericSource
    if (model && attempts++ < 3) {
      try {
        const { result, rows } = observations(model, undefined, found.runner)
        await discoverLimits(model, item, result, rows, true)
      } catch {
        item.proofGap = 'The isolated declaration and module could not be checked together.'
      }
    }
    if (model && attempts > 3) item.proofGap = 'The three-operation proof budget for this file ran out.'
    item.summary = recordSummary(item) ?? item.summary
    const target = all.get(item.name)
    if (target?.standalone && !target.dynamicStep && found.runner)
      attachTrials(snapshot, item, target.parameters, found.runner, requests.slice(0, 8), (rows) =>
        replayModule(found.runner!, rows),
      )
    items.push(item)
  }
  return items
}

// Examples reject candidate relationships cheaply. Only a fresh Rust proof
// plus solver replay may add a fact. Retain existing runtime observations
// separately when a numeric projection has a narrower input domain.
async function discoverLimits(
  source: string,
  item: Behavior,
  result: Result,
  points: Example[],
  isolated: boolean,
) {
  item.proofGap = points.some((p) => typeof p.value !== 'number')
    ? 'Numeric limits require a numeric result on every input.'
    : 'No upper or lower bound on the first three arguments qualified for proof.'
  for (const key of result.parameters.slice(0, 3)) {
    if (points.some((p) => typeof p.input[key] !== 'number' || typeof p.value !== 'number')) continue
    const direction = points.every((x) => !violates('upper', x.value, x.input[key])) ? 'upper' : 'lower'
    if (points.some((x) => violates(direction, x.value, x.input[key]))) continue
    const eligible = item.examples.filter((x) => within(result.domains, x.input))
    if (!eligible.length || eligible.some((x) => violates(direction, x.value, x.input[key]))) continue
    const comparison = { ...result, proof: undefined as Result['proof'] }
    await proveEqual(source, source, comparison, key, direction === 'lower', isolated)
    if (!comparison.proof) {
      item.proofGap = 'The translation or solver could not establish a numeric limit on this range.'
      continue
    }
    const witness =
      eligible.find(
        (x) =>
          Number(x.input[key]) > 0 &&
          x.value === x.input[key] &&
          Object.values(x.input).some((v) => Number(v) > Number(x.value)),
      ) ?? eligible.at(-1)!
    item.facts.push({
      field: key,
      proof: comparison.proof,
      example: witness,
      direction,
      domains: isolated ? result.domains : undefined,
      isolated,
    })
  }
  if (item.facts.length) delete item.proofGap
  if (item.facts.length)
    item.summary =
      title(item.name) +
      ' returns ' +
      item.facts.map((f) => relation(f.direction) + ' ' + readable(f.field)).join(' and ') +
      ' within the verified range.' +
      (isolated ? ' Isolated declaration with all arguments supplied.' : '')
}

// Rebuild only the selected declaration's module for interactive runs.
// Use the same snapshot linker and reject changes to any input binding.
export async function replayPoint(source: Snapshot, item: Behavior, input: Example['input']) {
  const proposed = item.assumptions ? plansFor(source, [item.name]).get(item.name) : undefined
  if (
    item.assumptions &&
    (!proposed || JSON.stringify(proposed.fixture) !== JSON.stringify(item.fixture))
  )
    return
  if (proposed) source = proposed.source
  const target = inventory(source.path, source.files[source.path]).get(item.name)
  if (
    !target ||
    (!target.standalone && !proposed) ||
    target.async ||
    target.generator ||
    target.defaultExport ||
    (target.dynamicStep && proposed?.fixture.recipe !== 'schedule') ||
    item.path !== source.path ||
    (item.fixture && !proposed) ||
    !item.editable ||
    item.gap
  )
    throw Error('This calculation is not available for direct calls.')
  const fresh: Behavior = { ...item, additional: undefined, editable: undefined }
  if (proposed) {
    const names = Object.keys(proposed.controls)
    const plain = await compileOperation(source, 'observe', names, proposed.fixture)
    const traced = await compileOperation(source, 'observe', names, proposed.fixture, target.body)
    fresh.editable = proposed.controls
    replayRequests(fresh, plain, [{ name: item.name, input }], (rows) => {
      const raw = replayModule(plain, rows),
        hits: boolean[] = []
      const observed = replayModule(traced, rows, hits)
      if (!hits.every(Boolean) || JSON.stringify(raw) !== JSON.stringify(observed))
        throw Error('The original operation was not observed.')
      return raw
    })
    return fresh.additional?.[0]
  }
  const parameters = target.parameters.map((p) => p.name.getText())
  const runner = await compileOperation(source, item.name, parameters)
  attachTrials(source, fresh, target.parameters, runner, [{ name: item.name, input }], (rows) =>
    replayModule(runner, rows),
  )
  if (JSON.stringify(item.editable) !== JSON.stringify(fresh.editable)) return
  return fresh.additional?.[0]
}
