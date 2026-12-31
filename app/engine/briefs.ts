import { askable, simulation } from './questions.ts'
import { approvalSummary, decisionAnswer, type DecisionExamples } from './decisions.ts'
import { changeCard, changeAnswer } from './highlights.ts'
import {
  savedRecord,
  pairedCard,
  pairAnswer,
  recordHighlight,
  caption,
  numberPattern,
} from './highlights.ts'
import { sourceLeads, business, authorization, support, plain, relatedPaths, relates } from './leads.ts'
import {
  ask,
  inputLabel,
  originLabel,
  quoteQuestion,
  readable,
  representative,
  testStep,
  title,
  type Behavior,
  type Answer,
  type Catalog,
  type Example,
} from './catalog.ts'
import { recordQuestion } from './record-answer.ts'
import { display, type Atom } from './types.ts'

export type GuidedAnswer = Answer & {
  checks?: DecisionExamples[]
  rows?: Example[]
  paths?: string[]
  leads?: Behavior[]
  note?: string
  heading?: string
}
export type Card = {
  item: Behavior
  heading: string
  summary: string
  question: string
  rows: Example[]
  kind: 'tax' | 'delivery' | 'ordinary' | 'comparison'
  weight: number
}
const words = (s: string) => readable(s.replaceAll('/', ' '))
const format = (v: Atom, unit: string) =>
  typeof v === 'number' && Number.isSafeInteger(v) && unit === 'plain'
    ? v.toLocaleString('en-US')
    : display(v, unit)
const useful = (x: Example) => !(typeof x.value === 'object' && 'threw' in x.value)
function observedInputs(item: Behavior, x: Example) {
  const values = x.context ?? x.input
  return Object.entries(values).map(([k, v]) => [readable(inputLabel(item, k)), v] as const)
}
export function describeInput(item: Behavior, x: Example) {
  if (!x.context && testStep(item, x)?.input) return testStep(item, x)!.input!
  return observedInputs(item, x)
    .map(([k, v]) => k + ' ' + format(v, item.unit))
    .join(' · ')
}
export function shownValue(item: Behavior, x: Example) {
  return format(x.value, item.unit)
}

