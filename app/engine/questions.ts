import { originLabel, readable, title, type Behavior, type Catalog, type Example } from './catalog.ts'
import { numberPattern, moneyInput, caption, numberText } from './highlights.ts'
import { parseNumber, inputFor } from './trials.ts'
import { plain, support } from './leads.ts'
import { display, type Atom } from './types.ts'

type Intent = { topic: string; amount: number; rate?: number; years?: number; place?: string }
export type Choice = {
  item: Behavior
  heading: string
  input: Example['input']
  ask: string[]
  cases?: Example['input'][]
  field?: string
  topic: string
  hint?: number
}
export type QueryRun = (item: Behavior, input: Example['input']) => Promise<Example>
type Observation = { choice: Choice; rows: Example[] }
const topics =
  '(?:annual income tax|income tax|federal tax|state tax|sales tax|vat|tax|monthly payment|mortgage payment|emi|total interest|interest|processing fee|service fee|fee|commission|discount|shipping fee|delivery fee|refund|take home pay|net pay)'
const query = new RegExp(
  '^(?:(?:how much|what)(?: is| was)?(?: the| my)?) (' +
    topics +
    ')(?: (?:do|will|would) i pay)? (?:on|for|at) (?:a loan of |a principal of )?(' +
    numberPattern +
    '(?:\\.\\d+)?)(?: at (\\d{1,3}(?:\\.\\d{1,6})?)%(?: annual interest)?)?(?: (?:for|over) (\\d{1,2}) years?)?(?: in ([a-z]{2}))?\\??$',
)
const loan = /^(?:monthly payment|mortgage payment|emi|total interest|interest)$/
const amounts =
  /^(?:(?:loan|mortgage|purchase|transaction|order|base|payment|original|cart) (?:principal|value|price|amount)|taxable|taxable income|annual gross income|compensation|gross salary|amount borrowed|loan|principal amount)$/
const removeArticle = (s: string) => s.replace(/^the /, '')
export function requestFor(phrase: string): Intent | undefined {
  const m = query.exec(phrase.trim().toLowerCase().replace(/\s+/g, ' '))
  if (!m) return
  const [, topic, amount, rate, years, place] = m
  const n = parseNumber(amount.replaceAll(',', ''))
  if (
    n === undefined ||
    ((years || rate) && !loan.test(topic)) ||
    (years && Number(years) < 1) ||
    (rate && parseNumber(rate) === undefined)
  )
    return
  return {
    topic,
    amount: n,
    rate: rate ? Number(rate) : undefined,
    years: years ? Number(years) : undefined,
    place,
  }
}

