// Operation records can outlive the code that supplied them. A proof is
// always attached to one explicit claim, never to the whole operation.
import type { Atom, Domain, Result } from './types.ts'
export type Example = { input: Record<string, Atom>; value: Atom }
export type Fact = { field: string; proof: Result['proof']; example: Example }
export type Behavior = {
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
    .replace(/[_-]+/g, ' ')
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
  const hits = items.filter((b) => mentions(q, b.name) || mentions(q, b.label))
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
    return { item, tier: 'Tested', text: item.summary, example: item.examples[0] }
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
