import assert from 'node:assert/strict'
import test from 'node:test'
import { mapFile, replayPoint } from '../engine/adapters/catalog.ts'
import { buildQuestion, reply, runAsAsked } from '../engine/questions.ts'
import type { Catalog } from '../engine/catalog.ts'
const path = 'src/fees.ts'
async function setup(text: string) {
  const source = { path, files: { [path]: text } }
  const items = await mapFile(source)
  const map: Catalog = {
    items,
    sha: 'b'.repeat(40),
    branch: 'main',
    updated: 'now',
    scanned: [path],
    paths: [path],
    gaps: [],
  }
  return {
    map,
    plan: (q: string) => buildQuestion(map, q),
    execute: async (q: string) =>
      runAsAsked(map, q, async (item, input) => {
        const row = await replayPoint(source, item, input)
        if (!row) throw Error('no result')
        return row
      }),
  }
}
test('answer a new amount with a direct call and never discard a qualifier', async () => {
  const { plan, execute } = await setup(
    'const cut=10000;export function computeAnnualIncomeTax(taxableAnnualIncome:number){return Math.max(0,(taxableAnnualIncome-cut)/5)}',
  )
  const ans = await execute('How much income tax on 50,000?')
  assert.equal(ans?.rows[0].value, 8000)
  assert.match(reply(ans!.choice, ans!.rows[0]), /8,000/)
  for (const q of [
    'How much income tax on -50000?',
    'How much income tax on $50000?',
    'How much tax on 50.001 after deductions?',
    'How much tax on 50,00?',
    'How much tax on 50,000 in 2025?',
    'How much sales tax on 50,000?',
    'How much tax on 5e4?',
  ])
    assert.equal(plan(q).length, 0, q)
})
test('bind percent and years only with visible units, and ask about missing loan inputs', async () => {
  const { execute, plan } = await setup(
    'const setup=1;export function calculateEMI(principal:number,annualRate:number,tenureMonths:number){return {emi:principal*(1+annualRate/100)/tenureMonths,totalInterest:principal*annualRate/100}}',
  )
  const ans = await execute('What is the monthly payment on 200000 at 5% for 30 years?')
  assert.deepEqual(ans?.rows[0].input, { principal: 200000, annualRate: 5, tenureMonths: 360 })
  assert.match(reply(ans!.choice, ans!.rows[0]), /583\.33/)
  assert.deepEqual(plan('How much interest on 100000?')[0].ask, ['annualRate', 'tenureMonths'])
  assert.equal(await execute('How much interest on 100000?'), undefined)
  assert.equal(plan('How much interest on 100000 at 20% over 3 months with a penalty?').length, 0)
})
test('a bare rate and competing interpretations stay questions, never an automatic execution', async () => {
  const { plan, execute } = await setup(
    'export function calculateMonthlyPayment(principal:number,rate:number,years:number){return principal*rate/years}',
  )
  const q = 'What is the monthly payment on 200000 at 5% for 30 years?'
  assert.deepEqual(plan(q)[0].ask, ['rate'])
  assert.equal(await execute(q), undefined)
  const ambiguous = await setup(
    'export function annualIncomeTax(income:number){return income/5};export function salesTax(amount:number){return amount/6}',
  )
  assert.equal(ambiguous.plan('What is the tax on 80,000?').length, 2)
  assert.equal(await ambiguous.execute('What is the tax on 80,000?'), undefined)
})
test('enumerate only the small declared alternatives and require an explicit geographical choice', async () => {
  const { execute } = await setup(
    "export function calculateVAT(amount:number,clientType:'local'|'foreign'){return clientType==='local'?amount/5:0}",
  )
  assert.deepEqual(
    (await execute('How much VAT on 500?'))?.rows.map((x) => x.value),
    [100, 0],
  )
  const states = await setup(
    "type Code='MA'|'CA';export function usStateTax(income:number,state:Code){return state==='CA'?income/5:income/4}",
  )
  assert.deepEqual(states.plan('How much state tax on 500?')[0].ask, ['state'])
  assert.equal((await states.execute('How much state tax on 500 in CA?'))?.rows[0].value, 100)
  assert.equal(await states.execute('How much state tax on 500 in TX?'), undefined)
})

test('a named tenure multiplied by twelve accepts years, while a bare number stays a question', async () => {
  const { execute } = await setup(
    'export function calculateEMI(principal:number,interestRate:number,tenure:number){const monthlyRate=interestRate/(12*100);const totalMonths=tenure*12;return principal/totalMonths+principal*monthlyRate}',
  )
  const result = await execute('How much is the EMI on 120000 at 6% for 10 years?')
  assert.equal(result?.rows[0].value, 1600)
})

test('the selected field controls the headline when the same EMI calculator reports both interest and a monthly amount', async () => {
  const { execute } = await setup(
    'const offset=2; export function calculateEMI(principal:number, annualRate:number, tenureYears:number){const r=annualRate/12/100;return {emi:principal*r,totalInterest:principal*r*12*tenureYears+offset}}',
  )
  const months = await execute('How much is the EMI on 100000 at 6% for 5 years?')
  const cost = await execute('How much interest do I pay on 100000 at 6% for 5 years?')
  assert.match(reply(months!.choice, months!.rows[0]), /monthly payment.*500/)
  assert.match(reply(cost!.choice, cost!.rows[0]), /^Total interest.*30,002/)
})
