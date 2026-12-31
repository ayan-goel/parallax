// Highlights are views of existing rows. A missing input, a second changed
// axis or an ambiguous record cannot be filled in by the presentation layer.
import { readable, title, type Behavior, type Example } from './catalog.ts'
import { business, plain, support } from './leads.ts'
import { display, type Atom } from './types.ts'
import type { Card, GuidedAnswer } from './briefs.ts'

export const moneyInput =
  /^(?:amount|subtotal|total|price|cart value|gross|gross income|(?:taxable |basic )?(?:annual |monthly )?(?:income|salary)|principal|balance|cost|value|revenue|order amount|purchase amount)(?: [a-z]{3})?$/
export const numberPattern = '(?:0|[1-9]\\d{0,2}(?:,\\d{3})+|[1-9]\\d*)'
const amountPrompt = new RegExp(
  '^(?:how much|what is|how much is) (?:the )?([a-z ]+?) (?:on|for|at) (' +
    numberPattern +
    '(?:\\.\\d+)?)$',
)
export function caption(n: string) {
  const term = plain(n)
  if (term.startsWith('us ')) return 'US ' + term.slice(3).replace(/\bfica\b/, 'FICA')
  return term === 'vat'
    ? 'VAT'
    : term === 'emi'
      ? 'Loan payments (EMI)'
      : term === 'fd'
        ? 'FD'
        : title(term)
}
export const numberText = (n: number) =>
  Number.isSafeInteger(n) ? n.toLocaleString('en-US') : String(n)
function compact(n: number) {
  const rounded = n.toFixed(2)
  return Math.abs(n) < 0.01 || Number(rounded) === n
    ? numberText(n)
    : 'about ' +
        Number(rounded).toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 })
}
function pairAxes(row: Example) {
  const fields = Object.keys(row.input)
  const amount = fields.find((k) => moneyInput.test(readable(k)) && typeof row.input[k] === 'number')
  const category = fields.find((k) => k !== amount)
  if (!amount || !category || fields.length !== 2) return
  return { amount, category }
}
function categoryText(value: Atom) {
  if (typeof value === 'boolean') return value ? 'yes' : 'no'
  if (typeof value === 'string' && /^[a-zA-Z][a-zA-Z0-9 -]{0,25}$/.test(value)) return value
}
export function pairedCard(item: Behavior): Card | undefined {
  const term = plain(item.name)
  if (
    item.unit !== 'plain' ||
    item.fixture ||
    item.facts.length ||
    !business.test(term) ||
    support.test(term) ||
    item.examples.length > 1000
  )
    return
  const axes = pairAxes(item.examples[0])
  if (!axes) return
  const { amount, category } = axes
  const groups = new Map<number, Example[]>()
  for (const row of item.examples) {
    const x = row.input[amount]
    if (
      typeof x !== 'number' ||
      x <= 0 ||
      !Number.isSafeInteger(x) ||
      typeof row.value !== 'number' ||
      !categoryText(row.input[category]) ||
      Object.keys(row.input).length !== 2
    )
      continue
    const entries = groups.get(x) ?? []
    entries.push(row)
    groups.set(x, entries)
  }
  const rows = [100, 1000, 10000, ...groups.keys()]
    .map((k) => groups.get(k))
    .find((r) => r && r.length >= 2 && r.length <= 5 && new Set(r.map((e) => e.value)).size > 1)
  if (!rows) return
  const heading = caption(item.name),
    n = numberText(Number(rows[0].input[amount]))
  const a = rows[0],
    b = rows.find((r) => r.value !== a.value)!

  return {
    item,
    kind: 'comparison',
    weight: 100,
    heading,
    rows,
    summary:
      'For ' +
      readable(amount) +
      ' ' +
      n +
      ', ' +
      readable(category) +
      ' “' +
      categoryText(a.input[category]) +
      '” gave ' +
      display(a.value, item.unit) +
      ' and “' +
      categoryText(b.input[category]) +
      '” gave ' +
      display(b.value, item.unit) +
      '.',
    question: 'How much ' + heading + ' on ' + n + '?',
  }
}
export function pairAnswer(cards: Card[], q: string): GuidedAnswer | undefined {
  const match = amountPrompt.exec(q)
  if (!match) return
  const found = cards.filter((c) => plain(c.item.name) === match[1])
  if (found.length !== 1 || found[0].kind !== 'comparison') return
  const card = found[0],
    item = card.item,
    axes = pairAxes(card.rows[0])!
  const rows = item.examples.filter(
    (x) =>
      typeof x.input[axes.amount] === 'number' &&
      String(x.input[axes.amount]) === match[2].replaceAll(',', ''),
  )
  if (
    !rows.length ||
    rows.length > 5 ||
    !rows.every(
      (r) =>
        typeof r.value === 'number' &&
        Object.keys(r.input).length === 2 &&
        categoryText(r.input[axes.category]),
    )
  )
    return
  const desc = rows
    .map((r) => categoryText(r.input[axes.category]) + ' gave ' + display(r.value, item.unit))
    .join(', ')
  return {
    tier: 'Tested',
    text:
      card.heading +
      ' on ' +
      numberText(Number(rows[0].input[axes.amount])) +
      ' by ' +
      readable(axes.category) +
      ' — ' +
      desc +
      '.',
    note: 'Only the listed inputs ran for this comparison. Other conditions are unchecked.',
    item,
    rows,
    example: rows.length === 1 ? rows[0] : undefined,
  }
}
export function recordHighlight(item: Behavior, row: Example) {
  if (item.fixture || item.unit !== 'plain' || typeof row.value !== 'object' || !('record' in row.value))
    return
  const fields = Object.entries(row.value.record)
  const args = Object.entries(row.input)
  const output = [
    'totalInterest',
    'totalTax',
    'netPay',
    'totalCommission',
    'netAmount',
    'totalCost',
    'monthlyPayment',
    'payment',
    'emi',
    'maturityAmount',
    'fee',
    'tax',
    'total',
    'interest',
  ].find(
    (k) =>
      fields.some(([name, v]) => name === k && typeof v === 'number') && !Object.hasOwn(row.input, k),
  )
  if (
    !output ||
    !args.length ||
    args.length > 5 ||
    args.some(
      ([key, value]) => !/^[a-z ]+$/.test(readable(key)) || typeof value === 'object' || value === '',
    )
  )
    return
  const described = args
    .map(([k, v]) => readable(k) + ' ' + (typeof v === 'number' ? numberText(v) : display(v, item.unit)))
    .join(' · ')
  const summary =
    'For ' +
    described +
    ', ' +
    readable(output) +
    ' was ' +
    compact(Number(row.value.record[output])) +
    '.'
  const question = args.every(([, v]) => typeof v === 'number')
    ? 'What was ' +
      readable(output) +
      ' when ' +
      args.map(([k, v]) => readable(k) + ' was ' + v).join(' and ') +
      '?'
    : undefined
  return { summary, question, output }
}

