import { observations } from './adapters/numeric.ts'
import { violates } from './bounds.ts'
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
      const limit = rule.limit!
      if (limit.direction !== undefined && !['lower', 'upper'].includes(limit.direction)) throw Error()
      const selected = limit.isolated ? runner?.numericSource : source
      if (!selected || (!limit.isolated && runner?.isolated)) throw Error()
      const { rows, names, result: r } = observations(selected, limit.domains, runner)
      if (
        r.name !== rule.operation ||
        !names.includes(key) ||
        JSON.stringify(r.domains) !== JSON.stringify(limit.domains)
      )
        throw Error()
      const bad = rows.findIndex((x) => violates(limit.direction, x.value, x.input[key]))
      if (bad >= 0) {
        results.push({
          id: rule.id,
          failed: 1,
          checked: rows.length,
          first: {
            input: rows[bad].input,
            expected: rows[bad].input[key],
            actual: rows[bad].value,
          },
        })
        continue
      }
      await proveEqual(selected, selected, r, key, limit.direction === 'lower', limit.isolated)
      results.push({
        id: rule.id,
        failed: 0,
        checked: rows.length,
        gap: r.proof ? undefined : 'The bound could not be proven. Examples alone are insufficient.',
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