function quality(item: Behavior, x: Example) {
  // Prefer ordinary positive, small, readable examples in summaries. Keep
  // negatives, errors and edge probes accessible in the full explorer.
  let score = useful(x) ? 1 : -100
  for (const [key, v] of observedInputs(item, x)) {
    if (typeof v === 'number')
      score +=
        v < 0
          ? -20
          : v === 0
            ? -4
            : !Number.isInteger(v)
              ? -6
              : v > 1000
                ? -2
                : [1, 10, 100].includes(v)
                  ? 3
                  : 1
    if (typeof v === 'number') {
      if (
        /(?:^| )(principal|income|balance|amount|subtotal|salary|price)$/.test(key) &&
        v >= 100 &&
        v <= 1000000
      )
        score += 5
      if (/years?|months?|days?|qty|items|age/.test(key) && v > 60 && v < 1900) score -= 12
      if (/rate/.test(key) && v > 30) score -= 8
    }
    if (typeof v === 'string' && !v) score -= 20
    if (key === 'principal' && typeof v === 'number' && v >= 1000 && v <= 1000000 && v % 100 === 0)
      score += 6
    if (/count|items|years|qty/.test(key) && typeof v === 'number' && !Number.isInteger(v)) score -= 10
  }
  if (String(x.value).length > 14 && typeof x.value === 'number') score -= 5
  return score
}
function generalExample(item: Behavior) {
  if (item.fixture || item.facts.length || item.unit !== 'plain') return representative(item)
  let best = item.examples[0],
    score = -Infinity
  for (const row of item.examples) {
    const value = quality(item, row)
    if (value > score) {
      best = row
      score = value
    }
  }
  return best
}
function generalText(item: Behavior, row: Example) {
  if (
    !row ||
    item.fixture ||
    item.facts.length ||
    item.label !== title(item.name) ||
    typeof row.value === 'object'
  )
    return item.summary
  const inputs = describeInput(item, row)
  if (!inputs || inputs.length > 130) return item.summary
  if (typeof row.value === 'boolean')
    return 'For ' + inputs + ', this check returned ' + (row.value ? 'yes.' : 'no.')
  return 'With ' + inputs + ', the result was ' + shownValue(item, row) + '.'
}
function taxCard(item: Behavior): Card | undefined {
  // A name match alone never establishes what was measured. Require a
  // numeric projection of incomeTax and the observed amount and tax year.
  const rows = item.examples.filter(
    (x) =>
      typeof x.value === 'number' &&
      typeof x.context?.amount === 'number' &&
      typeof x.context?.year === 'number' &&
      Number.isSafeInteger(x.context.amount) &&
      x.context.amount >= 0 &&
      Number.isInteger(x.context.year) &&
      x.context.year >= 1000 &&
      x.context.year <= 9999 &&
      /^[a-zA-Z_$][\w$]*\.incomeTax$/.test(testStep(item, x)?.expression ?? ''),
  )
  if (!rows.length || item.sharedCases?.length) return
  const row = rows[0],
    amount = Number(row.context!.amount).toLocaleString('en-US')
  return {
    item,
    kind: 'tax',
    heading: 'Income tax',
    summary:
      'For ' +
      amount +
      ' in ' +
      row.context!.year +
      ', the income tax in this example was ' +
      shownValue(item, row) +
      '.',
    question: 'How much income tax on ' + amount + '?',
    rows,
    weight: 120,
  }
}
function deliveryCard(item: Behavior): Card | undefined {
  if (!/^(?:delivery|shipping) (?:fee|cost)$/.test(plain(item.name))) return
  const rows = item.examples.filter(
    (x) =>
      typeof x.value === 'number' &&
      typeof x.context?.cartValue === 'number' &&
      x.context.cartValue > 0 &&
      typeof x.context.numberOfItems === 'number' &&
      x.context.numberOfItems > 0 &&
      testStep(item, x)?.expression.startsWith(item.name + '('),
  )
  const free = rows.find((x) => x.value === 0),
    paid = rows.find((x) => Number(x.value) > 0)
  if (!free || !paid || item.sharedCases?.length) return
  return {
    item,
    kind: 'delivery',
    heading: 'Delivery fees',
    weight: 130,
    rows: [free, paid, ...rows.filter((x) => x !== free && x !== paid)],
    question: 'When is delivery free?',
    summary:
      'A cart worth ' +
      format(free.context!.cartValue, item.unit) +
      ' had no delivery fee. A cart worth ' +
      format(paid.context!.cartValue, item.unit) +
      ' had a fee of ' +
      shownValue(item, paid) +
      '.',
  }
}
function makeCard(item: Behavior): Card | undefined {
  if (item.gap || !item.examples.length) return
  if (item.approval)
    return { item, ...approvalSummary(item), rows: item.examples, kind: 'ordinary', weight: 140 }
  if (item.assumptions) {
    const question = askable(item) ?? 'Show ' + readable(item.name)
    const mode = simulation(item)
    const name = item.name.split('.').at(-1)!
    const heading =
      item.fixture?.recipe === 'setting'
        ? 'Fees with a stored setting'
        : caption(name) === 'Result'
          ? 'Payment calculation'
          : caption(name)
    const summary =
      mode === 'Simulated browser setting'
        ? 'Supply a sample rate to run the calculation without reading a browser.'
        : mode === 'Simulated form'
          ? 'Try the form calculation with your own values. Only the update from the handler was captured.'
          : mode === 'Selected totals only'
            ? 'Choose a term and a start date to check the returned totals. The schedule is outside this check.'
            : 'Try the calculation using its declared inputs.'
    return { item, question, heading, summary, weight: 95, kind: 'ordinary', rows: [item.examples[0]] }
  }
  const specific = taxCard(item) ?? deliveryCard(item) ?? pairedCard(item) ?? changeCard(item)
  if (specific) return specific
  const term = plain(item.name),
    fact = item.facts.at(-1)
  const sample = generalExample(item)
  // Unconstrained string probes and format tokens are useful diagnostics
  // but are not credible customer choices for a calculation.
  const questionable =
    !item.fixture &&
    Object.values(sample.input).some(
      (v) =>
        typeof v === 'string' &&
        [
          '',
          'a',
          'test',
          '0',
          '1.25',
          'YYYY',
          '2020-01-01',
          'HH:mm:ss',
          'Z',
          'ZZ',
          'YYYY-MM-DD',
          'D',
          '[a]',
          'HH',
          'H',
        ].includes(v),
    )
  const record = questionable ? undefined : recordHighlight(item, sample)
  const booleanTopic =
    !item.fixture && !fact && typeof sample.value === 'boolean' && /^is [a-z ]+$/.test(term)
      ? term.slice(3)
      : undefined
  const question =
    record?.question ??
    specificPrompt(item, sample) ??
    (booleanTopic
      ? 'Show ' + (/^[aeiou]/.test(booleanTopic) ? 'an ' : 'a ') + booleanTopic + ' example'
      : undefined) ??
    (fact
      ? 'Can ' +
        (item.name === 'refund' ? 'a ' : '') +
        item.name +
        (fact.direction === 'lower' ? ' fall below the ' : ' exceed the ') +
        fact.field +
        '?'
      : (quoteQuestion(item) ??
        recordQuestion(item) ??
        (item.name === 'transfer' && item.label === 'Transfer limits'
          ? 'What does transfer return for 501?'
          : item.name === 'shipping' && item.unit === 'usd'
            ? 'What does shipping cost for a member at $100?'
            : business.test(term) && !item.fixture && item.unit === 'plain'
              ? 'Show ' + term
              : 'Show ' + readable(item.name))))
  return {
    item,
    heading:
      item.label !== title(item.name)
        ? item.label
        : booleanTopic
          ? title(booleanTopic) + ' check'
          : caption(item.name),
    kind: 'ordinary',
    question,
    rows: [sample],
    summary: questionable
      ? 'This used generated text inputs. Check the values before interpreting the result.'
      : (record?.summary ?? generalText(item, sample)),
    weight:
      (record ? 75 : business.test(term) ? 50 : 0) +
      (item.fixture?.steps ? 12 : 0) +
      (fact ? 40 : 0) -
      (originLabel(item.path) ? 90 : 0) -
      (support.test(term) ? 40 : 0) -
      (item.name.includes('callback') ? 20 : 0) -
      (questionable ? 90 : 0),
  }
}
export function businessView(map: Catalog) {
  const cards = map.items
    .map(makeCard)
    .filter((x): x is Card => !!x)
    .sort((a, b) => b.weight - a.weight)
  const byItem = new Map(cards.map((c) => [c.item, c]))
  const featured = cards.filter((c) => c.weight >= 25).slice(0, 5)
  return { cards, featured, byItem, leads: sourceLeads(map), approval: relatedPaths(map, 'approval') }
}
function measured(card: Card, rows: Example[], text: string, note: string): GuidedAnswer {
  return {
    item: card.item,
    tier: 'Tested',
    rows,
    heading: card.heading,
    text,
    note,
    example: rows.length === 1 ? rows[0] : undefined,
  }
}
export function answerQuestion(map: Catalog, query: string, view = businessView(map)): GuidedAnswer {
  const q = query.trim().toLowerCase().replace(/[?]$/, '').replace(/\s+/g, ' ')
  const unavailable = (text: string, paths?: string[]): GuidedAnswer => ({
    tier: 'Not checked',
    text,
    paths,
    leads: sourceLeads(map, q),
  })
  const one = (kind: Card['kind']) => {
    const found = view.cards.filter((c) => c.kind === kind)
    return found.length === 1 ? found[0] : undefined
  }
  const decision = decisionAnswer(map.items, q)
  if (decision) return decision
  const fee = one('delivery')
  if (fee) {
    const free =
      /^(?:when (?:is|do i get) (?:delivery free|free delivery)|when (?:is|do i get) (?:shipping free|free shipping)|when do i pay no delivery fee|is delivery ever free)$/.test(
        q,
      )
    const match = q.match(
      new RegExp(
        '^(?:how much is (?:delivery|shipping)|what is the delivery fee) for (?:a )?(?:cart|order)(?: of| worth)? (' +
          numberPattern +
          '(?:\\.\\d+)?)$',
      ),
    )
    if (free || match) {
      const rows = free
        ? fee.rows.slice(0, 2)
        : fee.rows.filter((x) => String(x.context?.cartValue) === match![1].replaceAll(',', ''))
      if (!rows.length) return unavailable('That cart value was not in a recorded delivery example.')
      return measured(
        fee,
        rows,
        free
          ? fee.summary
          : rows.length === 1
            ? 'The delivery fee was ' + shownValue(fee.item, rows[0]) + ' for this order.'
            : 'Several orders had that cart value.',
        'These are recorded orders. They don’t establish an exact free-delivery threshold.',
      )
    }
  }
  const tax = one('tax')
  if (tax) {
    const match = q.match(
      new RegExp(
        '^(?:how much (?:income )?tax(?: (?:do|would|will) i pay)? (?:on|for)|what is the (?:income )?tax on) (' +
          numberPattern +
          ')(?: in (\\d{4}))?$',
      ),
    )
    if (match) {
      const rows = tax.rows
        .filter(
          (x) =>
            String(x.context!.amount) === match[1].replaceAll(',', '') &&
            (!match[2] || String(x.context!.year) === match[2]),
        )
        .sort((a, b) => Number(a.context!.year) - Number(b.context!.year))
      if (!rows.length)
        return unavailable('No matching income tax example was checked for that amount and year.')
      return measured(
        tax,
        rows,
        rows.length === 1
          ? 'Income tax was ' +
              shownValue(tax.item, rows[0]) +
              ' in the ' +
              rows[0].context!.year +
              ' example.'
          : 'Income tax on ' +
              format(rows[0].context!.amount, 'plain') +
              ' in ' +
              rows.length +
              ' recorded examples.',
        'These figures come from the calculator’s test cases. They cover income tax only. Other deductions and personal circumstances can change take-home pay.',
      )
    }
  }
  const simple =
    changeAnswer(view.cards, q) ??
    savedRecord(view.cards, q) ??
    pairAnswer(view.cards, q) ??
    simpleQuestion(view.cards, q)
  if (simple) return simple
  const answer = ask(map.items, query)
  if (answer.tier !== 'Not checked' || answer.choices) return answer
  if (authorization.test(q))
    return unavailable(
      'No recorded approval decision answers that question. A screen or file name alone cannot establish who has permission.',
      view.approval,
    )
  if (!view.cards.length)
    return unavailable(
      sourceLeads(map, q).length
        ? 'No example ran for this question. Here’s where to start checking.'
        : 'No example answered that question. Try a source file or a test with a recorded result.',
      relatedPaths(map, 'money'),
    )
  const tokens = words(q)
    .split(/\s+/)
    .filter(
      (x) =>
        x.length > 3 &&
        ![
          'what',
          'when',
          'does',
          'that',
          'this',
          'with',
          'only',
          'have',
          'much',
          'about',
          'from',
        ].includes(x),
    )
  const relevant = view.cards
    .filter(
      (c) =>
        relates(q, c.heading + ' ' + c.summary) ||
        tokens.some((t) => (' ' + words(c.heading) + ' ').includes(' ' + t + ' ')),
    )
    .slice(0, 4)
  if (!relevant.length) {
    const paths = business.test(q)
      ? relatedPaths(map, 'money').filter((p) => !map.scanned.includes(p))
      : []
    if (sourceLeads(map, q).length || paths.length)
      return unavailable('No recorded result answers that question.', paths)
  }
  return relevant.length && !answer.item?.gap
    ? {
        tier: 'Not checked',
        text: 'I don’t have an exact answer. These related examples may help.',
        choices: relevant.map((x) => x.item),
      }
    : answer
}

