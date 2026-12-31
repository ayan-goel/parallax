import { lookupRecord } from './record-answer.ts'
import { relation, type Direction } from './bounds.ts'
// Operation records can outlive the code that supplied them. A proof is
// always attached to one explicit claim, never to the whole operation.
import { display, equal, type Atom, type Domain, type Result } from './types.ts'
export type Example = { context?: Record<string, Atom>; input: Record<string, Atom>; value: Atom }
export type Fact = {
  direction?: Direction
  domains?: Record<string, Domain>
  isolated?: boolean
  field: string
  proof: Result['proof']
  example: Example
}
export type SourceHint = {
  line: number
  parameters: string[]
  imports: string[]
  storage: boolean
  state: boolean
  network: boolean
}
export type Behavior = {
  assumptions?: string
  years?: string[]
  months?: string[]
  approval?: boolean
  percentages?: string[]
  editable?: import('./trials.ts').Controls
  additional?: Example[]
  sourceHint?: SourceHint
  language?: string
  defaultExport?: boolean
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
  proofGap?: string
  sharedCases?: string[]
}
export function testStep(item: Behavior, example: Example) {
  return item.fixture?.steps?.find((s) => s.step === example.input.step)
}
export function inputLabel(item: Behavior, key: string) {
  if (item.fixture?.steps && key === 'step') return 'Test case'
  if (!item.fixture?.literalTest) return key
  return key
    .replace(
      /^(arg|initial)(\d+)(_|$)/,
      (_, source: string, i: string, tail: string) =>
        (source === 'initial' ? 'Initial ' : '') + (tail ? '' : 'Input ' + i),
    )
    .replaceAll('_', ' ')
}
export function recordedQuote(item: Behavior, example: Example) {
  const input = example.input
  const { arg1, arg2_from: from, arg2_to: to } = input
  if (
    !item.fixture?.literalTest ||
    typeof arg1 !== 'number' ||
    typeof from !== 'string' ||
    typeof to !== 'string' ||
    typeof example.value !== 'number' ||
    !/^\w{1,18}$/.test(from) ||
    !/^\w{1,18}$/.test(to)
  )
    return
  return {
    amount: arg1,
    from,
    to,
    text:
      'For ' +
      arg1 +
      ' from ' +
      from +
      ' to ' +
      to +
      ', ' +
      item.name +
      ' returned ' +
      example.value +
      ' with the listed test inputs.',
  }
}
export function representative(item: Behavior) {
  return (
    item.facts[0]?.example ??
    item.examples.find((x) => recordedQuote(item, x)) ??
    item.examples.find((x) => !(typeof x.value === 'object' && 'threw' in x.value)) ??
    item.examples[0]
  )
}
export function quoteQuestion(item: Behavior) {
  const example = representative(item)
  if (!example) return
  const quote = recordedQuote(item, example)
  if (!quote) return
  return (
    'What does ' +
    item.name +
    ' return for ' +
    quote.amount +
    ' from ' +
    quote.from +
    ' to ' +
    quote.to +
    '?'
  )
}
export type TestLink = { path: string; by: 'import' | 'name' | 're-export'; tests: string[] }
export type Catalog = {
  assisted?: Behavior[]
  otherPaths?: string[]
  suggested?: TestLink[]
  extra?: string[]
  treeOnly?: boolean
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
export function scope(b: Behavior, field?: string) {
  return Object.entries(b.facts.find((f) => f.field === field)?.domains ?? b.domains)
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
// These labels are presentation hints from the path, never a reason to
// remove a file, suppress a failure, or promote its evidence.
export function originLabel(path: string) {
  if (/(?:^|[./])(?:tests?|__tests__|specs?|e2e|fixtures?|mocks?)(?:[./]|$)/i.test(path)) return 'Test'
  if (/(?:^|[./])(?:examples?|demos?|docs|stories|playground)(?:[./]|$)/i.test(path)) return 'Example'
  if (/(?:^|[./])(?:agent-eval|build|scripts|config)(?:[./]|$)/i.test(path)) return 'Tooling'
}
export function rankEntries(items: Behavior[]) {
  const score = (item: Behavior) =>
    (item.gap ? 4 : 0) + (originLabel(item.path) ? 2 : 0) + (item.facts.length ? 0 : 1)
  return [...items].sort((a, b) => score(a) - score(b))
}
export type Answer = {
  alternatives?: { row: Example; result: string; question: string }[]
  choices?: Behavior[]
  direction?: Direction
  item?: Behavior
  tier: string
  text: string
  field?: string
  example?: Example
}
function mentions(q: string, term: string) {
  return (' ' + q + ' ').includes(' ' + readable(term) + ' ')
}
// Only supported question shapes can receive a factual answer. Selecting
// evidence is deliberately separate from generating fluent text.
export function ask(items: Behavior[], query: string): Answer {
  const record = lookupRecord(items, query)
  if (record) return record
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
    .match(/^(?:how does (.+) work|what does (.+) do|show (.+)|what does (.+?) return for .+)$/)
    ?.slice(1)
    .find(Boolean)
  const exact = items.filter((b) => readable(b.name) === (subject ?? q))
  const hits = exact.length ? exact : items.filter((b) => mentions(q, b.name) || mentions(q, b.label))
  if (hits.length !== 1)
    return hits.length > 1
      ? {
          ...missing,
          choices: rankEntries(hits),
          text: 'More than one operation matches. Open the one you mean.',
        }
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
      example: representative(item),
      field: item.facts[0]?.field,
      direction: item.facts[0]?.direction,
    }
  }
  // Unknown rates or unmentioned arguments can change the answer. Only
  // show a unique observed row and display every other input alongside it.
  if (item.fixture?.literalTest) {
    const matches = item.examples.filter((example) => {
      const quote = recordedQuote(item, example)
      if (!quote) return false
      const normalized = query.trim().replace(/[?]$/, '').toLowerCase()
      return (
        normalized ===
        (
          'What does ' +
          item.name +
          ' return for ' +
          quote.amount +
          ' from ' +
          quote.from +
          ' to ' +
          quote.to
        ).toLowerCase()
      )
    })
    if (matches.length === 1)
      return { item, tier: 'Tested', text: recordedQuote(item, matches[0])!.text, example: matches[0] }
    if (matches.length > 1)
      return {
        ...missing,
        item,
        text: 'More than one test setup matches. Choose the exact inputs below.',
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
        (typeof point.value === 'object' && 'threw' in point.value
          ? ' raised ' + point.value.threw
          : ' returned ' + display(point.value, item.unit)) +
        '.',
    }
  const prefix = ['can a ', 'can an ', 'can ', 'could a ', 'could ', 'does a ', 'does ']
  const lower = q.includes(' fall below ') || q.includes(' be less than ')
  const direction = lower ? 'lower' : 'upper'
  const valid = Object.keys(item.domains).find((f) =>
    prefix.some((start) =>
      (lower
        ? [' fall below ', ' be less than ']
        : [' exceed ', ' be greater than ', ' ever exceed ', ' be larger than ']
      ).some((op) =>
        ['the ', ''].some((the) => q === start + readable(item.name) + op + the + readable(f)),
      ),
    ),
  )
  if (!valid) return { ...missing, item }
  const fact = item.facts.find((x) => x.field === valid && (x.direction ?? 'upper') === direction)
  if (fact?.proof)
    return {
      item,
      field: valid,
      direction,
      tier: 'Proven limit',
      text:
        'No. In this range, ' +
        readable(item.name) +
        ' always returns ' +
        relation(direction) +
        ' ' +
        readable(valid) +
        '. ' +
        (fact.isolated
          ? 'All arguments must be supplied. The proof covers the isolated declaration.'
          : ''),
      example: fact.example,
    }
  const yes = item.examples.find(
    (x) =>
      typeof x.value === 'number' &&
      typeof x.input[valid] === 'number' &&
      (lower ? x.value < Number(x.input[valid]) : x.value > Number(x.input[valid])),
  )
  if (yes)
    return {
      item,
      field: valid,
      direction,
      tier: 'Tested',
      text: 'Yes. This input returned ' + (lower ? 'less' : 'more') + ' than ' + readable(valid) + '.',
      example: yes,
    }
  if (!item.examples.every((x) => typeof x.value === 'number' && typeof x.input[valid] === 'number'))
    return { ...missing, item }
  return {
    item,
    field: valid,
    direction,
    tier: 'Tested',
    text:
      (lower ? 'No example fell below ' : 'No example exceeded ') +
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
