import { inputLabel, readable, representative, type Behavior, type Answer } from './catalog.ts'

function focus(item: Behavior) {
  if (item.gap || (item.fixture && !item.fixture.literalTest)) return
  const point = representative(item)
  if (!point || typeof point.value !== 'object' || !('record' in point.value)) return
  const keys = Object.keys(point.input).map((k) => readable(inputLabel(item, k)))
  const first = Object.entries(point.input).find(
    ([k, v]) => typeof v === 'number' && /^[a-z ]+$/.test(readable(inputLabel(item, k))),
  )
  const fields = Object.entries(point.value.record).filter(
    ([name, v]) =>
      !keys.includes(readable(name)) && typeof v === 'number' && /^[a-z ]+$/.test(readable(name)),
  )
  // Prefer a per-period output when a record echoes both totals and inputs.
  // This affects the suggestion only. A rule still requires a unique row.
  const field = fields.find(([name]) => / per (month|day|week|unit)$/.test(readable(name))) ?? fields[0]
  if (!first || !field) return
  return {
    field: readable(field[0]),
    value: field[1],
    input: readable(inputLabel(item, first[0])),
    argument: first[1],
  }
}
export function recordQuestion(item: Behavior) {
  const f = focus(item)
  if (f) return 'What was ' + f.field + ' when ' + f.input + ' was ' + f.argument + '?'
}
export function recordSummary(item: Behavior) {
  const f = focus(item)
  if (f)
    return 'In one example with ' + f.input + ' ' + f.argument + ', ' + f.field + ' was ' + f.value + '.'
}
export function lookupRecord(items: Behavior[], query: string): Answer | undefined {
  const match = query
    .trim()
    .toLowerCase()
    .match(/^what (?:is|was) ([a-z ]+) when (.+?)\??$/)
  if (!match) return
  const [, field, condition] = match
  const unavailable: Answer = {
    tier: 'Not checked',
    text: 'No recorded result matches those exact details.',
  }
  const ambiguous: Answer = {
    tier: 'Not checked',
    text: 'More than one result fits. Choose an operation and the exact inputs.',
  }
  const conditions = new Map<string, string>()
  for (const term of condition.split(' and ')) {
    const parsed = /^([a-z ]+) (?:was|is) (-?\d+(?:\.\d+)?)$/.exec(term)
    if (!parsed || conditions.has(parsed[1]) || conditions.size >= 6) return unavailable
    conditions.set(parsed[1], parsed[2])
  }
  let item: Behavior | undefined
  const matches: NonNullable<Answer['alternatives']> = []
  for (const op of items) {
    if (op.gap || (op.fixture && !op.fixture.literalTest)) continue
    for (const row of op.examples) {
      if (typeof row.value !== 'object' || !('record' in row.value)) continue
      const inputs = Object.entries(row.input).map(([k, v]) => [readable(inputLabel(op, k)), v] as const)
      if (
        ![...conditions].every(([k, v]) => {
          const hits = inputs.filter(([key]) => key === k)
          return hits.length === 1 && typeof hits[0][1] === 'number' && String(hits[0][1]) === v
        })
      )
        continue
      const output = Object.entries(row.value.record).filter(([name]) => readable(name) === field)
      if (!output.length) continue
      if ((item && item !== op) || output.length !== 1 || matches.length === 5) return ambiguous
      item = op
      const question = inputs.every(([k, v]) => typeof v === 'number' && /^[a-z ]+$/.test(k))
        ? 'What was ' +
          field +
          ' when ' +
          inputs.map(([k, v]) => k + ' was ' + String(v)).join(' and ') +
          '?'
        : ''
      matches.push({ row, result: JSON.stringify(output[0][1]), question })
    }
  }
  if (!item) return unavailable
  if (matches.length === 1)
    return {
      tier: 'Tested',
      item,
      example: matches[0].row,
      text: 'In this example, ' + field + ' was ' + matches[0].result + '.',
    }
  // Distinct setups can share the same target. Compare only rows that
  // can each be selected again by their own unambiguous exact question.
  if (
    matches.some((m) => !m.question || m.question.length > 180) ||
    new Set(matches.map((m) => m.question)).size !== matches.length
  )
    return ambiguous
  return {
    tier: 'Tested',
    item,
    alternatives: matches,
    text: matches.length + ' recorded examples match. Compare ' + field + ' below.',
  }
}
