import test from 'node:test'
import assert from 'node:assert/strict'
import { parsePlan } from '../engine/agent/plan.ts'
import { verifyPlan, scenarioFor } from '../engine/agent/replay.ts'
import { packet } from '../engine/agent/packet.ts'
import { typescript } from '../engine/adapters/typescript.ts'
import { enforce } from '../engine/enforce.ts'
import type { Rule } from '../engine/rules.ts'
const path = 'src/checkout.ts',
  question = 'How much is the fee on 100?'
const plain = (rate = 2) => ({
  path,
  files: { [path]: `export const fees=(amount:number)=>({fee:amount*${rate}/100})` },
})
const proposed = {
  mode: 'module',
  args: [100],
  state: {},
  receiver: {},
  helpers: [],
  capture: '',
  field: ['fee'],
  meaning: 'Processing fee',
  assumptions: [],
}
function choose(data: Record<string, unknown> = {}, source = plain(), name = 'fees') {
  const packetData = packet(source.files, question)
  const ix = packetData.targets.findIndex((t) => t.symbol === name)
  assert.ok(ix >= 0, name)
  return parsePlan(
    JSON.stringify({ status: 'plan', target: ix, ...proposed, ...data }),
    packetData,
    question,
  )
}
test('a model can bind an existing operation but never supply a predicted answer, code or ignored amount', async () => {
  const plan = choose()
  const run = await verifyPlan(plain(), plan)
  assert.equal(run.value, 2)
  assert.deepEqual(run.checks, ['entered', 'repeat', 'knockout', 'dataflow'])
  for (const invalid of [
    { answer: 42 },
    { target: 50 },
    { args: [200] },
    { state: { 'x);alert(1)': 1 } },
    { args: [{ $code: '42' }] },
    { field: ['constructor'] },
    { mode: 'shell' },
    { state: { fees: 42 } },
    { args: [1234, 'x'.repeat(200)] },
  ]) {
    assert.throws(() => choose(invalid))
  }
  await assert.rejects(() => verifyPlan(plain(), choose({ field: ['other'] })))
  await assert.rejects(() => verifyPlan(plain(), { ...plan, path: 'unrelated.ts' }))
})
test('run a nested closure, show supplied state and capture a single write, then bind the unchanged setup to a later edit', async () => {
  const source = (n: number) => ({
    path,
    files: {
      [path]: `import {useState} from 'react';export function Checkout(){const [amount]=useState(0);const [fee,setFee]=useState(0);const calculateFee=()=>{setFee(amount+${n})};return null}`,
    },
  })
  const old = source(1)
  const plan = choose(
    {
      mode: 'slice',
      args: [],
      field: [],
      state: { amount: 100 },
      capture: 'setFee',
      assumptions: ['Simulated form state.'],
    },
    old,
    'Checkout.calculateFee',
  )
  const run = await verifyPlan(old, plan)
  assert.equal(run.value, 101)
  const fixture = scenarioFor(plan)
  const report = await typescript.scan({
    base: old,
    head: source(2),
    watch: [plan.symbol],
    scenarios: [fixture],
  })
  const comparison = report.comparisons.find((r) => r.result.name === plan.symbol)
  assert.ok(comparison?.runner)
  const rule: Rule = {
    path,
    unit: 'plain',
    source: 'x',
    reason: 'the fee',
    owner: 'Test',
    created: 'test',
    decision: 'Intended',
    scope: 'example',
    operation: plan.symbol,
    id: 'q',
    active: true,
    fixture,
    points: [{ input: { example: 1 }, expected: run.value }],
  }
  assert.equal(enforce('', [rule], comparison.runner)[0].failed, 1)
})
test('call a method with a declared form substitute but refuse unlinked targets, repeated effects or fabricated constants', async () => {
  const src = {
    path,
    files: { [path]: `class Service { fee(input:any){return input.get('amount').value+this.extra} }` },
  }
  const plan = choose(
    {
      mode: 'slice',
      args: [{ $form: { amount: 100 } }],
      receiver: { extra: 2 },
      field: [],
      assumptions: ['Form stand-in and 2 extra.'],
    },
    src,
    'Service.fee',
  )
  assert.equal((await verifyPlan(src, plan)).value, 102)
  await assert.rejects(() => verifyPlan(src, { ...plan, symbol: 'Other.fee' }))
  const duplicate = { path, files: { [path]: 'function fees(x:number){setResult(x);setResult(x)}' } }
  const invalid = choose(
    { mode: 'slice', field: [], capture: 'setResult', assumptions: ['single write'] },
    duplicate,
  )
  await assert.rejects(() => verifyPlan(duplicate, invalid))
})

test('only the exact reviewed question recalls a checked, still active harness on this snapshot', async () => {
  const { savedObservation } = await import('../engine/agent/saved.ts')
  const plan = choose()
  const fixture = scenarioFor(plan)
  const item = {
    path,
    name: plan.symbol,
    unit: 'plain',
    label: 'Fee',
    summary: 'One fee',
    fixture,
    facts: [],
    count: 1,
    domains: {},
    examples: [{ input: { example: 1 }, value: 2 }],
  }
  const map = {
    items: [],
    assisted: [item],
    paths: [path],
    sha: 'a'.repeat(40),
    updated: 'x',
    scanned: [],
    branch: 'main',
    gaps: [],
  }
  const rule: Rule = {
    id: '1',
    owner: 'You',
    reason: 'Preserve',
    active: true,
    decision: 'Intended',
    source: 'abc',
    scope: 'one',
    created: 'now',
    unit: 'plain',
    path,
    operation: plan.symbol,
    fixture,
    points: [{ input: { example: 1 }, expected: 2 }],
  }
  assert.equal(savedObservation(map, [rule], question)?.item.examples[0].value, 2)
  assert.equal(savedObservation(map, [rule], question + ' after tax'), undefined)
  assert.equal(savedObservation(map, [{ ...rule, active: false }], question), undefined)
  assert.equal(savedObservation({ ...map, assisted: [] }, [rule], question), undefined)
  assert.equal(
    savedObservation(
      { ...map, assisted: [], items: [{ ...item, examples: [{ input: { example: 1 }, value: 4 }] }] },
      [rule],
      question,
    )?.conflict,
    true,
  )
})

test('a numerically successful call with absent required record fields is rejected even when that branch ignores them', async () => {
  const source = {
    path,
    files: {
      [path]:
        "import type {Inputs} from './types';export function fees(input:Inputs){return {fee:input.amount/10}}",
      'src/types.ts':
        'export interface Inputs { amount:number; breakdown:{salary:number; rent:number}; optional?:boolean }',
    },
  }
  const plan = choose({ args: [{ amount: 100, breakdown: { salary: 100 } }] }, source)
  await assert.rejects(() => verifyPlan(source, plan), /required field/)
  const good = choose({ args: [{ amount: 100, breakdown: { salary: 100, rent: 0 } }] }, source)
  assert.equal((await verifyPlan(source, good)).value, 10)
})
