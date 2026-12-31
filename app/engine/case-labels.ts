import { contextLabel } from './decisions.ts'
import { caption } from './highlights.ts'
import { inputLabel, readable, testStep, title, type Behavior, type Example } from './catalog.ts'
import { describeInput, shownValue } from './briefs.ts'
import { display, type Atom } from './types.ts'

const integer = (v: number) => (Number.isSafeInteger(v) ? v.toLocaleString('en-US') : String(v))

// Context labels describe the original execution. The saved rule checks the
// selected scenario's observed result, not every call with these fields.
export function caseLabel(item: Behavior, row: Example) {
  if (item.approval) return { input: contextLabel(row.input), output: 'Helper result', omit: [] }
  const ctx = row.context
  const step = testStep(item, row)
  const projection = step?.expression.match(/\.([a-zA-Z_$][\w$]*)$/)?.[1]
  if (ctx && typeof ctx.year === 'number' && typeof ctx.amount === 'number' && projection) {
    return {
      input: ctx.year + ' · ' + integer(ctx.amount) + (ctx.period === 'year' ? ' a year' : ''),
      output: title(projection),
      omit: ['year', 'amount', ...(ctx.period === 'year' ? ['period'] : [])],
    }
  }
  if (
    ctx &&
    typeof ctx.cartValue === 'number' &&
    step?.expression.startsWith(item.name + '(') &&
    /^(?:calculate |get |compute )?(delivery|shipping) (fee|cost)$/.test(readable(item.name))
  ) {
    return {
      input: 'Cart value ' + integer(ctx.cartValue),
      output: readable(item.name).includes('shipping') ? 'Shipping fee' : 'Delivery fee',
      omit: ['cartValue'],
    }
  }
  return {
    input: step && !ctx ? 'Test case ' + step.step : describeInput(item, row),
    output: projection ? title(projection) : step ? 'Recorded result' : 'Result',
    omit: Object.keys(ctx ?? {}),
  }
}
export function otherConditions(item: Behavior, row: Example) {
  const { omit } = caseLabel(item, row)
  return Object.entries(row.context ?? {})
    .filter(([k]) => !omit.includes(k))
    .map(([k, v]) => {
      if (k === 'numberOfItems' && typeof v === 'number') return v + ' ' + (v === 1 ? 'item' : 'items')
      return readable(inputLabel(item, k)) + ' ' + (typeof v === 'string' ? v : display(v, 'plain'))
    })
    .join(' · ')
}
export function ruleDraft(item: Behavior, row: Example, expected: Atom = row.value) {
  const info = caseLabel(item, row)
  const step = testStep(item, row)
  const subject =
    info.output === 'Result' || info.output === 'Recorded result'
      ? item.label === title(item.name)
        ? caption(item.name)
        : item.label
      : info.output
  const value =
    typeof expected === 'object' ? 'the saved result' : shownValue(item, { ...row, value: expected })
  if (item.approval)
    return (expected ? 'Allow' : 'Decline') + ' this simulated approval · ' + info.input + '.'
  if (item.fixture?.recipe) {
    const context =
      item.fixture.recipe === 'form'
        ? 'simulated form'
        : item.fixture.recipe === 'setting'
          ? 'simulated browser setting'
          : item.fixture.recipe === 'schedule'
            ? 'selected totals'
            : 'calculation'
    const condition =
      typeof expected === 'object' ? 'Keep the recorded values' : 'Keep the result at ' + value
    return condition + ' for this ' + context + ' · ' + info.input + '.'
  }
  const text = subject + ' should be ' + value + ' for ' + info.input + '.'
  const forStep =
    subject +
    ' should be ' +
    value +
    ' in test case ' +
    step?.step +
    (row.context ? ' (' + info.input + ')' : '') +
    '.'
  const draft = step ? forStep : text
  return draft.length <= 280 ? draft : ''
}
