import { readable, type Behavior, type Example } from './catalog.ts'
import { moneyInput, numberPattern } from './highlights.ts'
import { relates } from './leads.ts'
import type { Atom } from './types.ts'
export type Controls = Record<string, 'number' | 'date' | (string | boolean)[]>
export type TrialInput = { name: string; input: Example['input'] }

// Limit custom runs to ordinary decimal inputs. Do not round an interest
// rate, silently drop a sign or coerce a blank field to zero.
export function parseNumber(s: string) {
  if (!/^-?(?:0|[1-9]\d{0,7})(?:\.\d{1,8})?$/.test(s)) return
  const n = Number(s)
  if (!Number.isFinite(n) || Math.abs(n) > 10_000_000 || Object.is(n, -0)) return
  const decimals = s.split('.')[1]?.length ?? 0
  if (n.toFixed(decimals) !== s) return
  return n
}
export function dateField(s: unknown): s is string {
  if (typeof s !== 'string' || !/^(19|20)\d{2}-\d{2}-\d{2}$/.test(s)) return false
  const date = new Date(s + 'T00:00:00.000Z')
  return Number.isFinite(date.getTime()) && date.toISOString().slice(0, 10) === s
}
export function inputFor(item: Behavior, value: unknown) {
  const controls = item.editable
  if (
    !controls ||
    (item.fixture && !item.assumptions) ||
    item.gap ||
    item.unit !== 'plain' ||
    !value ||
    typeof value !== 'object' ||
    Array.isArray(value) ||
    Object.keys(controls).length !== Object.keys(value).length
  )
    throw Error('Choose a supported calculation and supply every input.')
  const raw = value as Record<string, unknown>
  const input: Record<string, Atom> = {}
  for (const [key, kind] of Object.entries(controls)) {
    const v = raw[key]
    if (kind === 'date') {
      if (!Object.hasOwn(value, key) || !dateField(v))
        throw Error('Choose a valid date from 1900 to 2099.')
      input[key] = v
      continue
    }
    if (
      !Object.hasOwn(value, key) ||
      !(kind === 'number'
        ? typeof v === 'number' &&
          !Object.is(v, -0) &&
          Number.isFinite(v) &&
          parseNumber(Math.abs(v) < 0.000001 && v !== 0 ? v.toFixed(8) : String(v)) === v
        : kind.some((x) => x === v))
    )
      throw Error('Use a listed choice or a number within the supported range.')
    input[key] = v as Atom
  }
  if (item.fixture?.recipe === 'schedule') {
    // Bound the generated schedule before allocating a single guest row.
    const term = Number(
      input.tenure ?? input.tenureMonths ?? input.months ?? input.tenureYears ?? input.years,
    )
    const years =
      (input.tenureType ?? input.tenureUnit) === 'years' || 'years' in input || 'tenureYears' in input
    if (!Number.isSafeInteger(term) || term <= 0 || term > (years ? 50 : 600))
      throw Error('Choose a whole term up to 50 years or 600 months.')
  }
  return input
}
const requested = new RegExp(
  '^(?:how much (?:[a-z ]{1,55})|what is (?:the )?[a-z ]{1,45}) (?:on|for|at) (' +
    numberPattern +
    '(?:\\.\\d+)?)\\??$',
  'i',
)
export function suggestion(question: string, item: Behavior) {
  const amount = requested.exec(question.trim())?.[1]
  if (!amount || !item.editable) return
  const value = parseNumber(amount.replaceAll(',', ''))
  if (value === undefined) return
  const keys = Object.keys(item.editable).filter(
    (k) => item.editable![k] === 'number' && moneyInput.test(readable(k)),
  )
  if (
    keys.length !== 1 ||
    !relates(question.toLowerCase(), item.name + ' ' + item.summary + ' ' + keys[0])
  )
    return
  return { key: keys[0], value }
}
