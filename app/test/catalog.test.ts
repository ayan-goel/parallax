import test from 'node:test'
import assert from 'node:assert/strict'
import { Store } from '../server/store.ts'
import { demoMap, createRule, approveRule } from '../server/catalog.ts'
import { check } from '../server/run.ts'
import { ask } from '../engine/catalog.ts'
import { existsSync } from 'node:fs'

test('show current behavior, answer conservatively, approve without a PR and catch a later regression', async () => {
  const db = new Store(':memory:')
  const space = db.load('test', 'Test')
  const map = await demoMap(db, 'test', space)
  assert.equal(map.items.length, 4)
  const answer = ask(map.items, 'Can a refund exceed the charge?')
  if (existsSync('../target/release/parallax')) {
    assert.equal(answer.tier, 'Proven limit')
    assert.equal(answer.field, 'charge')
    const data = {
      index: 0,
      example: 0,
      sha: map.sha,
      field: 'charge',
      reason: 'Refunds cannot exceed settled charges',
    }
    createRule(space, map, data, 'author', false)
    assert.equal(space.rules[0].active, false)
    const id = space.rules[0].id
    assert.throws(() => approveRule(space, map, { id }, 'author'))
    approveRule(space, map, { id }, 'other')
    assert.equal(space.rules[0].active, true)
    const result = await check(
      'function refund(requested:number,charge:number){return requested}',
      space.rules,
    )
    assert.equal(result[0].failed, 1)
  }
  assert.equal(ask(map.items, 'Can a refund exceed the charge on weekends?').tier, 'Not checked')
  assert.equal(ask(map.items, 'What does payout do?').tier, 'Not checked')
  db.db.close()
})

test('the current map can refute an active expectation even without a pull request', async () => {
  const { health } = await import('../engine/health.ts')
  const db = new Store(':memory:')
  const s = db.load('test', 'checkout')
  const map = await demoMap(db, 'test', s)
  createRule(
    s,
    map,
    { sha: map.sha, index: 1, example: 0, reason: 'Change the flat price', expected: 42 },
    'owner',
    true,
  )
  assert.equal(health(map, s.rules[0]).status, 'Broken')
  assert.equal(health(undefined, s.rules[0]).status, 'Not checked')
  db.db.close()
})

test('plain-language lookup uses the exact recorded input, not the nearest sample', async () => {
  const db = new Store(':memory:')
  const map = await demoMap(db, 'lookup', db.load('lookup', 'checkout'))
  assert.equal(ask(map.items, 'What does shipping cost for a member at $100?').example?.value, 8)
  assert.equal(ask(map.items, 'What does shipping cost for a member at $101?').example?.value, 0)
  assert.equal(ask(map.items, 'What does shipping cost for a member at $100.50?').tier, 'Not checked')
  assert.equal(ask(map.items, 'What does shipping cost for a member at $400?').tier, 'Not checked')
  db.db.close()
})

test('keep membership, units and recorded errors distinct when answering', async () => {
  const db = new Store(':memory:')
  const map = await demoMap(db, 'membership', db.load('membership', 'checkout'))
  const cost = (phrase: string) => ask(map.items, 'What does shipping cost for ' + phrase + '?')
  assert.equal(cost('a non-member at $101').example?.value, 8)
  assert.equal(cost('members at $101').example?.value, 0)
  assert.equal(cost('a member at -101').tier, 'Not checked')
  assert.equal(cost('members at $101 using a coupon').tier, 'Not checked')
  assert.equal(ask(map.items, 'What does transfer return for 501?').example?.value, 'Declined')
  assert.equal(ask(map.items, 'What does transfer return for $501?').tier, 'Not checked')
  assert.equal(
    ask(map.items, 'What does refund return for charge 30 and requested 50?').example?.value,
    30,
  )
  assert.equal(
    ask(map.items, 'What does refund return for charge 30 and charge 50?').tier,
    'Not checked',
  )
  db.db.close()
})

