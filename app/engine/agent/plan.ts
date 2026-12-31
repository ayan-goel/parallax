import type { Packet } from './packet.ts'

export type Data = string | number | boolean | null | Data[] | { [key: string]: Data }
export type Plan = {
  path: string
  symbol: string
  line: number
  question: string
  mode: 'slice' | 'module'
  args: Data[]
  state: Record<string, Data>
  receiver: Record<string, Data>
  helpers: string[]
  capture: string
  field: (string | number)[]
  meaning: string
  assumptions: string[]
}
export type Outcome = { value: import('../types.ts').Atom; checks: string[] }
export class Abstained extends Error {}
export const safeName = (s: unknown): s is string =>
  typeof s === 'string' &&
  /^[a-zA-Z][a-zA-Z0-9_]{0,63}$/.test(s) &&
  !/^(?:__proto__|constructor|prototype|eval|Function|process|globalThis|global|window|require|fetch|module|exports|document|Object|Math|String|Number|Date|Array|JSON|arguments|undefined|NaN|Infinity|Promise|Error|crypto|console|location|localStorage|sessionStorage|this|super)$/.test(
    s,
  )
function fail(): never {
  throw Error('The proposed harness could not be bound safely. Nothing ran.')
}
function sentence(v: unknown): v is string {
  return (
    typeof v === 'string' &&
    v.length > 0 &&
    v.length <= 240 &&
    !/[\x00-\x1f<>\u202a-\u202e\u2066-\u2069]/.test(v)
  )
}
export function record(v: unknown): v is Record<string, Data> {
  return !!v && typeof v === 'object' && !Array.isArray(v)
}
function inspect(x: unknown, depth = 0): void {
  if (depth > 6) fail()
  if (
    x === null ||
    typeof x === 'boolean' ||
    (typeof x === 'number' && Number.isFinite(x) && Math.abs(x) <= 1e10 && !Object.is(x, -0))
  )
    return
  if (typeof x === 'string' && x.length <= 96 && !/[\x00-\x1f<>]/.test(x)) return
  if (Array.isArray(x) && x.length <= 24) {
    for (const child of x) inspect(child, depth + 1)
    return
  }
  if (!record(x) || Object.keys(x).length > 24) fail()
  if ('$form' in x) {
    if (depth !== 1 || Object.keys(x).length !== 1 || !record(x.$form)) fail()
    inspect(x.$form, depth + 1)
    return
  }
  for (const [k, v] of Object.entries(x)) {
    if (!safeName(k)) fail()
    inspect(v, depth + 1)
  }
}
// The only accepted agent output is data. Unknown fields, executable
// expressions, alternate target paths and suggested answers are all rejected.
export function parsePlan(raw: string, packet: Packet, question: string): Plan {
  if (raw.length > 9000) fail()
  let p
  try {
    p = JSON.parse(raw)
  } catch {
    fail()
  }
  if (p?.status === 'skip') throw new Abstained('No supported operation answered the question.')
  if (p?.status !== 'plan' || !Number.isInteger(p.target) || !packet.targets[p.target]) fail()
  const { path, symbol, line } = packet.targets[p.target]
  const { target, status, ...data } = p
  return validatePlan(
    { path, symbol, line, question, ...data },
    { path, symbol, line, question },
    Object.keys(data),
  )
}
export function validatePlan(
  p: Plan,
  binding?: Pick<Plan, 'path' | 'symbol' | 'line' | 'question'>,
  fields?: string[],
): Plan {
  const allowed = [
    'mode',
    'args',
    'state',
    'receiver',
    'helpers',
    'capture',
    'field',
    'meaning',
    'assumptions',
  ]
  if (
    !p ||
    JSON.stringify(p).length > 10000 ||
    !Array.isArray(p.args) ||
    p.args.length > 8 ||
    !record(p.state) ||
    !record(p.receiver) ||
    !Array.isArray(p.helpers) ||
    p.helpers.length > 12 ||
    !p.helpers.every(safeName) ||
    !Array.isArray(p.field) ||
    p.field.length > 5 ||
    !p.field.every((k) => safeName(k) || (Number.isInteger(k) && Number(k) >= 0 && Number(k) < 128)) ||
    !sentence(p.meaning) ||
    p.meaning.length > 70 ||
    !Array.isArray(p.assumptions) ||
    p.assumptions.length > 8 ||
    !p.assumptions.every(sentence) ||
    !['module', 'slice'].includes(p.mode) ||
    (p.capture !== '' && !safeName(p.capture)) ||
    typeof p.path !== 'string' ||
    typeof p.symbol !== 'string' ||
    !p.symbol.split('.').every(safeName) ||
    p.symbol.split('.').length > 2 ||
    typeof p.question !== 'string' ||
    p.question.length > 180 ||
    !Number.isInteger(p.line)
  )
    fail()
  if (binding && Object.entries(binding).some(([key, value]) => p[key as keyof Plan] !== value)) fail()
  if (
    (fields ?? Object.keys(p).filter((k) => !['path', 'symbol', 'line', 'question'].includes(k))).some(
      (k) => !allowed.includes(k),
    )
  )
    fail()
  inspect(p.args)
  inspect(p.state)
  inspect(p.receiver)
  const names = Object.keys(p.state)
  if (
    p.mode === 'module' &&
    (p.symbol.includes('.') ||
      names.length ||
      Object.keys(p.receiver).length ||
      p.helpers.length ||
      p.capture)
  )
    fail()
  if (p.mode === 'slice' && !p.assumptions.length) fail()
  if (
    names.includes(p.symbol.split('.').at(-1)!) ||
    names.includes(p.capture) ||
    p.helpers.some((h) => names.includes(h))
  )
    fail()
  // Do not silently drop the requested amount or replace it with a nearby
  // example. Accept only the listed annual-percent and time conversions.
  const data = JSON.stringify([p.args, p.state, p.receiver])
  const amounts = new Set<number>()
  JSON.parse(data, (_k, v) => {
    if (typeof v === 'number' || (typeof v === 'string' && /^-?\d+(?:\.\d+)?$/.test(v)))
      amounts.add(Number(v))
    return v
  })
  for (const m of p.question.matchAll(/-?\d[\d,]*(?:\.\d+)?/g)) {
    const n = Number(m[0].replaceAll(',', '')),
      tail = p.question.slice(m.index! + m[0].length)
    if (
      !amounts.has(n) &&
      !(/^\s*years?\b/i.test(tail) && amounts.has(n * 12)) &&
      !(/^\s*%/.test(tail) && (amounts.has(n / 100) || amounts.has(n / 1200)))
    )
      fail()
  }
  return p
}
