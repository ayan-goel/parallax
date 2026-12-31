export type Atom =
  | number
  | string
  | boolean
  | number[]
  | string[]
  | { threw: string }
  | { record: Record<string, number | string | boolean | null> }
export type Domain = { min: number; max: number } | { values: Atom[] }
export type Options = { domains?: Record<string, Domain>; unit?: string }
export type Row = { input: Record<string, Atom>; before: Atom; after: Atom }
export type Change = { title: string; when: string; count: number; examples: Row[]; rows: Row[] }
export type Omission = { input: Row['input']; before: boolean; after: boolean }
export type Result = {
  omitted?: Omission[]
  mapRows?: Row[]
  proof?: { solver: string; scope: string; model: string; queries: number }
  sampled?: boolean
  name: string
  parameters: string[]
  domains: Record<string, Domain>
  unit: string
  checked: number
  total: number
  exhaustive: boolean
  changed: number
  changes: Change[]
  gaps: string[]
  examples: Row[]
}
export type Pair = { before: string; after: string; options?: Options }
export function display(value: Atom, unit: string) {
  if (Array.isArray(value)) return JSON.stringify(value)
  if (typeof value === 'object')
    return 'record' in value ? JSON.stringify(value.record) : 'Error: ' + value.threw
  if (typeof value !== 'number') return typeof value === 'string' ? JSON.stringify(value) : String(value)
  if (Math.abs(value) > 1e12 || !Number.isInteger(value * 100))
    return String(value) + (unit === 'usd' ? ' USD' : unit === 'cents' ? '¢' : '')
  return unit === 'usd'
    ? new Intl.NumberFormat('en-US', {
        style: 'currency',
        currency: 'USD',
        maximumFractionDigits: 12,
      }).format(value)
    : unit === 'cents'
      ? value + '¢'
      : String(value)
}

export const equal = (a: Atom | undefined, b: Atom) => JSON.stringify(a) === JSON.stringify(b)