function roleTarget(item: Behavior) {
  if (
    item.fixture ||
    !item.examples.length ||
    !item.examples.every(
      (x) =>
        Object.keys(x.input).length === 1 &&
        typeof x.input.role === 'string' &&
        /^[a-z][a-z -]{0,30}$/.test(x.input.role) &&
        typeof x.value === 'boolean',
    )
  )
    return
  return /^can approve (reimbursement|expense|claim|invoice|payment|refund)$/.exec(
    readable(item.name),
  )?.[1]
}
const amountKey =
  /^(?:amount|subtotal|total|price|cart value|gross|income|salary|principal|balance|cost|value)$/
function oneAmount(item: Behavior, sample: Example) {
  const keys = Object.keys(sample.input)
  if (
    item.fixture ||
    keys.length !== 1 ||
    !amountKey.test(readable(keys[0])) ||
    !item.examples.every(
      (x) =>
        Object.keys(x.input).length === 1 &&
        typeof x.input[keys[0]] === 'number' &&
        typeof x.value === 'number',
    )
  )
    return
  return keys[0]
}
function specificPrompt(item: Behavior, sample: Example) {
  if (item.facts.length) return
  const target = roleTarget(item)
  if (target) return 'Who can approve ' + (/^[aeiou]/.test(target) ? 'an ' : 'a ') + target + '?'
  const key = oneAmount(item, sample)
  if (key && item.unit === 'plain' && business.test(plain(item.name)) && Number(sample.input[key]) > 0)
    return 'What is the ' + plain(item.name) + ' on ' + sample.input[key] + '?'
}