function selector(item: Behavior, intent: Intent) {
  const term = removeArticle(plain(item.assumptions ? item.name.split('.').at(-1)! : item.name)),
    topic = intent.topic
  const result = item.examples.find((e) => typeof e.value === 'object' && 'record' in e.value)?.value
  const fields = result && typeof result === 'object' && 'record' in result ? result.record : undefined
  const field = (...keys: string[]) =>
    keys.find((key) => fields && typeof fields[key] === 'number' && !Object.hasOwn(item.domains, key))
  if (
    support.test(term) ||
    originLabel(item.path) ||
    !item.editable ||
    item.gap ||
    (item.fixture && !item.assumptions) ||
    item.unit !== 'plain'
  )
    return
  const selected = (...keys: string[]) =>
    fields ? field(...keys) : item.examples.some((x) => typeof x.value === 'number') ? '' : undefined
  if (item.fixture?.recipe === 'setting' && fields && ['fee', 'commission'].includes(topic)) {
    return ['fee', 'commission'].find(
      (k) =>
        typeof fields[k] === 'number' ||
        (typeof fields[k] === 'string' && /^-?\d+(?:\.\d+)?$/.test(fields[k])),
    )
  }
  if (loan.test(topic)) {
    if (
      item.fixture?.recipe === 'form' &&
      fields &&
      topic !== 'interest' &&
      topic !== 'total interest' &&
      Object.hasOwn(fields, 'monthly') &&
      typeof fields.monthly === 'number' &&
      item.percentages?.length
    )
      return 'monthly'
    if (!/\b(loan|monthly|payment|mortgage|repayment|emi|interest|installment|instalment)\b/.test(term))
      return
    if (/interest/.test(topic)) {
      if (!fields && !/^(?:total |loan |mortgage )?interest$/.test(term)) return
      return selected('totalInterest', 'interest')
    }
    if (
      !fields &&
      !/^(?:monthly (?:loan |mortgage )?(?:payment|repayment|instalment|installment)|emi)$/.test(term)
    )
      return
    return selected('monthlyPayment', 'emi', 'monthlyEMI', 'monthlyEmi', 'monthlyInstallment')
  }
  if (topic.includes('tax')) {
    if (!/\btax$/.test(term)) return
    if (
      topic !== 'tax' &&
      term !== topic &&
      !(topic === 'income tax' && term === 'annual income tax') &&
      !(topic === 'state tax' && term === 'us state tax') &&
      !(topic === 'federal tax' && term === 'us federal tax')
    )
      return
    return selected('totalTax', 'incomeTax', 'tax')
  }
  if (topic === term || (topic === 'fee' && term.endsWith(' fee')))
    return selected('fee', 'commission', 'amount', 'total', 'netPay')
}
function controlsFor(item: Behavior, intent: Intent): Choice | undefined {
  const field = selector(item, intent)
  if (field === undefined || !item.editable) return
  const controls = Object.entries(item.editable)
  const main = controls.filter(
    ([key, t]) => t === 'number' && (moneyInput.test(readable(key)) || amounts.test(readable(key))),
  )
  if (main.length !== 1) return
  const input: Example['input'] = { [main[0][0]]: intent.amount },
    ask: string[] = []
  let rateUsed = false,
    yearsUsed = false,
    stateUsed = false
  for (const [key, kind] of controls) {
    if (Object.hasOwn(input, key)) continue
    const name = readable(key)
    if (
      intent.years !== undefined &&
      ['tenure type', 'tenure unit'].includes(name) &&
      Array.isArray(kind) &&
      kind.includes('years')
    ) {
      input[key] = 'years'
    } else if (intent.place && /^(?:state|state code|province)$/.test(name) && Array.isArray(kind)) {
      const state = kind.find((x) => typeof x === 'string' && x.toLowerCase() === intent.place)
      if (!state || stateUsed) return
      input[key] = state
      stateUsed = true
    } else if (
      intent.rate !== undefined &&
      kind === 'number' &&
      /^(?:(?:annual|yearly) )?(?:interest )?(?:rate|percent|interest)$/.test(name)
    ) {
      if (rateUsed) return
      if (item.percentages?.includes(key)) input[key] = intent.rate
      else ask.push(key)
      rateUsed = true
    } else if (
      intent.years !== undefined &&
      kind === 'number' &&
      (item.years?.includes(key) ||
        (key === 'tenure' &&
          item.fixture?.recipe === 'schedule' &&
          ('tenureUnit' in item.editable || 'tenureType' in item.editable)) ||
        item.months?.includes(key) ||
        /^(?:(?:loan|mortgage) )?(?:(?:term|duration|tenure|period)(?: in)? )?(?:years|months)$/.test(
          name,
        ))
    ) {
      if (yearsUsed) return
      input[key] = intent.years * (name.endsWith('months') || item.months?.includes(key) ? 12 : 1)
      yearsUsed = true
    } else ask.push(key)
  }
  // Any unused part of a question can change the meaning. Do not discard
  // dates, terms or geographical qualifiers to force a match.
  if (
    (intent.rate !== undefined && !rateUsed) ||
    (intent.years !== undefined && !yearsUsed) ||
    (intent.place && !stateUsed)
  )
    return
  const plan: Choice = {
    item,
    heading: caption(item.assumptions ? item.name.split('.').at(-1)! : item.name),
    input,
    ask,
    topic: intent.topic,
    field: field || undefined,
    hint: intent.rate,
  }
  if (item.fixture?.recipe === 'setting') {
    const flag = ask.find((k) => Array.isArray(item.editable![k]))
    if (flag) {
      plan.ask = ask.filter((k) => k !== flag)
      plan.cases = [false, true].map((v) => ({ ...input, [flag]: v }))
    }
    plan.heading = title(field || intent.topic)
  } else if (ask.length === 1) {
    const key = ask[0],
      options = item.editable[key]
    // All alternatives are visible. Never pick the first customer type
    // or turn a default flag into a hidden business assumption.
    if (
      Array.isArray(options) &&
      options.length <= 4 &&
      /^(?:type|client type|customer type|member|is member|plan|tier)$/.test(readable(key))
    ) {
      plan.cases = options.map((v) => ({ ...input, [key]: v }))
      plan.ask = []
    }
  }
  return plan
}
export function buildQuestion(map: Catalog, query: string) {
  const intent = requestFor(query)
  if (!intent) return []
  return map.items.flatMap((i) => controlsFor(i, intent) ?? [])
}
export function needed(key: string, choice: Choice) {
  const name = readable(key)
  if (name === 'stored percentage') return 'What percentage should we test?'
  if (name.startsWith('stored ')) return 'What ' + name.slice(7) + ' should the simulated browser use?'
  if (name === 'start date') return 'When does repayment start?'
  if (name === 'kids' || name === 'children') return 'How many children?'
  if (/state|province/.test(name)) return 'Which ' + name + '?'
  if (name.includes('years')) return 'How many years?'
  if (name.includes('months')) return 'How many months?'
  if (choice.item.percentages?.includes(key)) return 'What annual rate (%) should we use?'
  if (choice.item.months?.includes(key)) return 'How many months?'
  if (choice.item.years?.includes(key)) return 'How many years?'
  if (name.includes('rate'))
    return choice.hint === undefined
      ? 'What ' + name + ' should the calculator use?'
      : 'What number represents ' + choice.hint + '% here?'
  if (name === 'age') return 'What age should we use?'
  return 'Which value for ' + name + '?'
}
export function valueFor(choice: Choice, row: Example): number | string | undefined {
  const result = row.value
  const n = choice.field
    ? typeof result === 'object' && 'record' in result
      ? result.record[choice.field]
      : undefined
    : result
  if (choice.item.fixture?.recipe === 'setting' && typeof n === 'string' && /^-?\d+(?:\.\d+)?$/.test(n))
    return n
  return typeof n === 'number' && Number.isFinite(n) ? n : undefined
}
export function reply(choice: Choice, row: Example) {
  const value = valueFor(choice, row)
  if (value === undefined) throw Error('No numeric result matched this question.')
  const label =
    /^(emi|monthlyEmi|monthlyEMI|monthly|monthlyPayment|monthlyInstallment)$/i.test(
      choice.field ?? '',
    ) ||
    (!choice.field && choice.heading === 'Loan payments (EMI)')
      ? 'The monthly payment'
      : choice.field
        ? title(choice.field)
        : choice.heading
  if (typeof value === 'string') return label + ' returned “' + value + '”.'
  const amount = Number.isInteger(value)
    ? numberText(value)
    : Number(value.toFixed(2)) === value
      ? String(value)
      : Math.abs(value) < 0.01
        ? String(value)
        : 'about ' +
          Number(value.toFixed(2)).toLocaleString('en-US', {
            minimumFractionDigits: 2,
            maximumFractionDigits: 2,
          })
  return label + ' was ' + amount + '.'
}
export async function runChoice(
  choice: Choice,
  run: QueryRun,
  supplied: Record<string, Atom> = {},
): Promise<Observation> {
  if (
    Object.keys(supplied).length !== choice.ask.length ||
    !choice.ask.every((k) => Object.hasOwn(supplied, k))
  )
    throw Error('Review the remaining inputs first.')
  const rows: Example[] = []
  for (const point of choice.cases ?? [{ ...choice.input, ...supplied }]) {
    const expected = inputFor(choice.item, { ...point, ...supplied })
    const row = await run(choice.item, expected)
    if (JSON.stringify(expected) !== JSON.stringify(row.input) || valueFor(choice, row) === undefined)
      throw Error('No matching numeric result. Nothing was saved.')
    rows.push(row)
  }
  return { choice, rows }
}
export async function runAsAsked(map: Catalog, q: string, run: QueryRun) {
  const plans = buildQuestion(map, q)
  if (plans.length !== 1 || plans[0].ask.length) return
  return runChoice(plans[0], run)
}

