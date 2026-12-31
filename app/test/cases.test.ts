import assert from 'node:assert/strict'
import test from 'node:test'
import { mapFile } from '../engine/adapters/catalog.ts'
import { typescript } from '../engine/adapters/typescript.ts'
import { enforce } from '../engine/enforce.ts'
import type { Rule } from '../engine/rules.ts'
const moduleAt = (rate: number, tests = script) => ({
  path: 'src/checkout.ts',
  files: {
    'src/checkout.ts': `export class Account{
   total=0
   constructor(private quote:(n:number)=>number){}
   deposit(n:number){this.total+=this.quote(n)}
   balance(){return this.total+${rate}}
 }`,
    'tests/checkout.test.ts': tests,
  },
})
const script = `import { Account } from '../src/checkout'
describe('balance',()=>{
 it('after two payments',()=>{
   const a = new Account(value=>value*3)
   a.deposit(11)
   a.deposit(4)
   expect(a.balance()).toBe(999999)
 })
 it('after a single payment',()=>{
   const a = new Account(value=>value-1)
   a.deposit(2)
   assert.strictEqual(a.balance(),999998)
 })
})`

test('use original setup and callbacks but never take an expected value as an observation', async () => {
  const base = moduleAt(0)
  const item = (await mapFile(base)).find((i) => i.name === 'Account.balance')!
  assert.equal(item.count, 2, item.gap)
  assert.equal(item.facts.length, 0)
  assert.deepEqual(
    item.examples.map((x) => x.value),
    [45, 1],
  )
  assert.ok(!item.fixture!.probe.includes('99999'))
  assert.equal((await mapFile(base)).find((i) => i.name === 'Account.deposit')?.count, 0)
  const candidate = moduleAt(2, script.replaceAll('11', '88'))
  const review = await typescript.scan({ base, head: candidate })
  const c = review.comparisons.find((c) => c.result.name === 'Account.balance')!
  assert.deepEqual(
    c.result.changes.flatMap((x) => x.rows.map((y) => y.after)),
    [47, 3],
  )
  const point = item.examples[0]
  const rule: Rule = {
    id: 'a',
    path: item.path,
    operation: item.name,
    reason: 'keep balance',
    decision: 'Intended',
    scope: 'exact',
    owner: 'owner',
    created: 'then',
    active: true,
    fixture: item.fixture,
    points: [{ input: point.input, expected: point.value }],
    source: 'base',
    unit: 'plain',
  }
  assert.equal(enforce(c.after, [rule], c.runner)[0].first?.actual, 47)
})
test('unknown setup, calls never reached, unsupported output and global effects stay unchecked', async () => {
  for (const body of [
    'const a = missingService();expect(a.balance()).toBe(12)',
    'const a = new Account(n=>n);expect(false?a.balance():6).toBe(6)',
    'const a = new Account(n=>n);expect({a, n:a.balance()}).toEqual({})',
    'const a = new Account(n=>n);fetch("https://example.invalid");expect(a.balance()).toBe(0)',
    'const a = new Account(n=>n);expect(a.balance()).toMatchSnapshot()',
  ]) {
    const testText = "import {Account} from '../src/checkout';it('a',()=>{" + body + '})'
    const item = (await mapFile(moduleAt(0, testText))).find((i) => i.name === 'Account.balance')!
    assert.equal(item.count, 0, body)
  }
})
test('unannotated setup can supply an actual higher order function input', async () => {
  const files = {
    'src/rate.ts': 'export function net(q:(value:number)=>number){return q(11)}',
    'src/rate.test.ts':
      "import {net} from './rate';it('case',()=>{const x=net(n=>n+2); expect(x).toEqual(10)})",
  }
  const [item] = await mapFile({ path: 'src/rate.ts', files })
  assert.equal(item.examples[0]?.value, 13)
})