test('a matching witness can never replace a proof or a missing operation', async () => {
  const { health } = await import('../engine/health.ts')
  const db = new Store(':memory:')
  const space = db.load('test', 'checkout')
  const map = await demoMap(db, 'test', space)
  const refund = map.items[0]
  createRule(
    space,
    map,
    { index: 0, example: 0, sha: map.sha, reason: 'No charge means no refund' },
    'owner',
    true,
  )
  const rule = space.rules[0]
  assert.equal(health(map, rule).status, 'Tested')
  assert.equal(health({ ...map, items: [refund, refund] }, rule).status, 'Not checked')
  const limit = { ...rule, limit: { domains: refund.domains, field: 'charge' } }
  assert.equal(health({ ...map, items: [{ ...refund, facts: [] }] }, limit).status, 'Not checked')
  assert.equal(health({ ...map, items: [{ ...refund, domains: {} }] }, limit).status, 'Not checked')
  assert.equal(
    health(
      {
        ...map,
        items: [{ ...refund, facts: [], examples: [{ input: { charge: 1, requested: 2 }, value: 2 }] }],
      },
      limit,
    ).status,
    'Broken',
  )
  db.db.close()
})

test('a map rule preserves its probe and refuses a different interpretation of the same input', async () => {
  const { health } = await import('../engine/health.ts')
  const { mapFile } = await import('../engine/adapters/catalog.ts')
  const { typescript } = await import('../engine/adapters/typescript.ts')
  const path = 'steps.ts'
  const base = {
    path,
    files: { [path]: 'export function* steps(count:number){for(let i=0;i<count;i++) yield i}' },
  }
  const [item] = await mapFile(base)
  assert.equal(item.count, 25)
  const db = new Store(':memory:')
  const space = db.load('steps', 'test')
  const map = {
    sha: 'one',
    updated: 'now',
    items: [item],
    branch: 'main',
    paths: [path],
    scanned: [path],
    gaps: [],
  }
  createRule(space, map, { sha: 'one', index: 0, example: 3, reason: 'Start at zero' }, 'owner', true)
  const rule = space.rules[0]
  assert.ok(rule.fixture)
  assert.equal(health(map, rule).status, 'Tested')
  assert.equal(
    health(map, {
      ...rule,
      fixture: { ...rule.fixture, probe: 'function observe(n){return steps(n).next().value}' },
    }).status,
    'Not checked',
  )
  const head = { path, files: { [path]: base.files[path].replace('yield i', 'yield i+1') } }
  const changed = await typescript.scan({ base, head, scenarios: [rule.fixture] })
  const [op] = changed.comparisons
  assert.equal((await check(op.after, [rule], op.runner))[0].failed, 1)
  db.db.close()
})

test('empty or nonfinite results do not hide other recorded examples or become valid rules', async () => {
  const { mapFile } = await import('../engine/adapters/catalog.ts')
  const path = 'average.ts'
  const [item] = await mapFile({
    path,
    files: { [path]: 'export function average(xs:number[]){return xs.reduce((a,b)=>a+b,0)/xs.length}' },
  })
  assert.ok(item.count > 0)
  assert.ok(item.omitted?.some((x) => Array.isArray(x.xs) && !x.xs.length))
  assert.ok(item.examples.every((x) => Number.isFinite(x.value)))
  assert.equal(item.examples.length, item.count)
  assert.equal(item.facts.length, 0)
})

test('a failed explicit range cannot turn into a smaller generated grid or acquire a different unit', async () => {
  const { mapFile } = await import('../engine/adapters/catalog.ts')
  const path = 'rate.ts'
  const source = { path, files: { [path]: 'export function rate(n:number){return 1/n}' } }
  const [failed] = await mapFile(source, { unit: 'usd', domains: { n: { min: 0, max: 2 } } })
  assert.equal(failed.count, 0)
  assert.match(failed.gap ?? '', /requested inputs/)
  assert.equal(failed.facts.length, 0)
  const [success] = await mapFile(source, { unit: 'usd', domains: { n: { min: 1, max: 2 } } })
  assert.equal(success.count, 2)
  assert.equal(success.unit, 'usd')
})
