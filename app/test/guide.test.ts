import assert from 'node:assert/strict'
import test from 'node:test'
import { mapFile } from '../engine/adapters/catalog.ts'
import { businessView, answerQuestion } from '../engine/briefs.ts'
import type { Catalog, Behavior, Example } from '../engine/catalog.ts'
function build(items: Behavior[], paths: string[] = []): Catalog {
  return {
    sha: 'a'.repeat(40),
    branch: 'main',
    paths: [...items.map((i) => i.path), ...paths],
    scanned: items.map((i) => i.path),
    items,
    gaps: [],
    updated: 'today',
  }
}
test('give useful evidence-free leads from code references, never from comments or a name alone', async () => {
  const path = 'src/Page.tsx'
  const items = await mapFile({
    path,
    files: {
      [path]: `import { getRate,state } from './checkout'
 // getRate and sessionStorage, both mentioned only in a comment below
 function helper(value){return value}
 const calcTax=(amount,currency)=>amount*getRate(currency)*state.tax
 function calculator(data){
 const x=localStorage.getItem('secretKey')
 function commission(value){return x*value}
 return commission(data.value)
 }`,
    },
  })
  const map = build(items, ['src/fees/styles.ts', 'src/payments/format.ts', 'src/billing/payment.ts'])
  const view = businessView(map)
  assert.ok(!view.cards.length)
  assert.ok(!JSON.stringify(items).includes('secretKey'))
  const a = answerQuestion(map, 'How much VAT on 500?')
  assert.equal(a.tier, 'Not checked')
  assert.equal(a.leads?.[0].name, 'calcTax')
  assert.deepEqual(a.leads?.[0].sourceHint?.parameters, ['amount', 'currency'])
  assert.equal(a.leads?.[0].sourceHint?.line, 4)
  assert.ok(a.leads?.[0].sourceHint?.imports.includes('getRate'))
  assert.equal(a.leads?.[0].sourceHint?.storage, false)
  assert.equal(answerQuestion(map, 'How much is the fee on 100?').leads?.[0].sourceHint?.storage, true)
  assert.ok(!a.paths?.some((p) => p.endsWith('styles.ts')))
  assert.ok(!a.item && !a.example && !a.rows)
})
test('a failed permission check is separate from money calculations and has no approval action', async () => {
  const path = 'src/access.ts'
  const items = await mapFile({
    path,
    files: { [path]: 'export async function canApproveClaim(claim:Claim){return service.check(claim)}' },
  })
  const a = answerQuestion(build(items), 'Who can approve a claim?')
  assert.equal(a.tier, 'Not checked')
  assert.equal(a.leads?.[0].name, 'canApproveClaim')
  assert.equal(a.rows, undefined)
})

test('a geographic state is not evidence of application state and file leads stay available beside helpers', async () => {
  const path = 'src/app.ts'
  const items = await mapFile({
    path,
    files: {
      [path]:
        'export function sum(a:number,b:number){return a+b} export function stateTax(homeValue:number,state:string){return fees[state]*homeValue}',
    },
  })
  const m = build(items, ['src/lib/calc.ts', 'src/view/Calculator.tsx'])
  const tax = answerQuestion(m, 'What is the tax on 80,000?')
  assert.equal(tax.tier, 'Not checked')
  assert.equal(tax.leads?.[0].sourceHint?.state, false)
  const tools = build([items[0]], ['src/lib/calc.ts', 'src/view/Calculator.tsx'])
  assert.equal(answerQuestion(tools, 'What is the tax on 80,000?').paths?.[0], 'src/lib/calc.ts')
})
