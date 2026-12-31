import { parse, evaluate } from './runtime.ts'
import { plan, summarize } from './analyze.ts'
import { proveEqual } from './adapters/proof.ts'
import { enforce } from './enforce.ts'
import type { Rule, Violation } from './rules.ts'
import type { Executable } from './adapters/contract.ts'
export async function validate(source: string, rules: Rule[], runner?: Executable) {
  const exact = rules.filter((r) => !r.limit)
  const results: Violation[] = exact.length ? enforce(source, exact, runner) : []
  // Never downgrade a quantified rule to the saved concrete witness.
  for (const rule of rules.filter((r) => r.active && r.limit)) {
    const key = rule.limit!.field
    try {
      const program = parse(source)
      if (program.name !== rule.operation || !program.params.some((p) => p.name === key)) throw Error()
      const { points, domains, total } = plan(
        program,
        { domains: rule.limit!.domains },
        program.thresholds,
      )
      if (JSON.stringify(domains) !== JSON.stringify(rule.limit!.domains)) throw Error()
      const names = program.params.map((p) => p.name),
        idx = names.indexOf(key)
      const values = evaluate(program, points)
      const bad = values.findIndex(
        (v, i) => typeof v !== 'number' || typeof points[i][idx] !== 'number' || v > points[i][idx],
      )
      if (bad >= 0) {
        results.push({
          id: rule.id,
          failed: 1,
          checked: values.length,
          first: {
            input: Object.fromEntries(names.map((k, i) => [k, points[bad][i]])),
            expected: points[bad][idx],
            actual: values[bad],
          },
        })
        continue
      }
      const r = summarize(program.name, domains, points, values, values, total, 'plain')
      await proveEqual(source, source, r, key)
      results.push({
        id: rule.id,
        failed: 0,
        checked: values.length,
        gap: r.proof
          ? undefined
          : 'The upper bound could not be proven. Examples alone are insufficient.',
      })
    } catch {
      results.push({
        id: rule.id,
        checked: 0,
        failed: 0,
        gap: 'The operation no longer matches the approved limit.',
      })
    }
  }
  return results
}
