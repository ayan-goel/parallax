// Operation records can outlive the code that supplied them. A proof is
// always attached to one explicit claim, never to the whole operation.
import { display, equal, type Atom, type Domain, type Result } from './types.ts'
export type Example = { input: Record<string, Atom>; value: Atom }
export type Fact = { field: string; proof: Result['proof']; example: Example }
export type Behavior = {
  language?: string
  omitted?: Example['input'][]
  fixture?: import('./rules.ts').Rule['fixture']
  path: string
  name: string
  label: string
  summary: string
  unit: string
  domains: Record<string, Domain>
  examples: Example[]
  count: number
  facts: Fact[]
  gap?: string
  context?: string
}
export type Catalog = {
  sha: string
  branch: string
  paths: string[]
  items: Behavior[]
  scanned: string[]
  gaps: string[]
  updated: string
}
export function readable(text: string) {
  return text
    .replace(/([a-z])([A-Z])/g, '$1 $2')
    .replace(/[_.-]+/g, ' ')
    .trim()
    .toLowerCase()
}
export const title = (text: string) => readable(text).replace(/^./, (x) => x.toUpperCase())
export function tier(b: Behavior) {
  return b.gap ? 'Not checked' : b.facts.some((f) => f.proof) ? 'Proven limit' : 'Tested'
}
export function scope(b: Behavior) {
  return Object.entries(b.domains)
    .map(
      ([k, d]) =>
        readable(k) +
        ' ' +
        ('values' in d
          ? d.values.map((v) => JSON.stringify(v)).join(', ')
          : d.min + '–' + d.max + ' (integers)'),
    )
    .join(' · ')
}
export type Answer = { item?: Behavior; tier: string; text: string; field?: string; example?: Example }
function mentions(q: string, term: string) {
  return (' ' + q + ' ').includes(' ' + readable(term) + ' ')
}
// Only supported question shapes can receive a factual answer. Selecting
// evidence is deliberately separate from generating fluent text.
export function ask(items: Behavior[], query: string): Answer {
  const q = readable(query.trim())
    .replace(/[?.,!]/g, '')
    .replace(/\s+/g, ' ')
  const missing: Answer = {
    tier: 'Not checked',
    text: 'I don’t have evidence for that question. Choose an operation below to see what was tested.',
  }
  // Match complete operation names first. A short helper called "is" or
  // "encode" must not veto a separately named "isPositive" or "encodePath".
  const subject = q
    .match(/^(?:how does (.+) work|what does (.+) do|show (.+))$/)
    ?.slice(1)
    .find(Boolean)
  const exact = items.filter((b) => readable(b.name) === (subject ?? q))
  const hits = exact.length ? exact : items.filter((b) => mentions(q, b.name) || mentions(q, b.label))
  if (hits.length !== 1)
    return hits.length > 1
      ? { ...missing, text: 'More than one operation matches. Open the one you mean.' }
      : missing
  const item = hits[0]
  if (item.gap) return { ...missing, item, text: item.gap }
  if (
    [
      'what does ' + readable(item.name) + ' do',
      'how does ' + readable(item.name) + ' work',
      'show ' + readable(item.name),
      readable(item.name),
    ].includes(q)
  ) {
    return {
      item,
      tier: tier(item),
      text: item.summary,
      example: item.facts[0]?.example ?? item.examples[0],
      field: item.facts[0]?.field,
    }
  }
  // A probe can project just one field or inject doubles. Do not interpret
  // that projected result as the original operation's return value.
  if (item.fixture)
    return {
      ...missing,
      item,
      text: 'This example uses a test scenario. Open its evidence to see what was measured.',
    }
  const point = lookup(item, query)
  if (point)
    return {
      item,
      example: point,
      tier: 'Tested',
      text:
        'For that input, ' +
        readable(item.name) +
        (typeof point.value === 'object' && !Array.isArray(point.value)
          ? ' raised ' + point.value.threw
          : ' returned ' + display(point.value, item.unit)) +
        '.',
    }
  const prefix = ['can a ', 'can an ', 'can ', 'could a ', 'could ', 'does a ', 'does ']
  const valid = Object.keys(item.domains).find((f) =>
    prefix.some((start) =>
      [' exceed ', ' be greater than ', ' ever exceed ', ' be larger than '].some((op) =>
        ['the ', ''].some((the) => q === start + readable(item.name) + op + the + readable(f)),
      ),
    ),
  )
  if (!valid) return { ...missing, item }
  const fact = item.facts.find((x) => x.field === valid)
  if (fact?.proof)
    return {
      item,
      field: valid,
      tier: 'Proven limit',
      text:
        'No. The ' +
        readable(item.name) +
        ' never exceeds the ' +
        readable(valid) +
        ' within this range.',
      example: fact.example,
    }
  const yes = item.examples.find(
    (x) => typeof x.value === 'number' && typeof x.input[valid] === 'number' && x.value > x.input[valid],
  )
  if (yes)
    return {
      item,
      field: valid,
      tier: 'Tested',
      text: 'Yes. This actual input returned more than ' + readable(valid) + '.',
      example: yes,
    }
  if (!item.examples.every((x) => typeof x.value === 'number' && typeof x.input[valid] === 'number'))
    return { ...missing, item }
  return {
    item,
    field: valid,
    tier: 'Tested',
    text:
      'No example exceeded ' +
      readable(valid) +
      ' in ' +
      item.examples.length +
      ' displayed tests. That does not rule it out elsewhere.',
    example: item.examples[0],
  }
}

// Preserve punctuation in values. Stripping a decimal point or sign would
// turn an unsupported question into a confident answer about another input.
function lookup(item: Behavior, query: string): Example | undefined {
  const q = query
    .trim()
    .replace(/([a-z])([A-Z])/g, '$1 $2')
    .toLowerCase()
    .replace(/\s+/g, ' ')
    .replace(/[?]$/, '')
  const request = q.match(/^what (?:is|does) ([a-z ]+?) (?:cost |return )?for (.+)$/)
  if (!request || request[1] !== readable(item.name)) return
  const keys = Object.keys(item.domains)
  const values = new Map<string, Atom>()
  function amount(key: string, raw: string) {
    if (!/^(?:\$)?-?(?:0|[1-9]\d*)$/.test(raw) || (raw.startsWith('$') && item.unit !== 'usd')) return
    const n = Number(raw.replace('$', ''))
    if (Number.isSafeInteger(n) && !Object.is(n, -0)) values.set(key, n)
  }
  const member = request[2].match(/^(a member|a non[- ]member|members|non[- ]members) at (.+)$/)
  if (member && keys.length === 2 && keys.includes('member')) {
    values.set('member', !member[1].includes('non'))
    amount(
      keys.find((k) => k !== 'member')!,
      member[2],
    )
  } else if (keys.length === 1 && /^[0-9$-]/.test(request[2])) {
    amount(keys[0], request[2])
  } else {
    const parts = request[2].split(' and ')
    if (parts.length !== keys.length) return
    for (const part of parts) {
      const match = part.match(/^([a-z ]+?) (?:is )?([^ ]+)$/)
      if (!match) return
      const names = keys.filter((k) => readable(k) === match[1])
      if (names.length !== 1 || values.has(names[0])) return
      if (['true', 'false'].includes(match[2])) values.set(names[0], match[2] === 'true')
      else amount(names[0], match[2])
    }
  }
  if (!keys.length || values.size !== keys.length) return
  return item.examples.find(
    (x) =>
      Object.keys(x.input).length === keys.length &&
      keys.every((k) => equal(x.input[k], values.get(k)!)),
  )
}
