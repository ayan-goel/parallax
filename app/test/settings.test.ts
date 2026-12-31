import test from 'node:test'
import assert from 'node:assert/strict'
import { mapFile, replayPoint } from '../engine/adapters/catalog.ts'
import { buildQuestion, runChoice } from '../engine/questions.ts'
import type { Catalog } from '../engine/catalog.ts'
import { typescript } from '../engine/adapters/typescript.ts'
import { enforce } from '../engine/enforce.ts'
import { Store } from '../server/store.ts'
import { createRule } from '../server/catalog.ts'
const src = `import {createSignal, createEffect} from 'solid-js'
const fixedFee=0.30
export function calculateFee(order){
 const stored=localStorage.getItem("percentage")
 const [rate,setRate]=createSignal(stored)
 createEffect(()=>{if(stored)setRate(stored)})
 const fee=(Number(order.value)*Number(rate())/100+fixedFee).toFixed(2)
 return {commission:fee, total:order.type ? Number(order.value)+Number(fee) : Number(order.value)-Number(fee)}
}`
const path = 'fee.ts'
const snap = (code = src) => ({ path, files: { [path]: code } })
test('ask for a fixed simulated setting, show both mode flags and carry the chosen state through preflight', async () => {
  const map: Catalog = {
    sha: 'e'.repeat(40),
    branch: 'main',
    scanned: [path],
    paths: [path],
    gaps: [],
    updated: 'x',
    items: await mapFile(snap()),
  }
  const item = map.items[0]
  assert.match(item.assumptions ?? '', /Simulated browser/)
  const plan = buildQuestion(map, 'How much is the fee on 100?')[0]
  assert.deepEqual(plan.ask, ['storedPercentage'])
  const call = () =>
    runChoice(plan, async (i, p) => (await replayPoint(snap(), i, p))!, { storedPercentage: 3.25 })
  const result = await call()
  assert.equal(result.rows.length, 2)
  assert.deepEqual(
    result.rows.map((x) => x.value),
    [
      { record: { commission: '3.55', total: 96.45 } },
      { record: { commission: '3.55', total: 103.55 } },
    ],
  )
  const db = new Store(':memory:'),
    s = db.load('k', 'x')
  createRule(
    s,
    map,
    { index: 0, example: 0, reason: 'Keep the simulated fee', sha: map.sha },
    'You',
    true,
    result.rows[0],
  )
  const scan = await typescript.scan({
    base: snap(),
    head: snap(src.replace('0.30', '0.35')),
    watch: [item.name],
    scenarios: [s.rules[0].fixture!],
  })
  assert.equal(enforce('', s.rules, scan.comparisons[0].runner)[0].failed, 1)
  db.db.close()
})
test('never synthesize secrets, arbitrary keys, state writes or missing collaborators', async () => {
  for (const input of [
    src.replace('"percentage"', '"session"'),
    src.replace('"percentage"', 'getKey()'),
    src.replace('const stored=', 'localStorage.clear();const stored='),
    src.replace('solid-js', 'unknown'),
  ]) {
    const item = (await mapFile(snap(input)))[0]
    assert.equal(item.assumptions, undefined)
  }
})
