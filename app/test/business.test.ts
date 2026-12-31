import test from 'node:test'
import assert from 'node:assert/strict'
import { businessView, answerQuestion, describeInput } from '../engine/briefs.ts'
import type { Behavior, Catalog, Example } from '../engine/catalog.ts'
const op = (name: string, examples: Example[]): Behavior => ({
  path: 'src/' + name + '.ts',
  name,
  label: name,
  summary: '',
  domains: {},
  examples,
  count: examples.length,
  facts: [],
  unit: 'plain',
})
const build = (items: Behavior[], paths: string[] = []): Catalog => ({
  items,
  paths: [...items.map((i) => i.path), ...paths],
  branch: 'main',
  sha: 'X',
  updated: 'X',
  scanned: items.map((i) => i.path),
  gaps: [],
})
const fees = op(
  'calculateDeliveryFee',
  [0, 10, 200].map((cartValue, i) => ({
    input: { step: i + 1 },
    context: { cartValue, numberOfItems: 2 },
    value: [0, 2, 0][i],
  })),
)
fees.fixture = {
  symbol: fees.name,
  probe: '',
  inputs: fees.examples.map((x) => x.input),
  title: 'Checkout',
  steps: [1, 2, 3].map((step) => ({
    step,
    path: 'test.ts',
    line: step,
    expression: 'calculateDeliveryFee(order)',
  })),
}
test('prioritize meaningful fee examples and leave conditions outside observations unanswered', () => {
  const map = build([op('formatPath', [{ input: { n: -1 }, value: '/-1' }]), fees])
  const view = businessView(map)
  assert.equal(view.cards[0].item, fees)
  const answer = answerQuestion(map, 'When is delivery free?')
  assert.equal(answer.tier, 'Tested')
  assert.match(answer.text, /200/)
  assert.equal(answer.rows?.[0].value, 0)
  assert.ok(answer.rows?.every((row) => row.context?.cartValue !== 0))
  assert.equal(answerQuestion(map, 'How much is delivery for a cart of 10?').rows?.[0].value, 2)
  for (const q of [
    'When is delivery free on Sundays?',
    'How much is delivery for a cart of 10.9?',
    'How much is delivery for a cart of -10?',
  ])
    assert.equal(answerQuestion(map, q).tier, 'Not checked', q)
  assert.equal(
    answerQuestion(build([fees, { ...fees, path: 'other.ts' }]), 'When is delivery free?').tier,
    'Not checked',
  )
  assert.match(describeInput(fees, fees.examples[2]), /200/)
})
test('an income-tax lookup distinguishes years and deductions and never treats an amount as a threshold', () => {
  const tax = op('calculate', [
    { input: { step: 1 }, context: { amount: 50000, year: 2026 }, value: 7200 },
    { input: { step: 2 }, context: { amount: 50000, year: 2027 }, value: 6450 },
    { input: { step: 3 }, context: { amount: 50000, year: 2026 }, value: 582 },
  ])
  tax.fixture = {
    symbol: tax.name,
    probe: '',
    inputs: tax.examples.map((x) => x.input),
    title: 'Source',
    steps: ['r.incomeTax', 'r.incomeTax', 'r.other'].map((expression, i) => ({
      expression,
      path: 'a.test.ts',
      line: i,
      step: i + 1,
    })),
  }
  const map = build([tax])
  const answer = answerQuestion(map, 'How much tax do I pay on 50,000?')
  assert.equal(answer.rows?.length, 2)
  assert.match(answer.text, /income tax/i)
  assert.deepEqual(
    answerQuestion(map, 'How much income tax on 50000 in 2026?').rows?.map((x) => x.value),
    [7200],
  )
  for (const q of [
    'How much tax on 50000 in 2024?',
    'How much tax on 50000 if married?',
    'How much tax do I pay on 500,00?',
    'How much tax do I pay on 50000.50?',
    'What is my take home on 50000?',
  ])
    assert.equal(answerQuestion(map, q).tier, 'Not checked', q)
})
test('approval file names are leads, and cannot grant access or suggest a rule', () => {
  const map = build(
    [op('parseClaim', [{ input: { n: 3 }, value: true }])],
    ['pages/Claims.tsx', 'lib/approvals.ts'],
  )
  const a = answerQuestion(map, 'Who can approve a reimbursement?')
  assert.equal(a.tier, 'Not checked')
  assert.equal(a.item, undefined)
  assert.ok(a.paths?.includes('lib/approvals.ts'))
  assert.ok(!a.rows)
})
test('match a plain fee name to an exact single input and keep ambiguous calculations separate', () => {
  const fee = op('calculateProcessingFee', [
    { input: { amount: 100 }, value: 2.5 },
    { input: { amount: 200 }, value: 5 },
  ])
  const map = build([fee])
  const a = answerQuestion(map, 'How much is the processing fee on 100?')
  assert.equal(a.tier, 'Tested')
  assert.equal(a.example?.value, 2.5)
  assert.match(a.text, /2\.5/)
  assert.equal(answerQuestion(map, 'How do processing fees work?').item, fee)
  for (const q of [
    'How much is the processing fee on -100?',
    'How much is the processing fee on $100?',
    'How much is the processing fee on 100 today?',
    'How much is the processing fee on 100.3?',
  ])
    assert.equal(answerQuestion(map, q).tier, 'Not checked')
  assert.equal(
    answerQuestion(
      build([fee, { ...fee, name: 'getProcessingFee' }]),
      'How much is the processing fee on 100?',
    ).tier,
    'Not checked',
  )
})
test('describe only the tested roles of one exact approval check, even for a broad question', () => {
  const check = op('canApproveReimbursement', [
    { input: { role: 'staff' }, value: false },
    { input: { role: 'manager' }, value: true },
  ])
  const map = build([check])
  const a = answerQuestion(map, 'Who can approve a reimbursement?')
  assert.equal(a.tier, 'Tested')
  assert.equal(a.rows?.length, 2)
  assert.equal(answerQuestion(map, 'Can a manager approve a reimbursement?').example?.value, true)
  for (const q of [
    'Can an intern approve a reimbursement?',
    'Can a manager approve a reimbursement above 100?',
    'Who can approve an invoice?',
  ])
    assert.equal(answerQuestion(map, q).tier, 'Not checked')
  assert.equal(
    answerQuestion(build([{ ...check, fixture: fees.fixture }]), 'Who can approve a reimbursement?')
      .tier,
    'Not checked',
  )
})
test('an unsupported question never grants a rule for another test case and preserves a path forward', () => {
  const m = build([fees])
  const a = answerQuestion(m, 'When is delivery free on Saturdays?')
  assert.equal(a.tier, 'Not checked')
  assert.ok(a.choices?.length)
  assert.ok(!a.example)
  assert.ok(!a.rows)
})
test('contrast two real cases holding every other input fixed, and never guess another amount', () => {
  const vat = op('calculateVAT', [
    { input: { income: 100, clientType: 'local' }, value: 22 },
    { input: { clientType: 'export', income: 100 }, value: 0 },
    { input: { income: 20, clientType: 'local' }, value: 8 },
  ])
  const map = build([vat])
  const view = businessView(map)
  assert.match(view.cards[0].summary, /local.*22/)
  assert.match(view.cards[0].summary, /export.*0/)
  const a = answerQuestion(map, 'How much VAT on 100?')
  assert.equal(a.rows?.length, 2)
  assert.equal(a.example, undefined)
  assert.equal(answerQuestion(map, view.cards[0].question).rows?.length, 2)
  for (const q of [
    'How much VAT on 200?',
    'How much VAT on 100 in May?',
    'How much VAT on $100?',
    'How much tax on 100?',
    'How much VAT on 1,00?',
  ])
    assert.equal(answerQuestion(map, q).tier, 'Not checked', q)
  const other = build([{ ...vat, examples: [vat.examples[1], vat.examples[2]] }])
  assert.ok(
    !businessView(other).cards[0].summary.includes('export') ||
      !businessView(other).cards[0].summary.includes('local'),
  )
})

