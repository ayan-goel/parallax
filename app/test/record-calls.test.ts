import test from 'node:test'
import assert from 'node:assert/strict'
import { mapFile } from '../engine/adapters/catalog.ts'
import { typescript } from '../engine/adapters/typescript.ts'
import { enforce } from '../engine/enforce.ts'
import { collect } from '../server/collect.ts'
import { ask } from '../engine/catalog.ts'
import type { Rule } from '../engine/rules.ts'
const sample = (price: number) => ({
  path: 'src/product.ts',
  files: {
    'src/product.ts': `
 interface Quote{region:string;rates:Record<string,number>}
 export function quote(total:number,{region,rates}:Quote){return rates[region]*total+${price}}
 export class Checkout {
  constructor(public settings:Quote){}
  charge(total:number){return quote(total,this.settings)}
 }
 `,
    'test.ts': `import {quote,Checkout} from './src/product'
 const rates={US:1,UK:2};
 test("literal",()=>{
   const receipt=new Checkout({region:"UK",rates})
   assert.equal(receipt.charge(4),8)
   assert.equal(quote(4,{region:"UK",rates}),8)
   assert.equal(quote(8,{region:"US",rates}),8)
   quote(9,computed())
   throw Error('this test body must not run')
 })`,
  },
})
test('extract data-only records, instantiate the real receiver, protect the result and replay later edits', async () => {
  const a = sample(0),
    b = sample(1)
  const snapshot = await collect(
    { path: a.path, files: { [a.path]: a.files['src/product.ts'] } },
    Object.keys(a.files),
    'shop',
    async (p) => a.files[p as keyof typeof a.files],
  )
  assert.ok(snapshot.files['test.ts'])
  const items = await mapFile(snapshot)
  for (const name of ['quote', 'Checkout.charge']) {
    const item = items.find((i) => i.name === name)!
    assert.ok(item.count, item.gap)
    assert.equal(item.facts.length, 0)
    assert.ok(item.fixture)
    assert.ok(item.examples.some((x) => x.value === 8))
    assert.ok(!item.fixture.probe.includes('computed'))
    const scan = await typescript.scan({ base: a, head: b, watch: [name], scenarios: [item.fixture] })
    const pair = scan.comparisons.find((x) => x.result.name === name)!
    const point = item.examples.find((x) => x.value === 8)!
    const rule = {
      active: true,
      id: 'rate',
      operation: name,
      fixture: item.fixture,
      points: [{ input: point.input, expected: 8 }],
    } as Rule
    assert.equal(enforce(pair.after, [rule], pair.runner)[0].first?.actual, 9)
  }
})
test('a computed rate, accessor, spread or shadowed expression never becomes a literal call', async () => {
  for (const arg of [
    '{region:"UK",rates:load()}',
    '{get rates(){return {}},region:"UK"}',
    '{...settings}',
    '{region:"UK",rates:unknown}',
  ]) {
    const a = sample(0)
    a.files['test.ts'] = 'quote(4,' + arg + ')'
    const [item] = await mapFile(a)
    assert.ok(item.gap)
  }
})
test('observe primitive own fields without confusing them with an exception or reading getters', async () => {
  const path = 'objects.ts'
  const [item, b, c] = await mapFile({
    path,
    files: {
      [path]: `
 export function terms(n:number){return {threw:"none",count:n,required:true}}
 export function computed(n:number){return {get cost(){return n}}}
 export function nonfinite(n:number){return {n,invalid:NaN}}`,
    },
  })
  assert.ok(item.count)
  assert.deepEqual(item.examples[0].value, { record: { threw: 'none', count: -1, required: true } })
  assert.ok(b.gap && c.gap)
  assert.equal(ask([item], 'How does terms work?').tier, 'Tested')
})

test('a named quote must match a single complete recorded scenario including its rates', async () => {
  const path = 'price.ts'
  const map = await mapFile({
    path,
    files: {
      [path]:
        'type RateOptions={rates:Record<string,number>,from:string,to:string}; export function quote(amount:number,{from,to,rates}:RateOptions){return amount*rates[to]/rates[from]}',
      'test.ts':
        'quote(10,{from:"A",to:"B",rates:{A:2,B:3}});quote(11,{from:"A",to:"B",rates:{A:2,B:3}})',
    },
  })
  const q = 'What does quote return for 10 from A to B?'
  const a = ask(map, q)
  assert.equal(a.example?.value, 15)
  assert.match(a.text, /15/)
  assert.equal(ask(map, 'What does quote return for 10 from B to A?').tier, 'Not checked')
  assert.equal(ask(map, 'What does quote return for 10 from A to B today?').tier, 'Not checked')
  assert.equal(ask(map, 'What does quote return for 10.1 from A to B?').tier, 'Not checked')
  const first = map[0].examples[0]
  map[0].examples.push({ ...first, input: { ...first.input, arg2_rates_A: 3 }, value: 10 })
  assert.equal(ask(map, q).tier, 'Not checked')
})

test('an exact qualified question resolves separately from the free function', async () => {
  const path = 'quotes.ts'
  const items = await mapFile({
    path,
    files: {
      [path]:
        'export function change(value:number,{from,to}:Paths){return value} export class Pricing{constructor(public info:Data){} change(value:number,{from,to}:Paths){return value+1}}',
      'test.ts':
        'change(12,{from:"USD",to:"GBP"});new Pricing({fee:1}).change(12,{from:"USD",to:"GBP"})',
    },
  })
  assert.equal(ask(items, 'What does Pricing.change return for 12 from USD to GBP?').example?.value, 13)
  assert.equal(ask(items, 'What does change return for 12 from USD to GBP?').example?.value, 12)
})