// Examples in the prompt are questions only. Suppress any that cannot
// resolve to this operation or would replace an explicit test scenario.
export function askable(item: Behavior) {
  if (!item.editable) return
  const term = plain(item.name.split('.').at(-1)!)
  if (item.fixture?.recipe === 'setting') return 'How much is the fee on 100?'
  if (/^(?:annual )?income tax$/.test(term)) return 'How much income tax on 50,000?'
  if (/^(?:us )?state tax$/.test(term)) return 'How much state tax on 80,000?'
  if (/^(?:us )?federal tax$/.test(term)) return 'How much federal tax on 80,000?'
  if (term === 'vat') return 'How much VAT on 500?'
  if (/^(?:emi|monthly payment|monthly mortgage payment|mortgage|loan|result)$/.test(term))
    return 'What is the monthly payment on 100,000 at 8% for 5 years?'
  if (/^(?:processing |service )?fee$/.test(term)) return 'How much is the ' + term + ' on 100?'
}

export function simulation(item: Behavior) {
  if (item.approval) return 'Simulated people'
  switch (item.fixture?.recipe) {
    case 'form':
      return 'Simulated form'
    case 'setting':
      return 'Simulated browser setting'
    case 'schedule':
      return 'Selected totals only'
    case 'record':
      return 'Typed inputs'
  }
}

// Describe the actual varying input. A typed rate used for both runs is
// shared context even if the reader entered it after asking the question.
export function compareTitle(choice: Choice, rows: Example[]) {
  if (rows.length === 1) return reply(choice, rows[0])
  const changed = Object.keys(rows[0].input).filter((k) =>
    rows.some((r) => r.input[k] !== rows[0].input[k]),
  )
  const field =
    choice.field === 'monthly' ? 'Monthly payment' : choice.field ? title(choice.field) : choice.heading
  if (changed.length !== 1) return field + ' across ' + rows.length + ' checked examples'
  const key = changed[0]
  if (key === 'type' && choice.item.fixture?.recipe === 'setting')
    return 'The two modes returned ' + rows.map((r) => valueFor(choice, r)).join(' and ') + '.'
  return field + ' by ' + readable(key)
}
export function summaryScope(item: Behavior) {
  switch (item.fixture?.recipe) {
    case 'form':
      return 'We ran the original calculation with simulated form inputs. Only the value written by the handler was checked.'
    case 'setting':
      return 'This uses a simulated browser setting. Any mode labels refer to the switch in the code.'
    case 'schedule':
      return 'Only the selected totals were checked. The full repayment schedule was outside this run.'
    case 'record':
      return 'The inputs were passed together as a record. Optional fields were omitted.'
    default:
      return 'This is one isolated calculation. The rest of the application was outside this run.'
  }
}