// Match the full noun and complete input. Topic overlap can suggest a file,
// but can never select an answer or silently discard an extra condition.
function simpleQuestion(cards: Card[], q: string): GuidedAnswer | undefined {
  const booleanExample = /^show an? ([a-z ]+) example$/.exec(q)
  if (booleanExample) {
    const found = cards.filter(
      (c) =>
        !c.item.fixture &&
        plain(c.item.name) === 'is ' + booleanExample[1] &&
        typeof c.rows[0]?.value === 'boolean' &&
        c.weight >= 0,
    )
    if (found.length === 1)
      return { tier: 'Tested', item: found[0].item, text: found[0].summary, example: found[0].rows[0] }
    return
  }
  const who =
    /^(?:who can|can (?:a |an )?([a-z]+)) approve (?:a |an )?(reimbursement|expense|claim|invoice|payment|refund)s?$/.exec(
      q,
    )
  if (who) {
    const targets = cards.filter((c) => roleTarget(c.item) === who[2])
    if (targets.length !== 1) return
    const card = targets[0]
    const rows = card.item.examples.filter((x) => !who[1] || x.input.role === who[1])
    if (!rows.length || rows.length > 12) return
    return measured(
      card,
      rows,
      'The ' + who[2] + ' check returned these decisions for the tested roles.',
      'This is one function. The application may apply other checks before an approval.',
    )
  }
  const detail =
    /^(?:what is|how much is|how much was|what was) (?:the )?([a-z ]+?) (?:on|for|at) ([\d,.]+)$/.exec(q)
  const overview = /^(?:how (?:does|do) (?:the )?([a-z ]+) work|show (?:the )?([a-z ]+))$/.exec(q)
  const noun = (detail?.[1] ?? overview?.[1] ?? overview?.[2])?.replace(
    /(fee|cost|payment|refund|transfer|discount|charge|commission)s$/,
    '$1',
  )
  if (!noun || !business.test(noun)) return
  const found = cards.filter((c) => plain(c.item.name) === noun)
  if (found.length !== 1) return
  const card = found[0],
    item = card.item
  if (detail) {
    const key = oneAmount(item, card.rows[0])
    if (
      !key ||
      item.unit !== 'plain' ||
      !new RegExp('^' + numberPattern + '(?:\\.\\d+)?$').test(detail[2])
    )
      return
    const rows = item.examples.filter((x) => String(x.input[key]) === detail[2].replaceAll(',', ''))
    if (rows.length !== 1) return
    return measured(
      card,
      rows,
      'For ' +
        describeInput(item, rows[0]) +
        ', the ' +
        noun +
        ' was ' +
        shownValue(item, rows[0]) +
        '.',
      'One recorded input. No currency is assumed.',
    )
  }
  if (item.facts.length || item.fixture || !card.rows.length || typeof card.rows[0].value === 'object')
    return
  return { tier: 'Tested', text: card.summary, item, example: card.rows[0] }
}