test('keep the real facade import, setup hook and terminal projection on a method', async () => {
  const source = (n: number) => ({
    path: 'src/value.ts',
    files: {
      'src/value.ts': `export default class Line{ constructor(public n:number){} plus(x:number){return new Line(this.n+x+${n})} getValue(){return this.n} }`,
      'src/index.ts': "export {default as Price} from './value'",
      'tests/value.test.ts': `import {Price} from '../src'
    describe('quoted',()=>{let a:Price;beforeEach(()=>{a=new Price(10)})
      it('sum',()=>{expect(a.plus(7).getValue()).toBe(99)})
    })`,
    },
  })
  const pair = await typescript.scan({ base: source(0), head: source(1) })
  const cost = pair.comparisons.find((x) => x.result.name === 'Line.plus')
  assert.ok(cost, pair.findings[0].reason)
  assert.equal(cost.result.changes[0].rows[0].before, 17)
  assert.equal(cost.result.changes[0].rows[0].after, 18)
  const [entry] = cost.runner!.fixture!.steps!
  assert.equal(entry.path, 'tests/value.test.ts')
})
test('read named arguments in callback positions, but require trace entry', async () => {
  const file = (method: string) => ({
    path: 'src/order.ts',
    files: {
      'src/order.ts': 'export const order=(a:Money,b:Money)=>a-b',
      'test.ts':
        "import {order} from './src/order'; test('sort',()=>{const list=[4,3,2];expect(list." +
        method +
        '(order)).toEqual([])})',
    },
  })
  const [sorted] = await mapFile(file('sort'))
  assert.equal(sorted.count, 1, sorted.gap)
  assert.deepEqual(sorted.examples[0].value, [2, 3, 4])
  const [miss] = await mapFile(file('includes'))
  assert.ok(miss.gap)
})

test('an exception in setup is never mistaken for the value at the next assertion', async () => {
  const file = moduleAt(0, script.replace('a.deposit(2)', 'a.deposit(2); a.balance(); null.fail()'))
  const x = (await mapFile(file)).find((i) => i.name === 'Account.balance')!
  assert.ok(x.examples.every((e) => typeof e.value === 'number'))
})

test('table-driven tests keep the tied inputs, omit the answer column and compare exact integers', async () => {
  const path = 'src/ops.ts'
  const files = {
    [path]:
      'export enum Kind{UP,DOWN}; export function fraction(value:bigint,kind:Kind){return kind===Kind.UP?value+1n:value}',
    'test/ops.ts': `import {fraction,Kind} from '../src/ops.js';describe('divide',()=>{
  const rows=[[2n,Kind.UP,99991n],[4n,Kind.DOWN,99992n]]
  for(const r of rows){it('table',()=>{assert.equal(fraction(r[0],r[1]),r[2])})}
  })`,
  }
  const item = (await mapFile({ path, files })).find((i) => i.name === 'fraction')!
  assert.equal(item.count, 2, item.gap)
  assert.deepEqual(
    item.examples.map((e) => e.value),
    [{ bigint: '3' }, { bigint: '4' }],
  )
  assert.ok(!item.fixture?.probe.includes('9999'))
})

test('direct cases can reach a function after the generated sample budget, and preserve the original matcher input', async () => {
  const path = 'src/calculation.ts'
  const files = {
    [path]: Array.from({ length: 13 }, (_, i) => 'export const price' + i + '=(v:number)=>v+' + i).join(
      '\n',
    ),
    'test.ts':
      "import test from 'ava';import {price12} from './src/calculation';test('late', t=>{ const n=price12(8);t.is(n,300000) })",
  }
  const last = (await mapFile({ path, files })).find((i) => i.name === 'price12')!
  assert.equal(last.count, 1, last.gap)
  assert.equal(last.examples[0].value, 20)
  assert.ok(!last.fixture?.probe.includes('300000'))
})

test('a changed call graph cannot reuse an identical result for an unreached case', async () => {
  const code = (skip: boolean) => ({
    path: 'amount.ts',
    files: {
      'amount.ts': `export function price(x:Money){return x} export function route(x:number){return ${skip ? 'x===3?x:' : ''}price(x)}`,
      'amount.test.ts':
        "import {route} from './amount';it('one',()=>{expect(route(3)).toBe(3)});it('two',()=>{expect(route(4)).toBe(4)})",
    },
  })
  const plan = {
    title: 'same fee input',
    symbol: 'price',
    steps: [
      { step: 1, path: 'amount.test.ts', line: 1, expression: 'route(3)' },
      { step: 2, path: 'amount.test.ts', line: 1, expression: 'route(4)' },
    ],
    inputs: [{ step: 1 }, { step: 2 }],
    probe: "import {route} from './amount';function observe(i){return route(i===1?3:4)}",
  }
  const review = await typescript.scan({
    base: code(false),
    head: code(true),
    watch: ['price'],
    scenarios: [plan],
  })
  const pair = review.comparisons.find((c) => c.result.name === 'price')!
  const rule: Rule = {
    id: 'a',
    path: pair.path,
    operation: 'price',
    reason: 'keep price',
    decision: 'Intended',
    scope: 'exact',
    owner: 'owner',
    created: 'then',
    active: true,
    fixture: plan,
    points: [{ input: { step: 1 }, expected: 3 }],
    source: 'base',
    unit: 'plain',
  }
  assert.deepEqual(pair.runner?.reachedSteps, [2])
  assert.ok(enforce(pair.after, [rule], pair.runner)[0].gap)
})
