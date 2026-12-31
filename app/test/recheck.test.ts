import test from 'node:test'
import assert from 'node:assert/strict'
import { inputFor, suggestion } from '../engine/trials.ts'
import { createRule, mapRepository, saveMap } from '../server/catalog.ts'
import { mapFile } from '../engine/adapters/catalog.ts'
import { previewPoint } from '../server/preview-point.ts'
import { health } from '../engine/health.ts'
import { Store } from '../server/store.ts'
import type { Gateway } from '../server/github.ts'
import { answerQuestion } from '../engine/briefs.ts'
import { typescript } from '../engine/adapters/typescript.ts'
import { enforce } from '../engine/enforce.ts'
const path = 'billing.ts'
const source = `const extra=1
export function calculateLoan(principal:number, rate:number, years:number){return {totalInterest:principal*rate*years/100+extra}}`
const project = { repo: 'one/project', id: 'one', installation: 0 }
const gh = {} as Gateway
test('try a fresh amount, pin only the observed row, and catch a later edit during both refresh and preflight', async () => {
  const db = new Store(':memory:'),
    space = db.load('one', project.repo)
  const files = new Map([[path, source]])
  const archive = async () => ({ sha: 'a'.repeat(40), files })
  const map = await mapRepository(db, 'one', gh, project, '', undefined, archive)
  const item = map.items[0],
    input = { principal: 23456, rate: 5, years: 2 }
  assert.ok(item.editable)
  assert.deepEqual(suggestion('How much interest do I pay on 23,456?', item), {
    key: 'principal',
    value: 23456,
  })
  for (const q of [
    'How much interest on 23,456 in July?',
    'How much interest on $23456?',
    'How much interest on +23456?',
    'How much interest on 23,45?',
    'How much interest on 23.456789123456789123?',
  ])
    assert.equal(suggestion(q, item), undefined)
  const info = { sha: map.sha, index: 0, mapVersion: map.updated, input }
  const run = (args: typeof info) => previewPoint(map, args, project, '', gh, archive)
  const row = await run(info)
  assert.deepEqual(row, { input, value: { record: { totalInterest: 2346.6 } } })
  assert.ok(!item.examples.some((e) => e.input.principal === 23456))
  assert.equal(item.count, item.examples.length)
  assert.equal(item.facts.length, 0)
  for (const bad of [
    { sha: 'changed' },
    { index: 2 },
    { mapVersion: 'old' },
    { input: { ...input, rate: 'hi' } },
    { input: { ...input, years: 1e12 } },
    { input: { ...input, ignored: 1 } },
    { input: { ...input, rate: -0 } },
    { input: { ...input, principal: null } },
  ])
    await assert.rejects(() => run({ ...info, ...bad } as typeof info))
  await assert.rejects(() =>
    previewPoint(map, info, project, '', gh, async () => ({ sha: 'b'.repeat(40), files })),
  )
  const body = { ...info, example: 0, reason: 'Keep this quote' }
  createRule(space, map, body, 'You', true, row)
  assert.deepEqual(space.rules[0].points, [{ input, expected: row.value }])
  assert.equal(health(map, space.rules[0]).status, 'Tested')
  db.save('one', space)
  saveMap(db, 'one', map)
  const again = await mapRepository(db, 'one', gh, project, '', undefined, archive)
  assert.equal(health(again, space.rules[0]).status, 'Tested')
  const changed = source.replace('extra=1', 'extra=2')
  const head = { path, files: { [path]: changed } }
  const scan = await typescript.scan({
    base: { path, files: { [path]: source } },
    head,
    watch: [item.name],
  })
  assert.equal(enforce(changed, space.rules, scan.comparisons[0].runner)[0].failed, 1)
  files.set(path, changed)
  const edited = await mapRepository(db, 'one', gh, project, '', undefined, async () => ({
    sha: 'b'.repeat(40),
    files,
  }))
  assert.equal(health(edited, space.rules[0]).status, 'Broken')
  db.db.close()
})
test('direct numeric calls retain the original types and refuse invented choices, fixtures and unsupported results', async () => {
  const src = `const fixed=10
 export function calculateVAT(amount:number,kind:'local'|'remote'){return kind==='local'?amount/fixed:0}
 export function datePrice(amount:number,day:Date){return day.getDate()+amount}
 export function quote(value:number,token:string){return value+token.length}`
  const rows = await mapFile({ path, files: { [path]: src } })
  assert.ok(rows[0].editable)
  assert.throws(() => inputFor(rows[0], { amount: 100, kind: 'invented' }))
  assert.equal(rows[1].editable, undefined)
  assert.equal(rows[2].editable, undefined)
  const m = await mapFile({
    path,
    files: { [path]: "import 'absent'; export function fee(amount:number){return amount/2}" },
  })
  assert.equal(m[0].editable, undefined)
})

test('a custom input outside a bounded proof stays a test, and refresh never promotes it', async () => {
  const db = new Store(':memory:')
  const files = new Map([
    [
      path,
      'export function refund(requested:number,charge:number){return requested>charge?charge:requested}',
    ],
  ])
  const data = async () => ({ sha: 'e'.repeat(40), files })
  const map = await mapRepository(db, 'direct', gh, project, '', undefined, data)
  const item = map.items[0]
  const hashes = JSON.stringify([item.facts, item.examples, item.count])
  const row = await previewPoint(
    map,
    { index: 0, input: { requested: 77777, charge: 45678 }, sha: map.sha, mapVersion: map.updated },
    project,
    '',
    gh,
    data,
  )
  assert.equal(row.value, 45678)
  const s = db.load('direct', project.repo)
  const body = { index: 0, example: 0, sha: map.sha, reason: 'Keep the tested charge' }
  assert.throws(() => createRule(s, map, { ...body, field: 'charge' }, 'You', true, row))
  createRule(s, map, body, 'You', true, row)
  assert.equal(health(map, s.rules[0]).status, 'Tested')
  assert.equal(JSON.stringify([item.facts, item.examples, item.count]), hashes)
  db.db.close()
})

test('a question about an independently replayed rule cites the exact additional input', async () => {
  const db = new Store(':memory:')
  const files = new Map([[path, source]])
  const resolve = async () => ({ sha: '7'.repeat(40), files })
  const map = await mapRepository(db, 'one', gh, project, '', undefined, resolve)
  const picked = { principal: 123456, rate: 3, years: 4 }
  const row = await previewPoint(
    map,
    { index: 0, sha: map.sha, mapVersion: map.updated, input: picked },
    project,
    '',
    gh,
    resolve,
  )
  map.items[0].additional = [row]
  assert.deepEqual(answerQuestion(map, 'How much interest do I pay on 123,456?').example, row)
  for (const q of [
    'How much interest do I pay on 123456 next year?',
    'How much interest on 12345?',
    'How much tax on 123456?',
    'How much interest on $123456?',
  ])
    assert.equal(answerQuestion(map, q).tier, 'Not checked')
  map.items[0].additional!.push({ ...row, input: { ...picked, rate: 8 } })
  assert.equal(answerQuestion(map, 'How much interest do I pay on 123456?').tier, 'Not checked')
  db.db.close()
})
