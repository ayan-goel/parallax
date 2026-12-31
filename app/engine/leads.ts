import { originLabel, readable, title, type Catalog, type Behavior } from './catalog.ts'
export const business =
  /\b(?:refund|payment|payout|shipping|delivery|transaction|balance|interest|tax|taxes|vat|charge|invoice|price|salary|income|amount|net|pension|surcharge|fee|payroll|conversion|convert|currency|discount|cost|approval|approve|claim|permission|role|transfer|limit|quota|mortgage|principal|commission|subtotal|total|contribution|emi|repayment|deduction|deposit)\b/i
export const support =
  /\b(?:parse|format|valid|validator|validation|label|date|path|link|slug|chart|neighbor|neighbour|display|current|color|css|icon|logger|test|style|route|filter|header|config|type|constants)\w*\b/i
export const authorization =
  /\b(?:approv\w*|reject\w*|reimburse\w*|claims?|expenses?|access|roles?|permissions?|authori[sz]\w*)\b/i
export const plain = (s: string) =>
  readable(s).replace(/^(?:calculate|calc|get|compute|determine|check) /, '')
const words = (s: string) => readable(s.replaceAll('/', ' '))
const groups = [
  /\b(?:tax|taxes|vat|sales tax|duty|customs|deductions?)\b/,
  /\b(?:fees?|commissions?|surcharge|charges?|costs?)\b/,
  /\b(?:loans?|interest|mortgage|principal|emi|repayments?|deposits?)\b/,
  /\b(?:conversions?|convert|currenc\w*|exchange|rates?)\b/,
  /\b(?:deliver\w*|shipping)\b/,
  /\b(?:refund\w*|returns?)\b/,
]
export function relates(query: string, text: string) {
  const target = words(text)
  return (
    groups.some((g) => g.test(query) && g.test(target)) ||
    (authorization.test(query) && authorization.test(target))
  )
}
function usefulWords(text: string) {
  return words(text).replace(/\b(?:tsx?|jsx?)$/, '')
}
export function relatedPaths(map: Catalog, kind: 'approval' | 'money', paths = map.paths) {
  const signal = kind === 'approval' ? authorization : business
  const calculation = /\b(?:calc|calculate|calculator|calculations?)\b/
  const weight = (p: string) =>
    Number(calculation.test(usefulWords(p)) && p.endsWith('.ts')) * 8 +
    Number(!map.scanned.includes(p)) * 4 +
    (/\b(?:approv\w*|authoriz\w*|polic\w*|permissions?|calculator|calculat\w*|tax|logic|controllers?|services?|engine)\b/.test(
      usefulWords(p),
    )
      ? 5
      : 0) -
    (support.test(usefulWords(p)) ? 5 : 0)
  return paths
    .filter(
      (p) =>
        !originLabel(p) &&
        !/(?:^|\/)(?:styles?|constants?|types?|index\.d)\.[cm]?[jt]sx?$/i.test(p) &&
        (signal.test(usefulWords(p)) || (kind === 'money' && calculation.test(usefulWords(p)))),
    )
    .sort((a, b) => weight(b) - weight(a))
    .slice(0, 5)
}

// Prefer a named calculation over utility and display code. When only a
// nested method matches, describe the enclosing operation's environment.
export function sourceLeads(map: Catalog, query = '') {
  const candidates = new Map<string, { item: Behavior; weight: number }>()
  const all = new Map(map.items.map((i) => [i.path + '#' + i.name, i]))
  for (const i of map.items) {
    if (!i.gap || !i.sourceHint || originLabel(i.path)) continue
    const term = words(i.name)
    if (
      (!business.test(term) && !authorization.test(term)) ||
      support.test(term) ||
      /\bcallback\b/.test(term)
    )
      continue
    if (
      query &&
      !relates(query, term) &&
      !query.split(/\W+/).some((t) => t.length > 3 && term.split(' ').includes(t))
    )
      continue
    const key = i.path + '#' + i.name.split('.')[0],
      parent = all.get(key)
    const item =
      parent?.gap &&
      parent.sourceHint &&
      (parent.sourceHint.storage || parent.sourceHint.state || parent.sourceHint.network)
        ? parent
        : i
    const weight =
      Number(/\b(?:calculate|calc|compute|approve|tax|vat|commission|fee)\b/.test(term)) * 3 +
      Number(item.sourceHint?.storage || item.sourceHint?.network || item.sourceHint?.state || false) *
        2 +
      Number(!!item.sourceHint?.parameters.length)
    if (!candidates.has(key) || candidates.get(key)!.weight < weight)
      candidates.set(key, { item, weight })
  }
  return [...candidates.values()]
    .sort((a, b) => b.weight - a.weight)
    .slice(0, 3)
    .map((x) => x.item)
}
export function nextStep(item: Behavior) {
  const info = item.sourceHint
  if (info?.storage)
    return 'This code refers to browser storage. A test needs a fixed, non-sensitive browser setting.'
  if (info?.network)
    return 'This code refers to a network call. Use a recorded response in an offline test.'
  if (info?.state)
    return 'This code refers to application state. A test needs to capture the starting state and the inputs together.'
  if (info?.imports.length)
    return 'This code references imported helpers. A test needs the same dependencies and a complete example.'
  if (/enclosing|callback/.test(item.gap ?? ''))
    return 'This code lives inside another operation. A test needs to reach it through its caller.'
  if (/budget/.test(item.gap ?? ''))
    return 'This check reached its file limit. Try a smaller file with a focused test.'
  if (/async/i.test(item.gap ?? ''))
    return 'This code waits for a result. Use a test with a fixed response.'
  return 'Add an example that supplies the inputs and checks the returned value.'
}
export function leadTitle(item: Behavior) {
  const term = plain(item.name.split('.').at(-1)!)
  return term === 'calculated result' ? 'Calculation' : title(term)
}