// A partial question can recall a single saved scenario, never declare a
// unique rate or term for everyone with the same principal. Keep the full
// record with the answer, including the values the question left open.
export function savedRecord(cards: Card[], query: string): GuidedAnswer | undefined {
  const request = new RegExp(
    '^how much (?:total )?(interest|tax)(?: (?:do|will|would) i pay)? (?:on|for) (' +
      numberPattern +
      '(?:\\.\\d+)?)$',
  ).exec(query)
  if (!request) return
  const field = request[1] === 'interest' ? 'totalInterest' : 'totalTax'
  const target = request[2].replaceAll(',', '')
  const matches: { item: Behavior; row: Example }[] = []
  for (const { item } of cards) {
    if (!item.editable || item.fixture || item.unit !== 'plain') continue
    for (const row of item.additional ?? []) {
      const amount = Object.keys(row.input).filter((k) => moneyInput.test(readable(k)))
      if (
        amount.length !== 1 ||
        String(row.input[amount[0]]) !== target ||
        typeof row.value !== 'object' ||
        !('record' in row.value) ||
        typeof row.value.record[field] !== 'number'
      )
        continue
      matches.push({ item, row })
    }
  }
  if (matches.length !== 1) return
  const { item, row } = matches[0]
  const result = recordHighlight(item, row)
  if (result?.output !== field) return
  return {
    item,
    example: row,
    tier: 'Tested',
    text: result.summary,
    note: 'One rechecked example from the rulebook. The other inputs matter too. See the exact values below.',
  }
}
function endpoints(item: Behavior) {
  if (
    item.unit !== 'plain' ||
    item.fixture ||
    item.facts.length ||
    !/\b(?:growth|return|change|gain|difference)$/.test(plain(item.name))
  )
    return
  const keys = Object.keys(item.examples[0].input)
  if (keys.length !== 2) return
  const start = keys.find((k) => /^start([A-Z_]|$)/.test(k))
  if (!start) return
  const end = 'end' + start.slice(5)
  if (!keys.includes(end)) return
  return { start, end }
}
export function changeCard(item: Behavior): Card | undefined {
  const fields = endpoints(item)
  if (!fields) return
  const { start, end } = fields
  const eligible = item.examples.filter(
    (x) =>
      typeof x.value === 'number' &&
      Number.isSafeInteger(x.input[start]) &&
      Number.isSafeInteger(x.input[end]) &&
      Number(x.input[start]) > 0 &&
      Number(x.input[end]) > 0 &&
      x.input[start] !== x.input[end],
  )
  const row =
    eligible.find((x) => Number(x.input[start]) === 100 && Number(x.input[end]) === 101) ??
    eligible.find((x) => Number.isInteger(x.value)) ??
    eligible[0]
  if (!row) return
  const term = plain(item.name)
  return {
    item,
    heading: caption(item.name),
    kind: 'ordinary',
    weight: 85,
    rows: [row],
    summary:
      'From ' +
      row.input[start] +
      ' to ' +
      row.input[end] +
      ', the ' +
      term +
      ' was ' +
      compact(Number(row.value)) +
      '.',
    question: 'What is the ' + term + ' from ' + row.input[start] + ' to ' + row.input[end] + '?',
  }
}
export function changeAnswer(cards: Card[], q: string): GuidedAnswer | undefined {
  const match = /^what (?:is|was) (?:the )?([a-z ]+) from (\d+(?:\.\d+)?) to (\d+(?:\.\d+)?)$/.exec(q)
  if (!match) return
  const found = cards.filter((c) => plain(c.item.name) === match[1] && endpoints(c.item))
  if (found.length !== 1) return
  const item = found[0].item,
    { start, end } = endpoints(item)!
  const rows = [...item.examples, ...(item.additional ?? [])].filter(
    (x) =>
      typeof x.input[start] === 'number' &&
      typeof x.input[end] === 'number' &&
      String(x.input[start]) === match[2] &&
      String(x.input[end]) === match[3],
  )
  if (!rows.length || !rows.every((x) => typeof x.value === 'number' && x.value === rows[0].value))
    return
  return {
    item,
    tier: 'Tested',
    example: rows[0],
    text:
      'From ' +
      match[2] +
      ' to ' +
      match[3] +
      ', the ' +
      match[1] +
      ' was ' +
      compact(Number(rows[0].value)) +
      '.',
  }
}
