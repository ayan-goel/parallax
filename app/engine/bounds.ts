import type { Atom, Domain } from './types.ts'
export type Direction = 'lower' | 'upper'
export type Bound = {
  field: string
  direction?: Direction
  domains: Record<string, Domain>
  isolated?: boolean
}
export function within(domains: Bound['domains'], input: Record<string, Atom>) {
  return (
    Object.keys(input).length === Object.keys(domains).length &&
    Object.entries(domains).every(([name, d]) => {
      if (!Object.hasOwn(input, name)) return false
      const value = input[name]
      return 'values' in d
        ? d.values.some((x) => JSON.stringify(x) === JSON.stringify(value))
        : typeof value === 'number' &&
            Number.isSafeInteger(value) &&
            !Object.is(value, -0) &&
            value >= d.min &&
            value <= d.max
    })
  )
}
export function violates(direction: Direction | undefined, value: Atom, reference: Atom) {
  return (
    typeof value !== 'number' ||
    typeof reference !== 'number' ||
    (direction === 'lower' ? value < reference : value > reference)
  )
}
export const relation = (direction?: Direction) => (direction === 'lower' ? 'at least' : 'at most')