test('surface a concrete loan calculation with all terms and exact inspected values, keeping qualifiers', () => {
  const loan = op('calculateLoan', [
    { input: { principal: -1, annualRate: 2, years: -1 }, value: { record: { totalInterest: -0.001 } } },
    {
      input: { principal: 10000, annualRate: 5, years: 1 },
      value: { record: { totalInterest: 275.02123456, totalAmount: 10275.02123456 } },
    },
  ])
  const m = build([loan])
  const card = businessView(m).cards[0]
  assert.equal(card.rows[0], loan.examples[1])
  assert.match(card.summary, /10,000/)
  assert.match(card.summary, /275.02/)
  assert.match(card.summary, /annual rate 5/i)
  assert.equal(answerQuestion(m, card.question).example, loan.examples[1])
  const unknown = answerQuestion(m, 'How much interest do I pay on 100000?')
  assert.equal(unknown.tier, 'Not checked')
  assert.equal(unknown.choices?.[0], loan)
  assert.ok(!unknown.example)
})

test('direction matters for start and end values, including a saved case', () => {
  const item = op('calculateSimpleReturn', [
    { input: { startNAV: 1, endNAV: 1 }, value: 0 },
    { input: { startNAV: 100, endNAV: 101 }, value: 1 },
    { input: { startNAV: -1, endNAV: 1 }, value: -200 },
  ])
  item.label = 'Calculate simple return'
  item.additional = [{ input: { startNAV: 200, endNAV: 230 }, value: 15 }]
  const view = businessView(build([item]))
  const question = view.cards[0].question
  assert.match(question, /from 100 to 101/)
  assert.equal(answerQuestion(build([item]), question).example?.value, 1)
  assert.equal(
    answerQuestion(build([item]), 'What is the simple return from 200 to 230?').example?.value,
    15,
  )
  for (const q of [
    'What is the simple return from 230 to 200?',
    'What is the simple return from 200 to 230 net of tax?',
    'What is the simple return from 200 to $230?',
  ])
    assert.equal(answerQuestion(build([item]), q).tier, 'Not checked')
})

test('ask for a named boolean example without generalizing or swallowing extra conditions', () => {
  const item = op('isFreeDelivery', [{ input: { items: 3, price: 100 }, value: true }])
  item.label = 'Is free delivery'
  const m = build([item])
  const card = businessView(m).cards[0]
  assert.equal(card.question, 'Show a free delivery example')
  assert.equal(answerQuestion(m, card.question).example?.value, true)
  assert.equal(answerQuestion(m, card.question + ' on Monday').tier, 'Not checked')
})
