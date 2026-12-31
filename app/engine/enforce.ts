import type { Executable } from './adapters/contract.ts'
import { replayModule } from './adapters/module.ts'
import { equal } from './types.ts'
import { parse, evaluate } from './runtime.ts'
import type { Rule, Violation } from './rules.ts'
export function enforce(source: string, rules: Rule[], runner?: Executable): Violation[] {
  if (runner)
    return rules
      .filter((r) => r.active)
      .map((r) => {
        if (
          !r.points.length ||
          (r.fixture?.steps &&
            r.points.some(
              (p) => typeof p.input.step !== 'number' || !runner.reachedSteps?.includes(p.input.step),
            )) ||
          r.operation !== runner.symbol ||
          !!r.defaultExport !== !!runner.defaultExport ||
          JSON.stringify(r.fixture) !== JSON.stringify(runner.fixture) ||
          r.points.some(
            (a) =>
              runner.parameters.length !== Object.keys(a.input).length ||
              runner.parameters.some((k) => !Object.hasOwn(a.input, k)),
          )
        )
          return { id: r.id, failed: 0, checked: 0, gap: 'Parameter mapping changed' }
        // A failed saved input earns no credit. Keep checking independent
        // rules so an unsupported return value cannot hide another failure.
        let values
        try {
          values = replayModule(
            runner,
            r.points.map((a) => runner.parameters.map((k) => a.input[k])),
          )
        } catch {
          return {
            id: r.id,
            failed: 0,
            checked: 0,
            gap: 'Could not replay every saved input in this module.',
          }
        }
        if (
          (r.fixture?.steps || r.fixture?.recipe) &&
          values.some((v) => typeof v === 'object' && 'threw' in v)
        )
          return {
            id: r.id,
            checked: 0,
            failed: 0,
            gap: 'A recorded test did not produce its assertion value.',
          }
        const bad = values.findIndex((x, i) => !equal(x, r.points[i].expected))
        return {
          id: r.id,
          checked: values.length,
          failed: values.filter((x, i) => !equal(x, r.points[i].expected)).length,
          first: bad < 0 ? undefined : { ...r.points[bad], actual: values[bad] },
        }
      })
  const p = parse(source)
  return rules
    .filter((r) => r.active)
    .map((r) => {
      const failure = { id: r.id, failed: 0, checked: 0 }
      if (
        r.fixture ||
        r.defaultExport ||
        r.operation !== p.name ||
        !r.points.length ||
        r.points.some(
          (a) =>
            Object.keys(a.input).length !== p.params.length ||
            p.params.some(
              (f) =>
                !Object.hasOwn(a.input, f.name) ||
                (f.kind === 'array'
                  ? !Array.isArray(a.input[f.name])
                  : typeof a.input[f.name] !== f.kind) ||
                (f.allowed && !f.allowed.includes(a.input[f.name])),
            ),
        )
      )
        return { ...failure, gap: 'The function signature no longer matches this rule.' }
      const values = evaluate(
        p,
        r.points.map((a) => p.params.map((f) => a.input[f.name])),
      )
      const bad = values.findIndex((v, i) => !equal(v, r.points[i].expected))
      return {
        id: r.id,
        checked: values.length,
        failed: values.filter((v, i) => !equal(v, r.points[i].expected)).length,
        first: bad < 0 ? undefined : { ...r.points[bad], actual: values[bad] },
      }
    })
}
