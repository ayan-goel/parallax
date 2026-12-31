import test from 'node:test'
import assert from 'node:assert/strict'
import { mapFile } from '../engine/adapters/catalog.ts'

test('replay a local test wrapper and record only the arguments used in each public example', async () => {
  const source =
    'export const defaults={annualRate:10}; export function estimate(f:Settings){return {charge:f.amount*f.annualRate/100,year:f.year}}'
  const cases = `import {defaults, estimate} from './due'
 const run=(patch:Partial<Settings>)=>estimate({...defaults,...patch})
 describe('quotes',()=>{
 it('one',()=>{const r=run({year:2025,amount:500,description:"irrelevant"});expect(r.charge).toBe(999)})
 it('two',()=>{const r=run({year:2026,amount:1500});expect(r.charge).toBe(999)})
 })`
  const [item] = await mapFile({ path: 'due.ts', files: { 'due.ts': source, 'due.test.ts': cases } })
  assert.deepEqual(
    item.examples.map((x) => x.value),
    [50, 150],
  )
  assert.deepEqual(item.examples[0].context, { year: 2025, amount: 500, annualRate: 10 })
  assert.deepEqual(item.examples[1].context, { year: 2026, amount: 1500, annualRate: 10 })
  assert.equal(item.facts.length, 0)
})
test('never attach a guessed argument to a repeated invocation or invoke getters for context', async () => {
  const source = 'export function charge(f:Settings){return f.amount}'
  const cases = `import {charge} from './due'
 test('two',()=>{const x=charge({amount:1+0}); const y=charge({amount:2+0}); expect(y).toBe(999)})
 test('getter',()=>{const y=charge({amount:2,get year(){throw Error("ignored")}}); expect(y).toBe(999)})`
  const [item] = await mapFile({ path: 'due.ts', files: { 'due.ts': source, 'due.test.ts': cases } })
  assert.equal(item.examples[0].context, undefined)
  assert.deepEqual(item.examples[1].context, { amount: 2 })
})

test('skip speculative loop strides without omitting neighboring operations', async () => {
  const [list, fee] = await mapFile({
    path: 'u.ts',
    files: {
      'u.ts':
        'export function list(start:number,end:number,step:number){let n=0;for(let i=start;i<end;i+=step){if(++n>20)break}return n} export function fee(amount:number){return amount+1}',
    },
  })
  assert.match(list.gap ?? '', /loop step/i)
  assert.ok(fee.count)
})

test('a bounded generator call can still omit a known positive stride', async () => {
  const [item] = await mapFile({
    path: 'r.ts',
    files: { 'r.ts': 'export function* sequence(n:number, step=1){for(let i=0;i<n;i+=step)yield i}' },
  })
  assert.equal(item.count, 25)
  assert.deepEqual(item.examples[3].value, [0, 1, 2])
})
