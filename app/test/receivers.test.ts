import test from 'node:test'
import assert from 'node:assert/strict'
import { typescript } from '../engine/adapters/typescript.ts'
import { mapFile } from '../engine/adapters/catalog.ts'
import { enforce } from '../engine/enforce.ts'
import type { Rule } from '../engine/rules.ts'
const moduleAt = (s: string) => ({ path: 'src/price.ts', files: { 'src/price.ts': s } })
const shop = (rate: number) =>
  moduleAt(`type Product={amount:number;member:boolean}
export class Receipt{
 constructor(private item:Product){}
 get subtotal(){return this.item.amount}
 fee=(units:number)=> this.item.member?0:units*${rate}
 total(units:number){return this.subtotal+this.fee(units)}
 static valid(amount:number){return amount>=0}
}
export function shipping({amount,member}:Product){return member?0:amount+${rate}}
`)

test('exercise class operations, getters and typed records with an explicit call shape', async () => {
  const mapped = await mapFile(shop(2))
  for (const name of ['Receipt.subtotal', 'Receipt.fee', 'Receipt.total', 'Receipt.valid', 'shipping']) {
    const item = mapped.find((b) => b.name === name)
    assert.ok(item?.count, name + ': ' + item?.gap)
    assert.ok(item.fixture)
    assert.equal(item.facts.length, 0)
  }
  const before = shop(2),
    after = shop(3)
  const diff = await typescript.scan({ base: before, head: after })
  for (const name of ['Receipt.fee', 'shipping']) {
    const comparison = diff.comparisons.find((c) => c.result.name === name)
    assert.ok(comparison?.result.changed)
    const example = comparison.result.changes[0].rows[0]
    const rule = {
      active: true,
      id: 'rate',
      operation: name,
      fixture: comparison.runner!.fixture,
      points: [{ input: example.input, expected: example.before }],
    } as Rule
    assert.equal(enforce(comparison.after, [rule], comparison.runner)[0].failed, 1)
  }
})

test('do not assume a class initialization, fabricate an import, or displace an explicit scenario', async () => {
  const source = moduleAt(
    'export class Cost{constructor(readonly external:Service){} fee(){return this.external.call()}}',
  )
  assert.ok((await mapFile(source)).every((b) => b.gap))
  const changed = shop(3)
  const result = await typescript.scan({
    base: shop(2),
    head: changed,
    scenarios: [
      {
        symbol: 'shipping',
        title: 'Not called',
        inputs: [{ n: 4 }],
        probe: 'function observe(n){return n}',
      },
    ],
  })
  assert.equal(result.findings.find((f) => f.symbol === 'shipping')?.tier, 'unchecked')
})

test('use representable union arms, never pass analogues of required service objects', async () => {
  const stats = await mapFile(
    moduleAt(
      'export function kind(x: string | number){return typeof x} export function shape(x:unknown){return typeof x}',
    ),
  )
  for (const b of stats) {
    assert.ok(b.examples.some((e) => e.value === 'string'))
    assert.ok(b.examples.some((e) => e.value === 'number'))
  }
})

test('use known arrays for Iterable, object and unbounded generic parameters and answer exactly named questions', async () => {
  const { ask } = await import('../engine/catalog.ts')
  const items = await mapFile(
    moduleAt(`
 interface Quote { amount:number }
 export class Budget implements Quote { constructor(public amount:number){} get available(){return this.amount} }
 export const is = (x:unknown)=>Boolean(x)
 export const isPositive=(x:number)=>x>0
 export const size=(x: Iterable<unknown>)=>Array.from(x).length
 export const kind=(x:object)=>Array.isArray(x)
 export function compare<T>(a:T,b:T){return Object.is(a,b)}
 `),
  )
  for (const key of ['Budget.available', 'isPositive', 'size', 'kind', 'compare']) {
    const item = items.find((i) => i.name === key)
    assert.ok(item?.count, key + ' ' + item?.gap)
    assert.equal(ask(items, 'How does ' + key + ' work?').item?.name, key)
  }
  const duplicate = { ...items[2], path: 'another.ts' }
  assert.equal(ask([...items, duplicate], 'How does ' + duplicate.name + ' work?').tier, 'Not checked')
})
test('a failed unrelated initializer allows an explicitly isolated operation only', async () => {
  const items = await mapFile(
    moduleAt(
      'const missing=unavailable(); export const addOne=(n:number)=>n+1; export const addUnknown=(n:number)=>missing+n',
    ),
  )
  assert.ok(items.find((i) => i.name === 'addOne')?.context?.includes('Isolated'))
  assert.ok(items.find((i) => i.name === 'addUnknown')?.gap)
})

test('generic constraints and literal templates generate real values without treating constraints as proofs', async () => {
  const s = moduleAt(`
 type Side = "left"|"right"
 type Axis = "start"|"end"
 type Placement = \`\${Side}-\${Axis}\`
 export function split<T extends string>(value?:T){return (value??"").split("-")}
 export function side(position:Placement){return position.split("-")[0]}
 export const asText = <T extends string | number>(n:T)=>String(n)
 `)
  const out = await mapFile(s)
  assert.ok(
    out
      .find((i) => i.name === 'split')
      ?.examples.some((x) => Array.isArray(x.value) && typeof x.value[0] === 'string'),
  )
  assert.equal(out.find((i) => i.name === 'side')?.count, 4)
  assert.ok(out.find((i) => i.name === 'asText')?.count)
  assert.ok(out.every((i) => !i.facts.length))
})
