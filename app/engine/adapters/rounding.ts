import type { Atom, Domain } from '../types.ts'

// The two neighbors differ in binary64 even when a currency display would
// round both to the same text. Retain full precision in the stored input.
export const halfSteps = [
  0.5 - Number.EPSILON / 4,
  0.5,
  0.5 + Number.EPSILON / 2,
  1.5 - Number.EPSILON,
  1.5,
  1.5 + Number.EPSILON,
]
export const usesRounding = (body: string) =>
  /\b(?:round\w*|Math\.(?:floor|ceil|trunc))\s*\(/i.test(body)

export function boundaries(axes: Record<string, Domain>, samples: Atom[][], cap: number) {
  const choices = Object.values(axes).map((d) => ('values' in d ? d.values : []))
  const seed = choices.map((options) => (options.includes(0) ? 0 : options[0]))
  const selected: Atom[][] = []
  for (const [i, options] of choices.entries()) {
    for (const v of halfSteps) {
      if (!options.includes(v)) continue
      const row = [...seed]
      row[i] = v
      selected.push(row)
    }
  }
  return [...new Map([...selected, ...samples].map((row) => [JSON.stringify(row), row])).values()].slice(
    0,
    cap,
  )
}
