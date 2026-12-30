import { display, type Row, type Domain } from './types.ts'

function human(s: string) {
  return s
    .replace(/([a-z])([A-Z])/g, '$1 $2')
    .replaceAll('_', ' ')
    .toLowerCase()
}
function clause(key: string, rows: Row[], domain: Domain, unit: string) {
  const label = human(key)
  const values = [...new Set(rows.map((r) => r.input[key]))]
  if ('values' in domain) {
    if (values.length === domain.values.length) return ''
    if (values.length > 1) return null
    const value = values[0]
    if (typeof value === 'boolean' && key === 'member') return value ? 'members' : 'non-members'
    return label + ' is ' + JSON.stringify(value)
  }
  const min = Math.min(...(values as number[])),
    max = Math.max(...(values as number[]))
  if (max - min + 1 !== values.length) return null
  if (min === domain.min && max === domain.max) return ''
  const show = (n: number) => display(n, unit)
  if (min === max) return label + ' is exactly ' + show(min)
  if (min === domain.min) return label + ' below ' + show(max + 1)
  if (max === domain.max) return label + ' above ' + show(min - 1)
  return label + ' from ' + show(min) + ' to ' + show(max)
}
export function describe(rows: Row[], domains: Record<string, Domain>, unit: string) {
  const keys = Object.keys(domains)
  // Only summarize a Cartesian product when every point is present.
  // For a union, try a disjoint split on a low-cardinality dimension.
  function rectangle(group: Row[]) {
    const product = keys.reduce((n, k) => n * new Set(group.map((r) => r.input[k])).size, 1)
    if (product !== group.length) return null
    const parts = keys.map((k) => clause(k, group, domains[k], unit))
    if (parts.includes(null)) return null
    const phrases = parts.filter((p): p is string => !!p)
    const who = phrases.find((p) => p === 'members' || p === 'non-members')
    if (who && phrases.length === 2) {
      const rest = phrases.find((p) => p !== who)!
      return who + ' with ' + rest.replace(' is exactly ', ' of exactly ')
    }
    return phrases.join(' and ') || 'all selected inputs'
  }
  const direct = rectangle(rows)
  if (direct) return direct
  for (const key of keys) {
    const values = [...new Set(rows.map((r) => r.input[key]))]
    if (values.length !== 2) continue
    const pieces = values.map((v) => rectangle(rows.filter((r) => r.input[key] === v)))
    if (pieces.every(Boolean)) return pieces.join(' or ')
  }
  return rows.length + ' distinct input combinations'
}
